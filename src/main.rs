//! suizhi-oar-ocr:图片/PDF OCR,输出 MinerU 风格 Markdown、JSON 与 content_list.json。

mod cli;
mod download;
mod input;
mod mineru;
mod models;
mod output;
mod pipeline;
mod underlines;

use anyhow::{Context, Result, bail};
use clap::Parser;
use cli::{Cli, Command, DownloadArgs, ParseArgs};
use download::{ModelSet, Report};
use input::Input;
use models::{ModelSelection, TextModel};
use oar_ocr::oarocr::{OAROCRBuilder, PpOcrV6Size};
use output::Writer;
use pipeline::{Device, Profile};
use std::path::{Path, PathBuf};

/// 模型目录:默认是可执行文件同级的 `model/`,可用 `OAR_MODEL_DIR` 覆盖。
/// 宿主程序(例如插件化后的桌面端)把模型放在与版本无关的目录,升级插件
/// 时就不必重新下载几百 MB。
pub(crate) fn model_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("OAR_MODEL_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    let exe = std::env::current_exe().expect("无法定位可执行文件路径");
    exe.parent()
        .expect("无法定位可执行文件所在目录")
        .join("model")
}

fn main() -> Result<()> {
    // 让 oar-ocr 的自动下载/缓存查找都落到 exe 同级的 model 目录。
    // 单线程启动阶段设置,无并发竞争;edition 2024 下 set_var 标记为 unsafe。
    let dir = model_dir();
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("创建模型目录失败: {}", dir.display()))?;
    // SAFETY: 在 main 起始、任何线程创建之前设置进程级环境变量。
    unsafe { std::env::set_var("OAR_HOME", &dir) };

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    match &cli.command {
        Command::Parse(args) => run_parse(args, cli.verbose),
        Command::Ocr(args) => run_ocr(args, cli.verbose),
        Command::Download(args) => run_download(args),
    }
}

/// 预下载 / 校验模型。
fn run_download(args: &DownloadArgs) -> Result<()> {
    let set = ModelSet::parse(&args.profile)?;
    let dir = args.dir.clone().unwrap_or_else(model_dir);

    if args.list {
        download::print_list(set);
        return Ok(());
    }

    println!("模型目录: {}", dir.display());
    if args.check {
        let bad = download::check(set, &dir)?;
        if bad.is_empty() {
            println!("全部就绪,无需下载。");
            return Ok(());
        }
        println!("缺失或损坏 {} 个:", bad.len());
        for name in bad {
            println!("  - {name}");
        }
        bail!(
            "请运行 `suizhi-oar-ocr download --profile {}` 补齐",
            args.profile
        );
    }

    let summary = download::ensure(set, &dir, args.force, Report::Full)?;
    println!("{summary}");
    Ok(())
}

/// 自动补齐模型(可用 `OAR_NO_AUTO_DOWNLOAD=1` 关闭,便于离线环境自行预置)。
fn auto_ensure(list: &[&'static download::ModelSpec]) -> Result<()> {
    if std::env::var_os("OAR_NO_AUTO_DOWNLOAD").is_some() {
        return Ok(());
    }
    download::ensure_specs(list, &model_dir(), false, Report::Brief).context(
        "模型准备失败(可用 `suizhi-oar-ocr download` 单独重试,或设置 OAR_NO_AUTO_DOWNLOAD=1 跳过)",
    )?;
    Ok(())
}

/// 主命令:版面 + 文字 + 公式 + 表格。
fn run_parse(args: &ParseArgs, verbose: bool) -> Result<()> {
    let device = Device::parse(&args.common.device)?;
    let profile = if args.accurate {
        Profile::Accurate
    } else {
        Profile::Fast
    };
    let format = args.format();

    let selection = ModelSelection::resolve(
        profile,
        args.text_model.as_deref(),
        args.table_model.as_deref(),
        args.table_mode.as_deref(),
        args.formula_model.as_deref(),
    )?;

    // 先确保模型齐备(缺失则断点续传式下载),再构建流水线;
    // 按实际选择的组合补齐,覆盖默认档位时也能自动拿到对应模型。
    let specs: Vec<&'static download::ModelSpec> = selection
        .required_files()
        .iter()
        .filter_map(|name| download::find(name))
        .collect();
    auto_ensure(&specs)?;

    if verbose {
        eprintln!(
            "档位: {:?} | 设备: {:?} | 格式: {:?} | 模型: {}",
            profile,
            device,
            format,
            selection.summary()
        );
    }

    let structure = pipeline::build(selection, device)
        .context("构建 OCR 流水线失败(首次运行需下载模型,请保持网络畅通)")?;

    for path in &args.inputs {
        let input = Input::open(path, args.common.pages.as_ref())?;
        let stem = file_stem(path);
        let mut writer = Writer::new(format, args.common.output.as_deref(), &stem);

        for page in &input.pages {
            let image = input.render(*page, args.common.dpi)?;
            let (width, height) = (image.width(), image.height());
            if verbose {
                eprintln!("处理 {} 第 {page} 页 ({width}x{height})", path.display());
            }
            let result = structure
                .predict_image(image.clone())
                .with_context(|| format!("解析 {} 第 {page} 页失败", path.display()))?;
            writer.push(&result, width, height, &image);
        }

        if let Some(text) = writer.finish()? {
            println!("{text}");
        }
    }
    Ok(())
}

/// 纯文字命令:仅 PP-OCRv6,不加载版面/公式/表格模型。
fn run_ocr(args: &cli::OcrArgs, verbose: bool) -> Result<()> {
    let device = Device::parse(&args.common.device)?;
    let profile = if args.accurate {
        Profile::Accurate
    } else {
        Profile::Fast
    };
    let text = match args.text_model.as_deref() {
        Some(v) => TextModel::parse(v)?,
        None => match profile {
            Profile::Fast => TextModel::Small,
            Profile::Accurate => TextModel::Medium,
        },
    };
    let size = match text {
        TextModel::Tiny => PpOcrV6Size::Tiny,
        TextModel::Small => PpOcrV6Size::Small,
        TextModel::Medium => PpOcrV6Size::Medium,
    };
    if verbose {
        eprintln!("OCR 文字模型: {}", text.id());
    }

    // 纯 OCR 只需要 det/rec/dict 三个文件,按所选文字模型补齐。
    let specs: Vec<&'static download::ModelSpec> = text
        .files()
        .iter()
        .filter_map(|name| download::find(name))
        .collect();
    auto_ensure(&specs)?;

    let ort = match device {
        Device::Cpu => oar_ocr::core::config::OrtSessionConfig::new()
            .with_execution_providers(vec![oar_ocr::core::config::OrtExecutionProvider::CPU]),
        Device::Auto => oar_ocr::core::config::OrtSessionConfig::auto(),
    };

    let ocr = OAROCRBuilder::pp_ocrv6(size)
        .ort_session(ort)
        .build()
        .context("构建纯 OCR 流水线失败")?;

    for path in &args.inputs {
        let input = Input::open(path, args.common.pages.as_ref())?;
        let stem = file_stem(path);
        let mut lines: Vec<String> = Vec::new();

        for page in &input.pages {
            let image = input.render(*page, args.common.dpi)?;
            if verbose {
                eprintln!("OCR {} 第 {page} 页", path.display());
            }
            let results = ocr
                .predict(vec![image])
                .with_context(|| format!("OCR {} 第 {page} 页失败", path.display()))?;
            for result in results {
                for region in result.text_regions {
                    if let Some((text, _)) = region.text_with_confidence() {
                        lines.push(text.to_string());
                    }
                }
            }
        }

        let text = lines.join("\n");
        write_or_print(args.common.output.as_deref(), &stem, "txt", &text)?;
    }
    Ok(())
}

fn write_or_print(dir: Option<&Path>, stem: &str, ext: &str, content: &str) -> Result<()> {
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join(format!("{stem}.{ext}")), content)?;
    } else {
        println!("{content}");
    }
    Ok(())
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output")
        .to_string()
}
