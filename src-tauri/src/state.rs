//! 应用状态与前后端共享的数据结构。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 截图保存目录
    pub save_dir: String,
    /// 截图后自动复制到剪贴板
    pub auto_copy: bool,
    /// 每次滚动的滚轮格数
    pub scroll_step: u32,
    /// 滚动后等待渲染的毫秒数
    pub scroll_delay_ms: u64,
    /// 最多采集帧数（防止无限长）
    pub scroll_max_frames: u32,
    /// 页面顶部固定不动的高度（吸顶导航栏），单位物理像素
    pub sticky_top: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            save_dir: String::new(),
            auto_copy: true,
            scroll_step: 4,
            scroll_delay_ms: 450,
            scroll_max_frames: 40,
            sticky_top: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Region,
    Scroll,
}

impl CaptureMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "scroll" => Self::Scroll,
            _ => Self::Region,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scroll => "scroll",
            Self::Region => "region",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlaySpec {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub path: String,
    pub name: String,
}

pub struct CaptureSession {
    pub mode: CaptureMode,
    pub overlays: Vec<OverlaySpec>,
    pub images: Vec<image::RgbaImage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultInfo {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub copied: bool,
    pub kind: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionPayload {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub session: Mutex<Option<CaptureSession>>,
    pub last_result: Mutex<Option<ResultInfo>>,
    pub stop_flag: Arc<AtomicBool>,
    pub scrolling: Arc<AtomicBool>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex::new(settings),
            session: Mutex::new(None),
            last_result: Mutex::new(None),
            stop_flag: Arc::new(AtomicBool::new(false)),
            scrolling: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_scrolling(&self) -> bool {
        self.scrolling.load(Ordering::SeqCst)
    }
}
