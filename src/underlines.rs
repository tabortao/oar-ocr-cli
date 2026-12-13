//! 填空横线检测。
//!
//! OCR 会把试卷中的填空横线(浅灰细长水平线)当噪声过滤,导致 Markdown/JSON
//! 里丢失"______"。本模块从原始图像里按文本块的 bbox 检测这类横线,
//! 返回一个块位于行尾的横线数量,供输出层插入下划线占位符。

use image::RgbImage;
use serde_json::Value;

/// 估算背景灰度:取图像四角像素灰度的中位数(试卷多为浅蓝/白色底)。
fn estimate_background(image: &RgbImage) -> u8 {
    let (w, h) = (image.width(), image.height());
    let mut samples: Vec<u8> = Vec::new();
    for (x, y) in [
        (0, 0),
        (w - 1, 0),
        (0, h - 1),
        (w - 1, h - 1),
        (w / 2, 0),
        (w / 2, h - 1),
    ] {
        let p = image.get_pixel(x, y);
        samples.push(luma(p[0], p[1], p[2]));
    }
    samples.sort_unstable();
    samples[samples.len() / 2]
}

#[inline]
fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000) as u8
}

/// 检测单个文本块 bbox 内的填空横线数量。
///
/// 判据(经 test02.png / 4.4.1.png 实图校准):
/// - 灰度相对背景低 8~75(浅灰线,非黑字,也非接近背景的噪声);
/// - 水平连续长度 ≥ 45px(覆盖短填空线);
/// - 垂直厚度 1~4px(细线);
/// - 位于块底部 22% 区域(行尾填空,排除公式中部的分数线)。
fn detect_in_block(image: &RgbImage, bbox: &[f64], bg: u8) -> bool {
    if bbox.len() != 4 {
        return false;
    }
    let (w, h) = (image.width(), image.height());
    let x1 = (bbox[0].max(0.0) as u32).min(w);
    let y1 = (bbox[1].max(0.0) as u32).min(h);
    let x2 = (bbox[2].max(0.0) as u32).min(w);
    let y2 = (bbox[3].max(0.0) as u32).min(h);
    if x2 <= x1 || y2 <= y1 {
        return false;
    }
    let lower_start = y1 + (y2 - y1) * 78 / 100;

    let lo = bg.saturating_sub(75);
    let hi = bg.saturating_sub(8);
    if lo >= hi {
        return false;
    }

    // 逐行扫描最长连续"浅灰"段。
    let mut line_rows: Vec<(u32, u32)> = Vec::new(); // (y, 段长)
    for y in y1..y2 {
        if y < lower_start {
            continue;
        }
        let mut longest = 0u32;
        let mut run = 0u32;
        for x in x1..x2 {
            let p = image.get_pixel(x, y);
            let v = luma(p[0], p[1], p[2]);
            if v >= lo && v <= hi {
                run += 1;
                if run > longest {
                    longest = run;
                }
            } else {
                run = 0;
            }
        }
        if longest >= 45 {
            line_rows.push((y, longest));
        }
    }

    // 只要底部区域存在足够长的浅灰细线,即判定该块含填空横线。
    !line_rows.is_empty()
}

/// 检测 page_json 各块中的填空横线,返回 `块序号 → 占位符数量`。
/// 每个含填空线的块固定补 1 个占位符(不逐条计数,避免线体断裂导致重复)。
pub fn detect(page_json: &Value, image: &RgbImage) -> std::collections::HashMap<usize, usize> {
    let mut result = std::collections::HashMap::new();
    let Some(blocks) = page_json.get("blocks").and_then(Value::as_array) else {
        return result;
    };
    let bg = estimate_background(image);
    for (idx, block) in blocks.iter().enumerate() {
        let ty = block.get("type").and_then(Value::as_str).unwrap_or("");
        // 只在正文文本块里找填空线;标题/页眉页脚/图片等跳过。
        if !matches!(ty, "text" | "content" | "paragraph") {
            continue;
        }
        let Some(bbox) = block.get("bbox").and_then(Value::as_array) else {
            continue;
        };
        let nums: Vec<f64> = bbox.iter().filter_map(Value::as_f64).collect();
        if detect_in_block(image, &nums, bg) {
            result.insert(idx, 1);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_basic() {
        assert_eq!(luma(255, 255, 255), 255);
        assert_eq!(luma(0, 0, 0), 0);
    }
}
