//! 设置持久化（保存目录、滚动参数等）。

use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::state::Settings;

fn config_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("settings.json"))
}

pub fn default_save_dir(app: &AppHandle) -> String {
    let base = app
        .path()
        .picture_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("ScreenshotTool").to_string_lossy().to_string()
}

pub fn sanitize(app: &AppHandle, mut s: Settings) -> Settings {
    if s.save_dir.trim().is_empty() {
        s.save_dir = default_save_dir(app);
    }
    s.scroll_step = s.scroll_step.clamp(1, 20);
    s.scroll_delay_ms = s.scroll_delay_ms.clamp(120, 3000);
    s.scroll_max_frames = s.scroll_max_frames.clamp(2, 200);
    s.sticky_top = s.sticky_top.min(2000);
    s
}

pub fn load(app: &AppHandle) -> Settings {
    let mut settings = config_file(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
        .unwrap_or_default();
    if settings.save_dir.trim().is_empty() {
        settings.save_dir = default_save_dir(app);
    }
    settings
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = config_file(app).ok_or_else(|| "无法定位配置目录".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("写入配置失败: {e}"))?;
    Ok(())
}
