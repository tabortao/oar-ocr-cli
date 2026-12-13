//! 输入处理:图片直读,PDF 逐页渲染(hayro)。

use anyhow::{Context, Result, anyhow, ensure};
use hayro::{PixmapSettings, RenderCache, hayro_syntax::Pdf};
use image::RgbImage;
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    str::FromStr,
    sync::Arc,
};

/// PDF 页码范围,如 `1-3,5`。
#[derive(Clone, Debug)]
pub struct PageRanges(Vec<(usize, usize)>);

impl FromStr for PageRanges {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        let number = |value: &str| {
            value
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| "页码必须为正整数".to_string())
        };
        value
            .split(',')
            .map(|part| {
                let (first, last) = match part.split_once('-') {
                    Some((first, last)) => (number(first)?, number(last)?),
                    None => {
                        let page = number(part)?;
                        (page, page)
                    }
                };
                if first > last {
                    return Err("页码范围须升序,如 1-3,5".into());
                }
                Ok((first, last))
            })
            .collect::<std::result::Result<Vec<_>, _>>()
            .map(Self)
    }
}

impl PageRanges {
    fn select(&self, count: usize) -> Result<Vec<usize>> {
        ensure!(
            self.0.iter().all(|(_, last)| *last <= count),
            "请求的页码超出 PDF 总页数 {count}"
        );
        Ok((1..=count)
            .filter(|page| {
                self.0
                    .iter()
                    .any(|(first, last)| (*first..=*last).contains(page))
            })
            .collect())
    }
}

/// 一个输入文件(图片或 PDF)及其待处理页。
pub struct Input {
    pub path: PathBuf,
    pub pages: Vec<usize>,
    pdf: Option<Pdf>,
}

impl Input {
    pub fn open(path: &Path, ranges: Option<&PageRanges>) -> Result<Self> {
        ensure!(
            path.is_file(),
            "输入 {} 不是文件;请传入单个图片或 PDF,而非目录",
            path.display()
        );
        let mut file = File::open(path)?;
        let mut data = Vec::new();
        Read::by_ref(&mut file).take(5).read_to_end(&mut data)?;
        let pdf = if data == b"%PDF-" {
            file.read_to_end(&mut data)?;
            Some(
                Pdf::new(Arc::new(data))
                    .map_err(|error| anyhow!("无法解析 PDF {}: {error:?}", path.display()))?,
            )
        } else {
            None
        };
        let pages = if let Some(pdf) = &pdf {
            let count = pdf.pages().len();
            ensure!(count > 0, "PDF {} 不含任何页", path.display());
            match ranges {
                Some(ranges) => ranges.select(count)?,
                None => (1..=count).collect(),
            }
        } else {
            vec![1]
        };
        Ok(Self {
            path: path.to_path_buf(),
            pages,
            pdf,
        })
    }

    /// 渲染/读取指定页(1-based)为 RGB 图像。
    pub fn render(&self, number: usize, dpi: f32) -> Result<RgbImage> {
        let Some(pdf) = &self.pdf else {
            return image::ImageReader::open(&self.path)?
                .with_guessed_format()?
                .decode()
                .map(|image| image.to_rgb8())
                .with_context(|| format!("无法解码图片 {}", self.path.display()));
        };
        let page = &pdf.pages()[number - 1];
        let scale = dpi / 72.0;
        let (width, height) = page.render_dimensions();
        ensure!(
            [width * scale, height * scale]
                .iter()
                .all(|size| size.is_finite() && *size >= 1.0 && *size < 65536.0),
            "PDF 第 {number} 页尺寸超出渲染范围;请调整 --dpi"
        );
        let pixmap_settings = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        };
        let cache = RenderCache::new();
        let render_settings = hayro::RenderSettings {
            hinting: false,
            glyph_caching: false,
            ..Default::default()
        };
        let pixmap = hayro::render(
            page,
            &cache,
            &Default::default(),
            &render_settings,
            &pixmap_settings,
        );
        let data = pixmap
            .data_as_u8_slice()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|rgba| rgba[..3].iter().copied())
            .collect();
        RgbImage::from_raw(u32::from(pixmap.width()), u32::from(pixmap.height()), data)
            .context("无法将渲染的 PDF 页转换为 RGB 图像")
    }
}
