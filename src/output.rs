//! 输出:MinerU 风格 Markdown、统一 page JSON、MinerU content_list.json。

use crate::mineru::{PageInput, content_list};
use anyhow::Result;
use image::RgbImage;
use oar_ocr::domain::structure::StructureResult;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Md,
    Json,
    ContentList,
    All,
}

impl Format {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "md" => Some(Self::Md),
            "json" => Some(Self::Json),
            "content_list" | "contentlist" => Some(Self::ContentList),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

/// 一页的最终结果。
pub struct PageOutput {
    pub markdown: String,
    pub page_json: serde_json::Value,
    /// 块序号 → 相对输出目录的图片路径(Markdown 与 content_list 共用)。
    pub images: HashMap<usize, String>,
}

/// 输出管理:收集各页结果,按格式落盘。
pub struct Writer {
    format: Format,
    output_dir: Option<PathBuf>,
    img_dir: Option<PathBuf>,
    stem: String,
    pages: Vec<PageOutput>,
}

impl Writer {
    pub fn new(format: Format, output_dir: Option<&Path>, stem: impl Into<String>) -> Self {
        Self {
            img_dir: output_dir.map(|d| d.join("imgs")),
            format,
            output_dir: output_dir.map(Path::to_path_buf),
            stem: stem.into(),
            pages: Vec::new(),
        }
    }

    /// 收集一页结果,并把版面中的图像/图表区域按 bbox 裁剪落盘,
    /// 使库生成的 Markdown `<img src="imgs/...">` 可正常预览。
    /// 同时检测被 OCR 过滤的填空横线,在 JSON 与 Markdown 中补回下划线。
    pub fn push(&mut self, result: &StructureResult, width: u32, height: u32, image: &RgbImage) {
        let mut page_json = result.to_json(width, height);
        let images = self.save_images(&page_json, image);

        // 填空横线补回:改 JSON 块 content,再据此修正 Markdown。
        let underlines = crate::underlines::detect(&page_json, image);
        let markdown = if underlines.is_empty() {
            result.to_markdown()
        } else {
            append_underlines_to_json(&mut page_json, &underlines);
            insert_underlines_in_markdown(&result.to_markdown(), &page_json, &underlines)
        };

        self.pages.push(PageOutput {
            markdown,
            page_json,
            images,
        });
    }

    /// 遍历 image/chart 块,按 bbox 裁剪原图保存到 `<out>/imgs/`。
    /// 文件名与库 `to_markdown()` 一致:`img_in_{type}_box_{x1}_{y1}_{x2}_{y2}.jpg`。
    fn save_images(&self, page_json: &Value, image: &RgbImage) -> HashMap<usize, String> {
        let mut saved = HashMap::new();
        let Some(dir) = &self.img_dir else {
            return saved; // 输出到 stdout 时无法落盘图片
        };
        let Some(blocks) = page_json.get("blocks").and_then(Value::as_array) else {
            return saved;
        };

        let mut created = false;
        for (idx, block) in blocks.iter().enumerate() {
            let ty = block.get("type").and_then(Value::as_str).unwrap_or("");
            if !matches!(ty, "image" | "chart") {
                continue;
            }
            let Some(bbox) = block.get("bbox").and_then(Value::as_array) else {
                continue;
            };
            let nums: Vec<f64> = bbox.iter().filter_map(Value::as_f64).collect();
            if nums.len() != 4 {
                continue;
            }
            let (x1, y1, x2, y2) = (nums[0], nums[1], nums[2], nums[3]);
            let name = format!(
                "img_in_{}_box_{:.0}_{:.0}_{:.0}_{:.0}.jpg",
                ty, x1, y1, x2, y2
            );

            // bbox 坐标与渲染图像同坐标系;裁剪并 clamp 到图像边界。
            let left = x1.max(0.0) as u32;
            let top = y1.max(0.0) as u32;
            let right = (x2.max(0.0) as u32).min(image.width());
            let bottom = (y2.max(0.0) as u32).min(image.height());
            if left >= right || top >= bottom {
                continue;
            }
            let crop = image::imageops::crop_imm(image, left, top, right - left, bottom - top);
            if !created {
                let _ = fs::create_dir_all(dir);
                created = true;
            }
            let path = dir.join(&name);
            if crop.to_image().save(&path).is_ok() {
                saved.insert(idx, format!("imgs/{}", name));
            }
        }
        saved
    }

    /// 若输出到 stdout,返回可直接打印的文本。
    pub fn finish(self) -> Result<Option<String>> {
        match self.format {
            Format::Md => {
                let text = self.markdown_text();
                self.emit("md", &text)?;
                Ok(Some(text))
            }
            Format::Json => {
                let text = self.page_json_text()?;
                self.emit("json", &text)?;
                Ok(Some(text))
            }
            Format::ContentList => {
                let text = self.content_list_text()?;
                self.emit("content_list.json", &text)?;
                Ok(Some(text))
            }
            Format::All => {
                let md = self.markdown_text();
                let json = self.page_json_text()?;
                let content = self.content_list_text()?;
                self.emit("md", &md)?;
                self.emit("json", &json)?;
                self.emit("content_list.json", &content)?;
                Ok(Some(md))
            }
        }
    }

    fn markdown_text(&self) -> String {
        self.pages
            .iter()
            .map(|p| p.markdown.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    fn page_json_text(&self) -> Result<String> {
        let value = if self.pages.len() == 1 {
            self.pages[0].page_json.clone()
        } else {
            json!(self
                .pages
                .iter()
                .map(|p| &p.page_json)
                .collect::<Vec<_>>())
        };
        Ok(serde_json::to_string_pretty(&value)?)
    }

    fn content_list_text(&self) -> Result<String> {
        let inputs: Vec<PageInput> = self
            .pages
            .iter()
            .enumerate()
            .map(|(index, page)| PageInput {
                index,
                page_json: page.page_json.clone(),
                images: page.images.clone(),
            })
            .collect();
        Ok(serde_json::to_string_pretty(&content_list(&inputs))?)
    }

    fn emit(&self, ext: &str, content: &str) -> Result<()> {
        if let Some(dir) = &self.output_dir {
            fs::create_dir_all(dir)?;
            let path = dir.join(format!("{}.{}", self.stem, ext));
            fs::write(&path, content)?;
        }
        Ok(())
    }
}

/// 每条填空横线用一个下划线占位符表示(6 个 `_`,在 Markdown 中是普通文本)。
const UNDERLINE: &str = "______";

/// 在 page_json 的对应块 content 末尾追加下划线占位符。
fn append_underlines_to_json(page_json: &mut Value, underlines: &HashMap<usize, usize>) {
    let Some(blocks) = page_json.get_mut("blocks").and_then(Value::as_array_mut) else {
        return;
    };
    for (idx, count) in underlines {
        let Some(block) = blocks.get_mut(*idx) else {
            continue;
        };
        let Some(content) = block.get("content").and_then(Value::as_str) else {
            continue;
        };
        let mut updated = content.trim_end().to_string();
        for _ in 0..*count {
            updated.push_str(UNDERLINE);
        }
        if let Some(obj) = block.as_object_mut() {
            obj.insert("content".into(), json!(updated));
        }
    }
}

/// 在库生成的 Markdown 中,为检测到填空横线的文本行补回下划线。
///
/// 用块的 content(去空白)作锚点在 Markdown 行里匹配:库的 `to_markdown()`
/// 对正文块基本原样输出 OCR 文本,因此锚点可精确命中;命中后在行尾、
/// 行内换行点之前插入下划线。
fn insert_underlines_in_markdown(
    markdown: &str,
    page_json: &Value,
    underlines: &HashMap<usize, usize>,
) -> String {
    let Some(blocks) = page_json.get("blocks").and_then(Value::as_array) else {
        return markdown.to_string();
    };

    // 锚点:块 content 的前若干字符(去空白),→ 需追加的下划线串。
    let mut anchors: Vec<(String, String)> = Vec::new();
    for (idx, count) in underlines {
        let Some(content) = blocks
            .get(*idx)
            .and_then(|b| b.get("content"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        // 去掉刚追加的下划线,取原始正文做锚点。
        let original = content.trim_end().trim_end_matches('_').trim_end();
        let key: String = original.chars().filter(|c| !c.is_whitespace()).collect();
        if key.len() < 6 {
            continue;
        }
        let tail = UNDERLINE.repeat(*count);
        anchors.push((key, tail));
    }

    let mut out = String::with_capacity(markdown.len() + 64);
    for line in markdown.split_inclusive('\n') {
        let mut inserted = false;
        let line_key: String = line.chars().filter(|c| !c.is_whitespace()).collect();
        for (key, tail) in &anchors {
            if line_key.contains(key.as_str()) {
                let trimmed = line.trim_end_matches(['\n', '\r']);
                out.push_str(trimmed);
                out.push_str(tail);
                if line.ends_with('\n') {
                    out.push('\n');
                }
                inserted = true;
                break;
            }
        }
        if !inserted {
            out.push_str(line);
        }
    }
    out
}
