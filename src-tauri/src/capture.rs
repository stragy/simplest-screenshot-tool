//! 屏幕截图能力（基于 xcap），以及虚拟桌面拼接。

use image::{imageops, RgbaImage};
use xcap::Monitor;

#[derive(Debug, Clone)]
pub struct MonitorMeta {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub name: String,
}

pub fn monitors() -> Result<Vec<MonitorMeta>, String> {
    let list = Monitor::all().map_err(|e| format!("无法枚举显示器: {e}"))?;
    let mut out = Vec::with_capacity(list.len());
    for (i, m) in list.iter().enumerate() {
        out.push(MonitorMeta {
            index: i,
            x: m.x().unwrap_or(0),
            y: m.y().unwrap_or(0),
            width: m.width().unwrap_or(0),
            height: m.height().unwrap_or(0),
            scale: m.scale_factor().unwrap_or(1.0) as f64,
            name: m
                .friendly_name()
                .unwrap_or_else(|_| format!("显示器 {}", i + 1)),
        });
    }
    Ok(out)
}

pub fn capture_monitor(index: usize) -> Result<RgbaImage, String> {
    let list = Monitor::all().map_err(|e| format!("无法枚举显示器: {e}"))?;
    let m = list.get(index).ok_or_else(|| "显示器索引越界".to_string())?;
    m.capture_image()
        .map_err(|e| format!("截取显示器 {index} 失败: {e}"))
}

/// 按全局屏幕坐标截取一块区域。
pub fn capture_region_global(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage, String> {
    if width == 0 || height == 0 {
        return Err("截图区域为空".into());
    }
    let cx = x + width as i32 / 2;
    let cy = y + height as i32 / 2;
    let m = Monitor::from_point(cx, cy).map_err(|e| format!("无法定位显示器: {e}"))?;
    let mx = m.x().unwrap_or(0);
    let my = m.y().unwrap_or(0);
    let mw = m.width().unwrap_or(width);
    let mh = m.height().unwrap_or(height);

    // capture_region 的参数是相对显示器的 u32 坐标，收敛到显示器范围内
    let rx = (x - mx).clamp(0, mw.saturating_sub(1) as i32) as u32;
    let ry = (y - my).clamp(0, mh.saturating_sub(1) as i32) as u32;
    let rw = width.min(mw.saturating_sub(rx)).max(1);
    let rh = height.min(mh.saturating_sub(ry)).max(1);
    m.capture_region(rx, ry, rw, rh)
        .map_err(|e| format!("区域截图失败: {e}"))
}

/// 把全部显示器拼成一张完整的虚拟桌面截图。
pub fn capture_virtual_desktop() -> Result<RgbaImage, String> {
    let metas = monitors()?;
    if metas.is_empty() {
        return Err("未找到显示器".into());
    }
    let min_x = metas.iter().map(|m| m.x).min().unwrap_or(0);
    let min_y = metas.iter().map(|m| m.y).min().unwrap_or(0);
    let max_x = metas.iter().map(|m| m.x + m.width as i32).max().unwrap_or(0);
    let max_y = metas.iter().map(|m| m.y + m.height as i32).max().unwrap_or(0);
    let w = (max_x - min_x).max(1) as u32;
    let h = (max_y - min_y).max(1) as u32;

    let mut canvas = RgbaImage::new(w, h);
    for meta in &metas {
        let img = capture_monitor(meta.index)?;
        imageops::replace(&mut canvas, &img, (meta.x - min_x) as i64, (meta.y - min_y) as i64);
    }
    Ok(canvas)
}

/// 从截图中裁剪指定区域（自动收敛到图像边界内）。
pub fn crop(img: &RgbaImage, x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage, String> {
    if width == 0 || height == 0 {
        return Err("选区太小".into());
    }
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return Err("截图为空".into());
    }
    let x0 = x.max(0).min(iw as i32 - 1) as u32;
    let y0 = y.max(0).min(ih as i32 - 1) as u32;
    let x1 = (x0.saturating_add(width)).min(iw);
    let y1 = (y0.saturating_add(height)).min(ih);
    if x1 <= x0 || y1 <= y0 {
        return Err("选区超出截图范围".into());
    }
    Ok(imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image())
}
