//! Tauri 命令：截图流程、窗口管理、设置读写。

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, Size, State,
    WebviewUrl, WebviewWindowBuilder,
};

use crate::capture;
use crate::scroll::{self, ScrollRequest};
use crate::settings;
use crate::state::{
    AppState, CaptureMode, CaptureSession, OverlaySpec, ResultInfo, SelectionPayload, Settings,
};
use crate::util;

const HUD_W: f64 = 300.0;
const HUD_H: f64 = 116.0;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OverlayInit {
    index: usize,
    mode: String,
    path: String,
    width: u32,
    height: u32,
    scale: f64,
    name: String,
}

// ---------------------------------------------------------------------------
// 截图流程
// ---------------------------------------------------------------------------

/// 第一步：隐藏主窗口（以及上一次的结果窗口），让用户看到的桌面是干净的。
/// 前端 `await` 之后再等一小会儿，然后调用 `start_capture`。
#[tauri::command]
pub fn prepare_capture(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.is_scrolling() {
        return Err("正在滚动截图中，请稍候".into());
    }
    *state.session.lock().unwrap() = None;
    close_overlays(&app);
    if let Some(w) = app.get_webview_window("result") {
        let _ = w.destroy();
    }
    if let Some(w) = app.get_webview_window("hud") {
        let _ = w.destroy();
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    Ok(())
}

/// 第二步：冻结屏幕并为每个显示器创建一个全屏选区窗口。
#[tauri::command]
pub fn start_capture(app: AppHandle, state: State<'_, AppState>, mode: String) -> Result<(), String> {
    let result = start_capture_inner(&app, &state, mode);
    if let Err(err) = &result {
        eprintln!("start_capture 失败: {err}");
        ensure_main_visible(&app);
    }
    result
}

fn start_capture_inner(
    app: &AppHandle,
    state: &State<'_, AppState>,
    mode: String,
) -> Result<(), String> {
    if state.is_scrolling() {
        return Err("正在滚动截图中，请稍候".into());
    }
    let mode = CaptureMode::parse(&mode);

    let metas = capture::monitors()?;
    if metas.is_empty() {
        return Err("未检测到显示器".into());
    }

    let dir = util::temp_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建临时目录失败: {e}"))?;

    let mut overlays = Vec::new();
    let mut images = Vec::new();
    for meta in &metas {
        let img = capture::capture_monitor(meta.index)?;
        let path = dir.join(format!("overlay_{}.png", meta.index));
        img.save(&path)
            .map_err(|e| format!("写入临时截图失败: {e}"))?;
        overlays.push(OverlaySpec {
            index: meta.index,
            x: meta.x,
            y: meta.y,
            width: meta.width,
            height: meta.height,
            scale: meta.scale,
            path: path.to_string_lossy().to_string(),
            name: meta.name.clone(),
        });
        images.push(img);
    }

    *state.session.lock().unwrap() = Some(CaptureSession {
        mode,
        overlays: overlays.clone(),
        images,
    });

    // 注意：不能在命令（WebView2 的 IPC 回调）里直接 build() 新窗口，
    // 否则会重入 WebView2 的消息循环导致死锁。推迟到事件循环下一轮执行。
    let specs = overlays;
    let app2 = app.clone();
    defer(app, move || {
        if let Err(err) = create_overlay_windows(&app2, &specs, mode) {
            eprintln!("创建选区窗口失败: {err}");
            ensure_main_visible(&app2);
        }
    });

    Ok(())
}

fn create_overlay_windows(
    app: &AppHandle,
    specs: &[OverlaySpec],
    mode: CaptureMode,
) -> Result<(), String> {
    for spec in specs {
        let label = format!("overlay-{}", spec.index);
        let init = OverlayInit {
            index: spec.index,
            mode: mode.as_str().to_string(),
            path: spec.path.clone(),
            width: spec.width,
            height: spec.height,
            scale: spec.scale,
            name: spec.name.clone(),
        };
        let script = format!(
            "window.__SNAPFLOW__ = {};",
            serde_json::to_string(&init).unwrap_or_else(|_| "{}".into())
        );

        let win = WebviewWindowBuilder::new(app, label, WebviewUrl::App("overlay.html".into()))
            .title("SnapFlow")
            .decorations(false)
            .resizable(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(true)
            .initialization_script(script)
            .build()
            .map_err(|e| format!("创建选区窗口失败: {e}"))?;

        win.set_position(Position::Physical(PhysicalPosition::new(spec.x, spec.y)))
            .map_err(|e| format!("定位选区窗口失败: {e}"))?;
        win.set_size(Size::Physical(PhysicalSize::new(spec.width, spec.height)))
            .map_err(|e| format!("设置选区窗口大小失败: {e}"))?;
        win.show()
            .map_err(|e| format!("显示选区窗口失败: {e}"))?;
        reveal(&win);
    }

    // 把键盘焦点交给鼠标所在的那个显示器，保证 Esc / Enter 生效
    if let Some((cx, cy)) = util::cursor_pos() {
        if let Some(spec) = specs.iter().find(|s| {
            cx >= s.x && cx < s.x + s.width as i32 && cy >= s.y && cy < s.y + s.height as i32
        }) {
            if let Some(win) = app.get_webview_window(&format!("overlay-{}", spec.index)) {
                let _ = win.set_focus();
            }
        }
    }

    Ok(())
}

/// 在事件循环的下一轮、于主线程上执行 `f`。
///
/// 窗口创建必须发生在主线程，但当命令本身已经在主线程的 IPC 回调里时，
/// 直接创建会重入死锁；因此这里先切到后台线程再 `run_on_main_thread`。
fn defer<F>(app: &AppHandle, f: F)
where
    F: FnOnce() + Send + 'static,
{
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = app.run_on_main_thread(f);
    });
}

/// 选区完成（复制 / 保存 / 开始滚动）。
#[tauri::command]
pub fn overlay_confirm(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: SelectionPayload,
) -> Result<(), String> {
    let session = state.session.lock().unwrap().take();
    let session = match session {
        Some(s) => s,
        None => return Err("截图会话已结束".into()),
    };

    let pos = session
        .overlays
        .iter()
        .position(|o| o.index == payload.index)
        .ok_or_else(|| "未知的显示器".to_string())?;
    let spec = session.overlays[pos].clone();
    let source = session
        .images
        .get(pos)
        .ok_or_else(|| "截图数据缺失".to_string())?;

    let cropped = capture::crop(source, payload.x, payload.y, payload.width, payload.height)?;
    let cfg = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    match session.mode {
        CaptureMode::Scroll => {
            close_overlays(&app);
            cleanup_temp(&session);

            let req = ScrollRequest {
                x: spec.x + payload.x,
                y: spec.y + payload.y,
                width: cropped.width(),
                height: cropped.height(),
                step: cfg.scroll_step,
                delay_ms: cfg.scroll_delay_ms,
                max_frames: cfg.scroll_max_frames,
                sticky_top: cfg.sticky_top,
            };
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.hide();
            }
            let app2 = app.clone();
            let spec2 = spec.clone();
            let req2 = req.clone();
            defer(&app, move || create_hud_if_possible(&app2, &spec2, &req2));
            scroll::start(app.clone(), req);
            Ok(())
        }
        CaptureMode::Region => {
            let path = util::save_capture(&cfg.save_dir, "Screenshot", &cropped)?;
            let copied = if cfg.auto_copy {
                util::copy_image(&cropped).is_ok()
            } else {
                false
            };
            let info = ResultInfo {
                path: path.to_string_lossy().to_string(),
                width: cropped.width(),
                height: cropped.height(),
                copied,
                kind: "region".into(),
            };
            *state.last_result.lock().unwrap() = Some(info);

            close_overlays(&app);
            cleanup_temp(&session);
            let app2 = app.clone();
            defer(&app, move || {
                ensure_main_visible(&app2);
                if let Err(err) = open_result_window(&app2) {
                    eprintln!("打开结果窗口失败: {err}");
                }
            });
            Ok(())
        }
    }
}

#[tauri::command]
pub fn overlay_cancel(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let session = state.session.lock().unwrap().take();
    close_overlays(&app);
    if let Some(session) = session {
        cleanup_temp(&session);
    }
    ensure_main_visible(&app);
    Ok(())
}

/// 全屏截图：把所有显示器拼成一张图（调用前前端已经调用过 prepare_capture）。
#[tauri::command]
pub fn capture_fullscreen(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let img = capture::capture_virtual_desktop()?;
    let path = util::save_capture(&cfg.save_dir, "Fullscreen", &img)?;
    let copied = if cfg.auto_copy {
        util::copy_image(&img).is_ok()
    } else {
        false
    };
    *state.last_result.lock().unwrap() = Some(ResultInfo {
        path: path.to_string_lossy().to_string(),
        width: img.width(),
        height: img.height(),
        copied,
        kind: "fullscreen".into(),
    });

    let app2 = app.clone();
    defer(&app, move || {
        ensure_main_visible(&app2);
        if let Err(err) = open_result_window(&app2) {
            eprintln!("打开结果窗口失败: {err}");
        }
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// 窗口
// ---------------------------------------------------------------------------

pub fn open_result_window(app: &AppHandle) -> Result<(), String> {
    // WebView2 的窗口销毁是异步的：销毁后立刻用同名 label 重建，会撞上尚未注销的
    // label（`a webview with label 'result' already exists`）。因此窗口已存在时直接复用，
    // 并通过事件让前端重新读取最近一次截图结果。
    if let Some(w) = app.get_webview_window("result") {
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("result-updated", ());
        reveal(&w);
        return Ok(());
    }
    let win = WebviewWindowBuilder::new(app, "result", WebviewUrl::App("result.html".into()))
        .title("截图结果 - SnapFlow")
        .inner_size(760.0, 640.0)
        .min_inner_size(420.0, 320.0)
        .center()
        .build()
        .map_err(|e| format!("打开结果窗口失败: {e}"))?;
    let _ = win.set_focus();
    reveal(&win);
    Ok(())
}

#[tauri::command]
pub fn close_window(app: AppHandle, label: String) {
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.destroy();
    }
}

pub fn ensure_main_visible(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
        reveal(&w);
    }
}

/// 强制窗口内容立即被 DWM 合成（见 `util::force_frame` 的说明）。
fn reveal(win: &tauri::WebviewWindow) {
    if let Ok(hwnd) = win.hwnd() {
        util::force_frame(hwnd.0 as isize);
    }
}
fn close_overlays(app: &AppHandle) {
    let labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|k| k.starts_with("overlay-"))
        .cloned()
        .collect();
    for label in labels {
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.destroy();
        }
    }
}

fn cleanup_temp(session: &CaptureSession) {
    for spec in &session.overlays {
        let _ = std::fs::remove_file(&spec.path);
    }
}

fn create_hud_if_possible(app: &AppHandle, spec: &OverlaySpec, req: &ScrollRequest) {
    let mw = spec.width as i32;
    let mh = spec.height as i32;
    let margin = 24;
    let corners = [
        (spec.x + mw - HUD_W as i32 - margin, spec.y + mh - HUD_H as i32 - margin),
        (spec.x + margin, spec.y + mh - HUD_H as i32 - margin),
        (spec.x + mw - HUD_W as i32 - margin, spec.y + margin),
        (spec.x + margin, spec.y + margin),
    ];
    let region = (req.x, req.y, req.width as i32, req.height as i32);
    let spot = corners.iter().find(|(x, y)| {
        !rects_overlap((*x, *y, HUD_W as i32, HUD_H as i32), region)
    });
    let (x, y) = match spot {
        Some(p) => *p,
        None => return, // 选区几乎占满屏幕，此时不显示悬浮窗（Ctrl+Shift+X 可停止）
    };

    let built = WebviewWindowBuilder::new(app, "hud", WebviewUrl::App("hud.html".into()))
        .title("SnapFlow")
        .decorations(false)
        .resizable(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .inner_size(HUD_W, HUD_H)
        .build();
    if let Ok(win) = built {
        let _ = win.set_position(Position::Physical(PhysicalPosition::new(x, y)));
        let _ = win.show();
        reveal(&win);
    }
}

fn rects_overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

// ---------------------------------------------------------------------------
// 设置 / 结果
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, String> {
    let sanitized = settings::sanitize(&app, settings);
    if let Ok(mut guard) = state.settings.lock() {
        *guard = sanitized.clone();
    }
    settings::save(&app, &sanitized)?;
    Ok(sanitized)
}

#[tauri::command]
pub fn get_last_result(state: State<'_, AppState>) -> Option<ResultInfo> {
    state.last_result.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
pub fn copy_result(state: State<'_, AppState>) -> Result<(), String> {
    let path = state
        .last_result
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|r| r.path.clone()))
        .ok_or_else(|| "没有可复制的截图".to_string())?;
    util::copy_file_image(&path)
}

#[tauri::command]
pub fn reveal_result(state: State<'_, AppState>) -> Result<(), String> {
    let path = state
        .last_result
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|r| r.path.clone()))
        .ok_or_else(|| "没有可用的截图".to_string())?;
    util::reveal(&path)
}

#[tauri::command]
pub fn open_save_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = state
        .settings
        .lock()
        .map(|s| s.save_dir.clone())
        .unwrap_or_default();
    util::open_dir(&dir)
}

#[tauri::command]
pub fn stop_scroll(state: State<'_, AppState>) {
    state
        .stop_flag
        .store(true, std::sync::atomic::Ordering::SeqCst);
}

#[tauri::command]
pub fn read_file_base64(path: String) -> Result<String, String> {
    util::file_to_base64(&path)
}

/// 注册全局快捷键（Ctrl+Shift+A 区域截图 / Ctrl+Shift+S 滚动截图 / Ctrl+Shift+X 停止滚动）
/// 说明：Ctrl+Alt+A 常被 QQ / 微信 / 其它截图工具占用，因此默认使用 Ctrl+Shift 组合。
pub fn register_shortcuts(app: &AppHandle) {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    let region = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyA);
    let scroll = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyS);
    let stop = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyX);

    let handler = app.clone();
    if let Err(err) = app.global_shortcut().on_shortcut(region, move |_app, _sc, event| {
        if matches!(event.state, ShortcutState::Pressed) {
            let _ = handler.emit("hotkey", "region");
        }
    }) {
        eprintln!("注册 Ctrl+Shift+A 失败: {err}");
    }

    let handler = app.clone();
    if let Err(err) = app.global_shortcut().on_shortcut(scroll, move |_app, _sc, event| {
        if matches!(event.state, ShortcutState::Pressed) {
            let _ = handler.emit("hotkey", "scroll");
        }
    }) {
        eprintln!("注册 Ctrl+Shift+S 失败: {err}");
    }

    let handler = app.clone();
    if let Err(err) = app.global_shortcut().on_shortcut(stop, move |_app, _sc, event| {
        if matches!(event.state, ShortcutState::Pressed) {
            let _ = handler.emit("stop", "stop");
            if let Some(state) = handler.try_state::<AppState>() {
                state
                    .stop_flag
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }) {
        eprintln!("注册 Ctrl+Shift+X 失败: {err}");
    }
}
