//! 通用工具：Win32 调用、保存文件、剪贴板等。

use std::path::{Path, PathBuf};

use image::RgbaImage;

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Default)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn SetProcessDpiAwarenessContext(value: isize) -> i32;
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn GetCursorPos(point: *mut Point) -> i32;
        pub fn mouse_event(flags: u32, dx: i32, dy: i32, data: i32, extra: usize);
        pub fn SetWindowPos(
            hwnd: isize,
            after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    pub const SWP_NOSIZE: u32 = 0x0001;
    pub const SWP_NOMOVE: u32 = 0x0002;
    pub const SWP_NOZORDER: u32 = 0x0004;
    pub const SWP_NOACTIVATE: u32 = 0x0010;
    pub const SWP_SHOWWINDOW: u32 = 0x0040;

    pub const MOUSEEVENTF_WHEEL: u32 = 0x0800;
    pub const WHEEL_DELTA: i32 = 120;
    pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;
}

/// 用 SWP_SHOWWINDOW 触发一次窗口重绘。
///
/// 通过全局快捷键在别的程序处于前台时创建窗口，WebView2 的内容有时
/// 不会立刻被 DWM 合成（窗口可见、位于最上层，但屏幕上看不到内容）。
/// 这里额外调用一次 SetWindowPos 强制合成，实测可以立即显示。
pub fn force_frame(hwnd: isize) {
    #[cfg(windows)]
    unsafe {
        win::SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            win::SWP_NOSIZE
                | win::SWP_NOMOVE
                | win::SWP_NOZORDER
                | win::SWP_NOACTIVATE
                | win::SWP_SHOWWINDOW,
        );
    }
    #[cfg(not(windows))]
    let _ = hwnd;
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    #[cfg(windows)]
    unsafe {
        let mut p = win::Point::default();
        if win::GetCursorPos(&mut p) != 0 {
            return Some((p.x, p.y));
        }
    }
    None
}

/// 必须在创建任何窗口之前调用，保证截图拿到的是真实像素。
pub fn init_process() {
    #[cfg(windows)]
    unsafe {
        // 失败说明进程已经是 DPI 感知的，忽略即可
        let _ = win::SetProcessDpiAwarenessContext(win::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

/// 把鼠标移到指定坐标并滚动滚轮（负数向下）。
pub fn wheel(x: i32, y: i32, notches: i32) {
    #[cfg(windows)]
    unsafe {
        win::SetCursorPos(x, y);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let dir = if notches < 0 { -1 } else { 1 };
        for _ in 0..notches.abs() {
            win::mouse_event(win::MOUSEEVENTF_WHEEL, 0, 0, dir * win::WHEEL_DELTA, 0);
            std::thread::sleep(std::time::Duration::from_millis(28));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, notches);
    }
}

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("snapflow")
}

/// 保存 PNG，自动避免文件名冲突。
pub fn save_capture(dir: &str, prefix: &str, img: &RgbaImage) -> Result<PathBuf, String> {
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建保存目录 {}: {e}", dir.display()))?;
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let mut path = dir.join(format!("{prefix}_{stamp}.png"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{prefix}_{stamp}_{n}.png"));
        n += 1;
    }
    img.save(&path)
        .map_err(|e| format!("保存截图失败: {e}"))?;
    Ok(path)
}

pub fn copy_image(img: &RgbaImage) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("无法访问剪贴板: {e}"))?;
    clipboard
        .set_image(arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: std::borrow::Cow::Owned(img.as_raw().clone()),
        })
        .map_err(|e| format!("复制到剪贴板失败: {e}"))
}

pub fn copy_file_image(path: &str) -> Result<(), String> {
    let img = image::open(path).map_err(|e| format!("无法读取截图: {e}"))?.to_rgba8();
    copy_image(&img)
}

/// 在资源管理器中选中文件
pub fn reveal(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err("文件不存在".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", p.display()))
            .spawn()
            .map_err(|e| format!("打开资源管理器失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("当前系统不支持该操作".into())
}

pub fn open_dir(dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("无法创建目录: {e}"))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("当前系统不支持该操作".into())
}

pub fn file_to_base64(path: &str) -> Result<String, String> {
    use base64::Engine as _;
    let bytes = std::fs::read(path).map_err(|e| format!("读取文件失败: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}
