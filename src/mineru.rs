//! MinerU 原生 content_list.json 适配层。
//!
//! 输入是库统一 page schema(StructureResult::to_json),输出 MinerU 的
//! content_list 数组。字段严格对齐 MinerU:
//! - text:      type / text / page_idx
//! - image:     type / img_path / image_caption / image_footnote / page_idx
//! - table:     type / img_path / table_caption / table_footnote / table_body / page_idx
//! - equation:  type / text / text_format / page_idx
//! - interline_equation: 同上(text 用 $$...$$)

use serde_json::{Value, json};

/// 一页的源数据:页码(0-based)+ 统一 page JSON + 已落盘的图片(块序号 → 相对路径)。
pub struct PageInput {
    pub index: usize,
    pub page_json: Value,
    /// 键为页内块序号(0-based),值为相对输出目录的图片路径。
    pub images: std::collections::HashMap<usize, String>,
}

/// 把多页统一 page JSON 转成 MinerU content_list.json(单数组,按阅读顺序)。
pub fn content_list(pages: &[PageInput]) -> Value {
    let mut items: Vec<Value> = Vec::new();
    let mut seq = 0usize;

    for page in pages {
        let Some(blocks) = page.page_json.get("blocks").and_then(Value::as_array) else {
            continue;
        };
        let base = page.index;
        let mut table_captions: Vec<String> = Vec::new();
        let mut image_captions: Vec<String> = Vec::new();

        for (block_idx, block) in blocks.iter().enumerate() {
            let saved_image = page.images.get(&block_idx).cloned();
            let ty = block.get("type").and_then(Value::as_str).unwrap_or("text");
            let text = block
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            // 标题/题注类块暂存为 caption,供后面的表/图消费。
            match ty {
                "table_title" => {
                    if !text.is_empty() {
                        table_captions.push(text);
                    }
                    continue;
                }
                "figure_title" | "chart_title" | "figure_table_chart_title" => {
                    if !text.is_empty() {
                        image_captions.push(text);
                    }
                    continue;
                }
                "header" | "header_image" | "footer" | "footer_image" | "footnote" | "number"
                | "seal" | "reference_content" => continue,
                _ => {}
            }

            let item = match ty {
                "formula" | "formula_number" => {
                    if text.is_empty() {
                        continue;
                    }
                    let latex = strip_math_wrapper(&text);
                    Some(json!({
                        "type": "interline_equation",
                        "text": format!("$${}$$", latex),
                        "text_format": "latex",
                        "page_idx": base,
                    }))
                }
                "table" => {
                    let captions = std::mem::take(&mut table_captions);
                    let img_path = saved_image
                        .unwrap_or_else(|| format!("images/page_{}_{}.jpg", base + 1, seq));
                    Some(json!({
                        "type": "table",
                        "img_path": img_path,
                        "table_caption": captions,
                        "table_footnote": [],
                        "table_body": text,
                        "page_idx": base,
                    }))
                }
                "image" | "chart" | "figure" | "picture" => {
                    let captions = std::mem::take(&mut image_captions);
                    let img_path = saved_image
                        .unwrap_or_else(|| format!("images/page_{}_{}.jpg", base + 1, seq));
                    Some(json!({
                        "type": "image",
                        "img_path": img_path,
                        "image_caption": captions,
                        "image_footnote": [],
                        "page_idx": base,
                    }))
                }
                _ => {
                    if text.is_empty() {
                        continue;
                    }
                    Some(json!({
                        "type": "text",
                        "text": text,
                        "page_idx": base,
                    }))
                }
            };

            if let Some(item) = item {
                // 库偶尔对同一公式区域产出重复块,按相邻同类型同内容去重。
                if let Some(last) = items.last() {
                    let same = last.get("type") == item.get("type")
                        && last.get("text") == item.get("text")
                        && last.get("page_idx") == item.get("page_idx")
                        && item.get("text").is_some();
                    if same {
                        continue;
                    }
                }
                seq += 1;
                items.push(item);
            }
        }
    }

    Value::Array(items)
}

/// 去掉公式外层已有的 $ / $$ 包裹,避免重复。
fn strip_math_wrapper(text: &str) -> &str {
    let t = text.trim();
    if let Some(inner) = t.strip_prefix("$$").and_then(|s| s.strip_suffix("$$")) {
        return inner.trim();
    }
    if let Some(inner) = t.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        return inner.trim();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_math_wrapper() {
        assert_eq!(strip_math_wrapper("$$x^2$$"), "x^2");
        assert_eq!(strip_math_wrapper("$x^2$"), "x^2");
        assert_eq!(strip_math_wrapper("x^2"), "x^2");
    }

    #[test]
    fn maps_blocks_to_mineru_types() {
        let page = json!({
            "blocks": [
                {"type": "doc_title", "content": "Title"},
                {"type": "text", "content": "Hello"},
                {"type": "formula", "content": "E=mc^2"},
                {"type": "table", "content": "<table><tr><td>x</td></tr></table>"},
                {"type": "header", "content": "Header"}
            ]
        });
        let out = content_list(&[PageInput {
            index: 0,
            page_json: page,
            images: Default::default(),
        }]);
        let arr = out.as_array().unwrap();
        assert_eq!(arr.len(), 4);
        assert_eq!(arr[0]["type"], "text");
        assert_eq!(arr[0]["text"], "Title");
        assert_eq!(arr[1]["type"], "text");
        assert_eq!(arr[1]["text"], "Hello");
        assert_eq!(arr[2]["type"], "interline_equation");
        assert_eq!(arr[2]["text"], "$$E=mc^2$$");
        assert_eq!(arr[3]["type"], "table");
    }
}
