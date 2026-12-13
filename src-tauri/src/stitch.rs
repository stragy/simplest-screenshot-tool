//! 滚动截图的拼接核心：通过相邻两帧的重叠行偏移量，把长图拼接起来。

use image::{imageops, RgbaImage};

/// 计算相邻两帧的滚动偏移量（上一帧向上滚动的行数）。
///
/// * 返回 `Some(d)`：`prev[d..h]` 与 `next[0..h-d]` 是同一段内容。
/// * 返回 `None`：没有找到可信的重叠区域（页面没有滚动 / 内容变化过于剧烈）。
///
/// `expected` 是上一帧的偏移量，用来在存在多个同样可信的候选时做消歧。
pub fn find_offset(
    prev: &RgbaImage,
    next: &RgbaImage,
    sticky_top: u32,
    min_overlap: u32,
    expected: Option<u32>,
) -> Option<u32> {
    let (w, h) = prev.dimensions();
    if next.dimensions() != prev.dimensions() || w < 8 || h < 40 {
        return None;
    }
    let min_overlap = min_overlap.clamp(16, h / 2);
    let max_d = h.saturating_sub(min_overlap);
    if max_d < 2 {
        return None;
    }

    let ps = row_signatures(prev);
    let ns = row_signatures(next);

    // 1. 用行亮度签名快速筛选候选偏移量
    let mut candidates: Vec<(f32, u32)> = Vec::with_capacity(max_d as usize);
    for d in 1..=max_d {
        let rows = h - d;
        if rows <= sticky_top + 4 {
            continue;
        }
        let mut acc = 0f32;
        let mut count = 0u32;
        for y in sticky_top..rows {
            acc += (ps[(d + y) as usize] - ns[y as usize]).abs();
            count += 1;
        }
        if count == 0 {
            continue;
        }
        candidates.push((acc / count as f32, d));
    }
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    candidates.truncate(12);

    // 2. 逐像素校验
    let mut verified: Vec<(f32, u32)> = candidates
        .into_iter()
        .filter(|(_, d)| verify(prev, next, *d, sticky_top))
        .collect();
    if verified.is_empty() {
        return None;
    }

    // 3. 在误差接近的候选里做选择：
    //    - 有上次的偏移量时取最接近的（滚动速度通常稳定）
    //    - 否则取最大偏移量，避免在空白区域拼出重复横带
    verified.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let best = verified.first().map(|v| v.0).unwrap_or(0.0);
    let limit = (best * 1.2).max(best + 0.75);
    let near: Vec<u32> = verified
        .iter()
        .filter(|(score, _)| *score <= limit)
        .map(|(_, d)| *d)
        .collect();

    match expected {
        Some(hint) => near.into_iter().min_by_key(|d| (d.abs_diff(hint), *d)),
        None => near.into_iter().max(),
    }
}

fn row_signatures(img: &RgbaImage) -> Vec<f32> {
    let (w, h) = img.dimensions();
    let step = (w / 256).max(1);
    let raw = img.as_raw();
    let mut sig = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut sum = 0f32;
        let mut count = 0u32;
        let mut x = 0;
        while x < w {
            let i = ((y * w + x) * 4) as usize;
            sum += 0.299 * raw[i] as f32 + 0.587 * raw[i + 1] as f32 + 0.114 * raw[i + 2] as f32;
            count += 1;
            x += step;
        }
        sig.push(if count > 0 { sum / count as f32 } else { 0.0 });
    }
    sig
}

fn verify(prev: &RgbaImage, next: &RgbaImage, d: u32, sticky_top: u32) -> bool {
    let (w, h) = prev.dimensions();
    let rows = h.saturating_sub(d);
    if rows <= sticky_top + 8 {
        return false;
    }
    let step_x = (w / 240).max(1);
    let pa = prev.as_raw();
    let pb = next.as_raw();
    let mut total: u64 = 0;
    let mut big: u64 = 0;
    let mut count: u64 = 0;

    let mut y = sticky_top;
    while y < rows {
        let mut x = 0;
        while x < w {
            let ia = ((d + y) * w + x) as usize * 4;
            let ib = (y * w + x) as usize * 4;
            let dr = (pa[ia] as i32 - pb[ib] as i32).abs();
            let dg = (pa[ia + 1] as i32 - pb[ib + 1] as i32).abs();
            let db = (pa[ia + 2] as i32 - pb[ib + 2] as i32).abs();
            let s = (dr + dg + db) as u64;
            total += s;
            if dr + dg + db > 90 {
                big += 1;
            }
            count += 1;
            x += step_x;
        }
        y += 2;
    }

    if count == 0 {
        return false;
    }
    let mean = total as f64 / (count as f64 * 3.0);
    let big_ratio = big as f64 / count as f64;
    mean < 11.0 && big_ratio < 0.06
}

/// 两帧是否几乎完全一致（说明页面已经滚到底 / 无法滚动）。
pub fn frames_equal(a: &RgbaImage, b: &RgbaImage) -> bool {
    let (w, h) = a.dimensions();
    if b.dimensions() != (w, h) || w == 0 || h == 0 {
        return false;
    }
    let pa = a.as_raw();
    let pb = b.as_raw();
    let step = (w / 160).max(1);
    let mut total: u64 = 0;
    let mut count: u64 = 0;
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let i = ((y * w + x) * 4) as usize;
            total += (pa[i] as i32 - pb[i] as i32).unsigned_abs() as u64
                + (pa[i + 1] as i32 - pb[i + 1] as i32).unsigned_abs() as u64
                + (pa[i + 2] as i32 - pb[i + 2] as i32).unsigned_abs() as u64;
            count += 1;
            x += step;
        }
        y += 2;
    }
    if count == 0 {
        return true;
    }
    total as f64 / (count as f64 * 3.0) < 1.2
}

/// 按偏移量拼接所有帧。
pub fn stitch(frames: &[RgbaImage], offsets: &[u32]) -> RgbaImage {
    if frames.is_empty() {
        return RgbaImage::new(1, 1);
    }
    let (w, h) = frames[0].dimensions();
    let mut total_h = h;
    for d in offsets.iter().take(frames.len().saturating_sub(1)) {
        total_h += (*d).min(h);
    }

    let mut canvas = RgbaImage::new(w, total_h.max(1));
    imageops::replace(&mut canvas, &frames[0], 0, 0);
    let mut y = h as i64;
    for (i, d) in offsets.iter().take(frames.len().saturating_sub(1)).enumerate() {
        let frame = &frames[i + 1];
        // 底部新增的内容：frame[h-d .. h]，高度为 d
        let d = (*d).min(h);
        if d == 0 {
            continue;
        }
        let part = imageops::crop_imm(frame, 0, h - d, w, d).to_image();
        imageops::replace(&mut canvas, &part, 0, y);
        y += d as i64;
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 生成一张带"真实内容"的长图：每行颜色由行号决定，接近真实网页的纵向变化。
    fn tall_page(width: u32, height: u32) -> RgbaImage {
        let mut img = RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let band = (y / 7) % 5;
                let r = ((x * 3 + y * 5 + band * 40) % 256) as u8;
                let g = ((x + y * 2 + band * 17) % 256) as u8;
                let b = ((x / 2 + y * 7) % 256) as u8;
                img.put_pixel(x, y, image::Rgba([r, g, b, 255]));
            }
        }
        img
    }

    #[test]
    fn detects_offset_and_rebuilds_page() {
        let page = tall_page(320, 1400);
        let view_h = 500u32;
        let step = 260u32;

        let mut frames = Vec::new();
        let mut offsets = Vec::new();
        let mut y = 0u32;
        while y + view_h <= 1400 && frames.len() < 8 {
            frames.push(imageops::crop_imm(&page, 0, y, 320, view_h).to_image());
            y += step;
        }
        for i in 1..frames.len() {
            let d = find_offset(&frames[i - 1], &frames[i], 0, 80, None).expect("应能检测到偏移");
            assert_eq!(d, step);
            offsets.push(d);
        }

        let out = stitch(&frames, &offsets);
        assert_eq!(out.width(), 320);
        assert_eq!(out.height(), view_h + step * (frames.len() as u32 - 1));
        // 拼接结果应与原图对应区域完全一致
        for yy in 0..out.height() {
            for xx in (0..320).step_by(31) {
                assert_eq!(out.get_pixel(xx, yy), page.get_pixel(xx, yy));
            }
        }
    }

    #[test]
    fn identical_frames_are_equal() {
        let page = tall_page(200, 600);
        let a = imageops::crop_imm(&page, 0, 0, 200, 400).to_image();
        let b = a.clone();
        assert!(frames_equal(&a, &b));
    }
}
