//! 滚动截图：自动滚动页面 → 逐帧截取 → 拼接成长图。

use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::capture;
use crate::state::{AppState, ResultInfo};
use crate::stitch;
use crate::util;

pub const MAX_CANVAS_HEIGHT: u32 = 30_000;

#[derive(Debug, Clone)]
pub struct ScrollRequest {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub step: u32,
    pub delay_ms: u64,
    pub max_frames: u32,
    pub sticky_top: u32,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub frames: u32,
    pub height: u32,
    pub status: String,
}

pub fn start(app: AppHandle, req: ScrollRequest) {
    thread::spawn(move || {
        let outcome = run(&app, &req);

        if let Some(state) = app.try_state::<AppState>() {
            state.scrolling.store(false, Ordering::SeqCst);
        }

        match outcome {
            Ok(info) => {
                let _ = app.emit("scroll-done", &info);
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || {
                    crate::commands::ensure_main_visible(&app2);
                    if let Err(err) = crate::commands::open_result_window(&app2) {
                        let _ = app2.emit("scroll-error", err);
                    }
                });
            }
            Err(err) => {
                let _ = app.emit("scroll-error", err);
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if let Some(main) = app2.get_webview_window("main") {
                        let _ = main.show();
                        let _ = main.set_focus();
                    }
                });
            }
        }

        let app3 = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(hud) = app3.get_webview_window("hud") {
                let _ = hud.destroy();
            }
        });
    });
}

fn run(app: &AppHandle, req: &ScrollRequest) -> Result<ResultInfo, String> {
    let state = app.state::<AppState>();
    let stop = state.stop_flag.clone();
    stop.store(false, Ordering::SeqCst);
    state.scrolling.store(true, Ordering::SeqCst);

    let settings = state
        .settings
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();

    let cx = req.x + req.width as i32 / 2;
    let cy = req.y + req.height as i32 / 2;
    let min_overlap = (req.height / 6).clamp(48, 400);

    // 等待选区窗口、主窗口真正消失，避免把界面截进去
    thread::sleep(Duration::from_millis(220));

    let first = capture::capture_region_global(req.x, req.y, req.width, req.height)?;
    let mut total_height = first.height();
    let mut frames: Vec<image::RgbaImage> = vec![first.clone()];
    let mut offsets: Vec<u32> = Vec::new();
    let mut prev = first;
    let mut last_offset: Option<u32> = None;

    let _ = app.emit(
        "scroll-progress",
        Progress {
            frames: 1,
            height: total_height,
            status: "capturing".into(),
        },
    );

    for _ in 0..req.max_frames {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        util::wheel(cx, cy, -(req.step as i32));
        thread::sleep(Duration::from_millis(req.delay_ms));
        if stop.load(Ordering::SeqCst) {
            break;
        }

        let next = match capture::capture_region_global(req.x, req.y, req.width, req.height) {
            Ok(img) => img,
            Err(_) => break,
        };

        if stitch::frames_equal(&prev, &next) {
            break;
        }

        match stitch::find_offset(&prev, &next, req.sticky_top, min_overlap, last_offset) {
            Some(d) if d > 0 && d < req.height => {
                if total_height + d > MAX_CANVAS_HEIGHT {
                    break;
                }
                total_height += d;
                offsets.push(d);
                last_offset = Some(d);
                frames.push(next.clone());
                prev = next;
                let _ = app.emit(
                    "scroll-progress",
                    Progress {
                        frames: frames.len() as u32,
                        height: total_height,
                        status: "capturing".into(),
                    },
                );
            }
            _ => break,
        }
    }

    if frames.len() < 2 {
        return Err("没有捕捉到滚动内容。请确认选区位于可滚动的区域（网页 / 文档）内。".into());
    }

    let _ = app.emit(
        "scroll-progress",
        Progress {
            frames: frames.len() as u32,
            height: total_height,
            status: "stitching".into(),
        },
    );

    let output = stitch::stitch(&frames, &offsets);
    let path = util::save_capture(&settings.save_dir, "Scrolling", &output)?;
    let copied = if settings.auto_copy {
        util::copy_image(&output).is_ok()
    } else {
        false
    };

    let info = ResultInfo {
        path: path.to_string_lossy().to_string(),
        width: output.width(),
        height: output.height(),
        copied,
        kind: "scroll".into(),
    };
    *state.last_result.lock().unwrap() = Some(info.clone());
    Ok(info)
}
