//! CLI 定义(clap)。

use crate::input::PageRanges;
use crate::output::Format;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "suizhi-oar-ocr",
    version,
    about = "图片/PDF OCR,输出 MinerU 风格 Markdown、JSON 与 content_list.json"
)]
pub struct Cli {
    /// 显示模型加载与推理进度
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// 版面 + 文字 + 公式 + 表格一体化解析(主命令)
    Parse(ParseArgs),
    /// 仅文字识别(快速,不解析版面/公式/表格)
    Ocr(OcrArgs),
    /// 预下载/校验模型(断点续传,可离线复用)
    Download(DownloadArgs),
}

/// `download` 子命令参数。
#[derive(clap::Args)]
pub struct DownloadArgs {
    /// 模型档位:fast / accurate / all(默认 all)
    #[arg(long, default_value = "all", value_name = "SET")]
    pub profile: String,

    /// 模型目录(默认可执行文件同级 model/)
    #[arg(short, long, value_name = "DIR")]
    pub dir: Option<PathBuf>,

    /// 强制重新下载,忽略已存在且校验通过的文件
    #[arg(long)]
    pub force: bool,

    /// 只校验本地文件,不联网
    #[arg(long)]
    pub check: bool,

    /// 打印模型清单与下载地址后退出
    #[arg(long)]
    pub list: bool,
}

/// 全局通用参数。
#[derive(clap::Args)]
pub struct CommonArgs {
    /// 输出目录;每个输入生成同名文件(不指定则打印到 stdout)
    #[arg(short, long, global = true, value_name = "DIR")]
    pub output: Option<PathBuf>,

    /// 推理设备:cpu / auto(默认 cpu;GPU 加速需自行编译 cuda/directml feature)
    #[arg(long, global = true, default_value = "cpu", value_name = "DEVICE")]
    pub device: String,

    /// PDF 页码范围,如 1-3,5(1-based,默认全部)
    #[arg(long, global = true, value_name = "RANGES")]
    pub pages: Option<PageRanges>,

    /// PDF 渲染 DPI(默认 144)
    #[arg(long, global = true, default_value_t = 144.0, value_name = "DPI")]
    pub dpi: f32,
}

#[derive(clap::Args)]
pub struct ParseArgs {
    #[command(flatten)]
    pub common: CommonArgs,

    /// 使用精度优先档(默认快速档)
    #[arg(long)]
    pub accurate: bool,

    /// 文字模型:tiny / small / medium(默认随档位)
    #[arg(long, value_name = "ID")]
    pub text_model: Option<String>,

    /// 表格模型:none / slanet / slanet_plus / slanet_plus_v2 / slanext(默认随档位)
    #[arg(long, value_name = "ID")]
    pub table_model: Option<String>,

    /// 表格模式:auto(默认,有线表走单元格检测)/ e2e(有线表也走端到端)
    #[arg(long, value_name = "MODE")]
    pub table_mode: Option<String>,

    /// 公式模型:none / s / l / plus-s / plus-m / plus-l(默认随档位)
    #[arg(long, value_name = "ID")]
    pub formula_model: Option<String>,

    /// 输出格式:md / json / content_list / all(默认 all)
    #[arg(long, default_value = "all", value_name = "FORMAT")]
    pub format: String,

    /// 输入图片或 PDF 路径(可多个)
    #[arg(required = true, value_name = "INPUTS", num_args = 1..)]
    pub inputs: Vec<PathBuf>,
}

#[derive(clap::Args)]
pub struct OcrArgs {
    #[command(flatten)]
    pub common: CommonArgs,

    /// 使用精度优先档(默认快速档)
    #[arg(long)]
    pub accurate: bool,

    /// 文字模型:tiny / small / medium(默认随档位)
    #[arg(long, value_name = "ID")]
    pub text_model: Option<String>,

    /// 输入图片或 PDF 路径(可多个)
    #[arg(required = true, value_name = "INPUTS", num_args = 1..)]
    pub inputs: Vec<PathBuf>,
}

impl ParseArgs {
    pub fn format(&self) -> Format {
        Format::parse(&self.format).unwrap_or(Format::All)
    }
}
