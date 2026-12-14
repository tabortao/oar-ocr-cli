//! 模型下载:从 ModelScope 拉取 ONNX 模型,支持断点续传、失败重试与 SHA-256 校验。
//!
//! ## 为什么不用库自带的下载
//!
//! `oar-ocr` 的 `auto-download` 一次性流式写入:连接中断就从头再来(700 MB 白下),
//! 无进度显示,且 `pp-doclayoutv4.onnx` 不在它 0.11.2 的注册表里(注册表只到 V3)。
//!
//! 本模块做三件事补上:
//! 1. **断点续传** —— 先落 `.part` 临时文件,重试/重跑时用 HTTP `Range` 从断点续;
//! 2. **可观测** —— 进度、速度、剩余时间直接打到 stderr;
//! 3. **完整清单** —— 内置 V4 与两档位全部模型的大小与 SHA-256,不在库里就自己带。
//!
//! ## 下载地址规则
//!
//! ModelScope 的稳定入口是 API 端点,它返回 302 跳转到 **带时效签名的 CDN 直链**:
//!
//! ```text
//! https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=<文件名>
//!   -> 302 -> https://cdn-lfs-cn-1.modelscope.cn/prod/lfs-objects/...&auth_key=<过期时间戳-签名>
//! ```
//!
//! 因为 `auth_key` 会过期,**CDN 直链不能保存复用**;每次下载都重新解析 Location。
//! 备用入口是 `https://modelscope.cn/models/greatv/oar-ocr/resolve/master/<文件名>`,
//! 同样 302 到 CDN。

use anyhow::{Context, Result, anyhow, bail};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// ModelScope 上托管模型的仓库。
pub const MODELSCOPE_REPO: &str = "greatv/oar-ocr";
/// 仓库分支/版本。
pub const REVISION: &str = "master";

/// 单个文件的最大重试次数。
const RETRIES: u32 = 4;

const FAST: u8 = 1;
const ACCURATE: u8 = 2;

/// 模型档位集合(与 `pipeline::Profile` 对应,另加 `All`)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSet {
    Fast,
    Accurate,
    All,
}

impl ModelSet {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "fast" => Ok(Self::Fast),
            "accurate" => Ok(Self::Accurate),
            "all" => Ok(Self::All),
            other => bail!("不支持的档位 {other:?},仅支持 fast / accurate / all"),
        }
    }

    fn matches(self, flags: u8) -> bool {
        match self {
            Self::Fast => flags & FAST != 0,
            Self::Accurate => flags & ACCURATE != 0,
            Self::All => true,
        }
    }
}

/// 一个需要落地的模型文件。
#[derive(Clone, Copy)]
pub struct ModelSpec {
    pub name: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    /// 用途说明,用于 `download --list` 与文档。
    pub usage: &'static str,
    flags: u8,
}

/// CLI 用到的全部模型。大小与 SHA-256 与 ModelScope 仓库一致。
static MODELS: &[ModelSpec] = &[
    // ---- 两档共用 ----
    ModelSpec {
        name: "pp-doclayoutv4.onnx",
        size: 136864450,
        sha256: "88729081d05408c7435a0c8766dc62f03d655767cca220bae00742e7a0cdf49a",
        usage: "版面检测 + 阅读顺序",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "pp-lcnet_x1_0_table_cls.onnx",
        size: 6776998,
        sha256: "61ed75151cadba903ec5182f1ffc59e961e52de501c61c5ffeb466346fc65040",
        usage: "表格/非表格分类",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "slanext_wired.onnx",
        size: 367743373,
        sha256: "0d1efd752685f42271326eeca93f321fc6ba6d6f75ff491f31f40556dcecc4af",
        usage: "有线表格结构",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "rt-detr-l_wired_table_cell_det.onnx",
        size: 129331821,
        sha256: "238dfece5c48d926a3ebac07341eb197f35038f5f5ca79dc6f75fa9686853f6d",
        usage: "有线表格单元格检测",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "table_structure_dict_ch.txt",
        size: 578,
        sha256: "68d344a84b726e043f390122240ff2b2ced2949b2a80ce9b61ae955054d190ef",
        usage: "表格结构字典",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "ppocrv6_dict.txt",
        size: 74947,
        sha256: "b5f2bfe2bdd9448429e3e82b51c789775d9b42f2403d082b00662eb77e401c5d",
        usage: "PP-OCRv6 全字库字典",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "pp-formulanet-tokenizer.json",
        size: 2140014,
        sha256: "2811d82701ec97c192fa256aa2b4516929373870ae660326cc5b1dc879b95ff2",
        usage: "公式识别 tokenizer",
        flags: FAST | ACCURATE,
    },
    // ---- 快速档 ----
    ModelSpec {
        name: "pp-ocrv6_small_det.onnx",
        size: 9880512,
        sha256: "d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e",
        usage: "文字检测(small)",
        flags: FAST,
    },
    ModelSpec {
        name: "pp-ocrv6_small_rec.onnx",
        size: 21159378,
        sha256: "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
        usage: "文字识别(small)",
        flags: FAST,
    },
    ModelSpec {
        name: "slanet_plus.onnx",
        size: 7782138,
        sha256: "3a96a71719247c5d94992fca31266b598c54740388de371f0c75077e2a9e0b55",
        usage: "无线表格结构(轻量,可选)",
        flags: 0,
    },
    ModelSpec {
        name: "pp-formulanet-s.onnx",
        size: 231878904,
        sha256: "0ee32c7bfbd9e586364f89f71860476ccb5334e35674a61f3df5e0553d6a6dcc",
        usage: "公式识别(S)",
        flags: FAST,
    },
    // ---- 精度档 ----
    ModelSpec {
        name: "pp-ocrv6_medium_det.onnx",
        size: 62032837,
        sha256: "eb13b44b25bb36f89528b68720af8a61d9cf381176107f465db1757b65d086e1",
        usage: "文字检测(medium)",
        flags: ACCURATE,
    },
    ModelSpec {
        name: "pp-ocrv6_medium_rec.onnx",
        size: 76554979,
        sha256: "9c09abf0957f7968c7586464b7397b84ad2387a0497a351af40e9acc71b673ba",
        usage: "文字识别(medium)",
        flags: ACCURATE,
    },
    ModelSpec {
        name: "slanext_wireless.onnx",
        size: 367743373,
        sha256: "9bc8f145da44766c11acef4e436a58da8fb192ef50dc7ffc2d7fcdf82ae66419",
        usage: "无线表格结构(SLANeXt,默认)",
        flags: FAST | ACCURATE,
    },
    ModelSpec {
        name: "pp-formulanet_plus-l.onnx",
        size: 733525676,
        sha256: "b4924d69c731365048de3d11a5d1829f3dfd8b98b4dbfd82437f934c2611934f",
        usage: "公式识别(plus-L)",
        flags: ACCURATE,
    },
    // ---- 可选模型:不属于任何默认档位,flags=0,由 CLI 参数显式选择时补齐 ----
    ModelSpec {
        name: "pp-ocrv6_tiny_det.onnx",
        size: 1780590,
        sha256: "193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8",
        usage: "文字检测(tiny,可选)",
        flags: 0,
    },
    ModelSpec {
        name: "pp-ocrv6_tiny_rec.onnx",
        size: 4462639,
        sha256: "9ef676d6ed3c88256a2d92c640c44f25b0c40947e111b14b8be8f594091563e6",
        usage: "文字识别(tiny,可选)",
        flags: 0,
    },
    ModelSpec {
        name: "ppocrv6_tiny_dict.txt",
        size: 27156,
        sha256: "c5cbe34ef40c29c4df07ed012bf96569cb69a2d2a01a07027e9f13cb832bd9cd",
        usage: "PP-OCRv6 tiny 精简字典(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "slanet.onnx",
        size: 7782138,
        sha256: "ebb506f2af6ba26502bb857b6f82a06af12c5231a1c52146a473b2c90205df3b",
        usage: "无线表格结构 SLANet(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "slanet_plus_v2.onnx",
        size: 7781255,
        sha256: "e0bff8da087f9b83629f1e1a6e0f8252fc2de85a7d80415b3510fc521338da3d",
        usage: "无线表格结构 SLANet+ v2(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "pp-formulanet-l.onnx",
        size: 730379948,
        sha256: "e408f1d4e6d67c694a2c8f75dfd17d2e2668b1191c3c68d029d445b133be4bb5",
        usage: "公式识别 L(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "pp-formulanet_plus-s.onnx",
        size: 231878904,
        sha256: "449d205c8fb2fe0a9b134a5e4a0f2421c2e7812fd902ea67dfda4e9ef4588978",
        usage: "公式识别 plus-S(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "pp-formulanet_plus-m.onnx",
        size: 592372919,
        sha256: "9e3539c2b4eeed28f2d35e342fd5bb0bdaa7f6034a475fc7e890c92780910618",
        usage: "公式识别 plus-M(可选)",
        flags: 0,
    },
    ModelSpec {
        name: "rt-detr-l_wireless_table_cell_det.onnx",
        size: 129331821,
        sha256: "3b373ba8467403956e2f043bfc00fba8a147fcb18c6988b898776d5cd523f520",
        usage: "无线表格单元格检测(可选,预留)",
        flags: 0,
    },
];

/// 实际使用的仓库:默认官方仓库,可用 `OAR_MODEL_REPO` 覆盖(自建镜像)。
pub fn repo() -> String {
    match std::env::var("OAR_MODEL_REPO") {
        Ok(v) if !v.trim().is_empty() => v.trim().to_string(),
        _ => MODELSCOPE_REPO.to_string(),
    }
}

/// 仓库内子目录前缀,可用 `OAR_MODEL_PREFIX` 指定(自建镜像把模型放在子目录时)。
/// 返回值要么为空,要么以 `/` 结尾,方便直接拼文件名。
pub fn prefix() -> String {
    let raw = std::env::var("OAR_MODEL_PREFIX").unwrap_or_default();
    let t = raw.trim();
    if t.is_empty() {
        String::new()
    } else if t.ends_with('/') {
        t.to_string()
    } else {
        format!("{t}/")
    }
}

/// ModelScope API 入口(稳定,302 到 CDN)。
pub fn api_url(name: &str) -> String {
    format!(
        "https://www.modelscope.cn/api/v1/models/{}/repo?Revision={REVISION}&FilePath={}{name}",
        repo(),
        prefix()
    )
}

/// ModelScope resolve 入口(备用,同样 302 到 CDN)。
pub fn resolve_url(name: &str) -> String {
    format!(
        "https://modelscope.cn/models/{}/resolve/{REVISION}/{}{name}",
        repo(),
        prefix()
    )
}

/// 列出某档位需要的模型。
pub fn specs(set: ModelSet) -> Vec<&'static ModelSpec> {
    MODELS.iter().filter(|m| set.matches(m.flags)).collect()
}

/// 按文件名查找。
pub fn find(name: &str) -> Option<&'static ModelSpec> {
    MODELS.iter().find(|m| m.name == name)
}

/// 下载报告的详细程度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    /// 只在确有下载时打一行汇总(供 `parse` 自动补齐时使用)。
    Brief,
    /// 每个文件一行状态(供 `download` 子命令使用)。
    Full,
}

/// 下载/校验结果汇总。
#[derive(Default, Debug)]
pub struct Summary {
    pub total: usize,
    pub skipped: usize,
    pub downloaded: usize,
    pub bytes: u64,
    pub elapsed: Duration,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} 个模型:新增 {} 个({}),已存在 {} 个,耗时 {:.1}s",
            self.total,
            self.downloaded,
            human_size(self.bytes),
            self.skipped,
            self.elapsed.as_secs_f64()
        )
    }
}

/// 确保某档位的模型都已就绪,缺失的自动下载(支持断点续传)。
pub fn ensure(set: ModelSet, dir: &Path, force: bool, report: Report) -> Result<Summary> {
    ensure_specs(&specs(set), dir, force, report)
}

/// 按给定清单确保文件就绪。
pub fn ensure_specs(
    list: &[&'static ModelSpec],
    dir: &Path,
    force: bool,
    report: Report,
) -> Result<Summary> {
    fs::create_dir_all(dir).with_context(|| format!("创建模型目录失败: {}", dir.display()))?;

    let total = list.len();
    let agent = build_agent()?;
    let started = Instant::now();
    let mut summary = Summary {
        total,
        ..Summary::default()
    };

    for (idx, spec) in list.iter().enumerate() {
        let target = dir.join(spec.name);
        if !force && cached_ok(&target, spec)? {
            summary.skipped += 1;
            if report == Report::Full {
                eprintln!("[{}/{}] {:<38} 已存在,校验通过", idx + 1, total, spec.name);
            }
            continue;
        }
        download_one(&agent, spec, &target, idx + 1, total)?;
        summary.downloaded += 1;
        summary.bytes += spec.size;
    }

    summary.elapsed = started.elapsed();
    if report == Report::Brief && summary.downloaded > 0 {
        eprintln!("模型已就绪:{summary}");
    }
    Ok(summary)
}

/// 只校验不下载,返回缺失或损坏的文件名。
pub fn check(set: ModelSet, dir: &Path) -> Result<Vec<&'static str>> {
    let mut bad = Vec::new();
    for spec in specs(set) {
        if !cached_ok(&dir.join(spec.name), spec)? {
            bad.push(spec.name);
        }
    }
    Ok(bad)
}

/// 打印模型清单(文件名、大小、用途、下载地址)。
pub fn print_list(set: ModelSet) {
    let list = specs(set);
    println!("{:<38} {:>10}  {:<22} 用途", "文件", "大小", "档位");
    println!("{}", "-".repeat(96));
    for spec in &list {
        let profiles = if spec.flags == 0 {
            "optional"
        } else if spec.flags & FAST != 0 && spec.flags & ACCURATE != 0 {
            "fast + accurate"
        } else if spec.flags & FAST != 0 {
            "fast"
        } else {
            "accurate"
        };
        println!(
            "{:<38} {:>10}  {:<22} {}",
            spec.name,
            human_size(spec.size),
            profiles,
            spec.usage
        );
    }
    println!();
    println!("下载地址(ModelScope 仓库 {MODELSCOPE_REPO}):");
    for spec in &list {
        println!("  {}  ->  {}", spec.name, api_url(spec.name));
    }
    println!();
    println!(
        "合计:{} 个文件,{}",
        list.len(),
        human_size(list.iter().map(|s| s.size).sum())
    );
}

fn build_agent() -> Result<ureq::Agent> {
    Ok(ureq::Agent::config_builder()
        // 自行处理 3xx:需要读取 Location 才能拿到 CDN 直链。
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .timeout_global(Some(Duration::from_secs(3600)))
        .user_agent(concat!("suizhi-oar-ocr/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent())
}

/// 解析出当前时刻可用的 CDN 直链(签名带时效,故不缓存)。
fn resolve_cdn(agent: &ureq::Agent, name: &str) -> Result<String> {
    let mut last: Option<anyhow::Error> = None;
    for url in [api_url(name), resolve_url(name)] {
        match agent.get(url.as_str()).call() {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if (300..400).contains(&status) {
                    if let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok())
                    {
                        return Ok(loc.to_string());
                    }
                    last = Some(anyhow!("{url} 返回 {status} 但没有 Location 头"));
                } else if status == 200 {
                    return Ok(url);
                } else {
                    last = Some(anyhow!("{url} 返回 HTTP {status}"));
                }
            }
            Err(e) => last = Some(anyhow!("请求 {url} 失败: {e}")),
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("无法获取 {name} 的下载地址")))
}

fn partial_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("model");
    target.with_file_name(format!(".{name}.part"))
}

fn sidecar_path(target: &Path) -> Option<PathBuf> {
    let name = target.file_name()?.to_str()?;
    Some(target.with_file_name(format!(".{name}.sha256")))
}

/// 已存在且校验通过(优先信任 sidecar,避免每次重算 700 MB)。
fn cached_ok(path: &Path, spec: &ModelSpec) -> Result<bool> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(anyhow!("读取 {} 信息失败: {e}", path.display())),
    };
    if !meta.is_file() || meta.len() != spec.size {
        return Ok(false);
    }
    if let Some(sidecar) = sidecar_path(path)
        && let Ok(content) = fs::read_to_string(&sidecar)
        && content.trim().eq_ignore_ascii_case(spec.sha256)
    {
        return Ok(true);
    }
    let hash = sha256_file(path)?;
    if hash.eq_ignore_ascii_case(spec.sha256) {
        let _ = write_sidecar(path, spec.sha256);
        Ok(true)
    } else {
        Ok(false)
    }
}

fn write_sidecar(path: &Path, hash: &str) -> Result<()> {
    if let Some(sidecar) = sidecar_path(path) {
        fs::write(sidecar, hash)?;
    }
    Ok(())
}

/// 下载单文件:重试 + 续传 + 校验,成功后才替换正式文件。
fn download_one(
    agent: &ureq::Agent,
    spec: &ModelSpec,
    target: &Path,
    idx: usize,
    total: usize,
) -> Result<()> {
    let part = partial_path(target);
    let mut last: Option<anyhow::Error> = None;

    for attempt in 1..=RETRIES {
        match attempt_once(agent, spec, target, &part, idx, total) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let resumed = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                eprintln!(
                    "    第 {attempt}/{RETRIES} 次失败,已保留 {} 可续传,原因: {e}",
                    human_size(resumed)
                );
                last = Some(e);
                if attempt < RETRIES {
                    // 简单退避:1s、2s、4s
                    std::thread::sleep(Duration::from_secs(1u64 << (attempt - 1)));
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("{} 下载失败", spec.name)))
}

fn attempt_once(
    agent: &ureq::Agent,
    spec: &ModelSpec,
    target: &Path,
    part: &Path,
    idx: usize,
    total: usize,
) -> Result<()> {
    // 临时文件已完整(上次下完但没来得及改名)时直接校验收尾。
    let existing = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if existing > spec.size {
        fs::remove_file(part).ok();
    } else if existing == spec.size && existing > 0 {
        return finalize(spec, part, target, idx, total);
    }

    let offset = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let cdn = resolve_cdn(agent, spec.name)?;

    let mut request = agent.get(cdn.as_str());
    if offset > 0 {
        request = request.header("Range", format!("bytes={offset}-"));
    }
    let resp = request
        .call()
        .with_context(|| format!("请求 {} 失败", spec.name))?;

    let status = resp.status().as_u16();
    let (append, base) = match status {
        200 => (false, 0u64),
        206 => (true, offset),
        416 => {
            // 服务器认为 range 越界:临时文件异常,清掉重来。
            fs::remove_file(part).ok();
            bail!("续传区间被拒绝(HTTP 416),已重置临时文件");
        }
        other => bail!("下载 {} 返回 HTTP {other}", spec.name),
    };

    let mut file = if append {
        OpenOptions::new()
            .append(true)
            .open(part)
            .with_context(|| format!("打开临时文件 {} 失败", part.display()))?
    } else {
        File::create(part).with_context(|| format!("创建临时文件 {} 失败", part.display()))?
    };

    let mut progress = Progress::new(spec, idx, total, base);
    if base > 0 {
        progress.resumed(base);
    }
    let mut body = resp.into_body().into_reader();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = body
            .read(&mut buf)
            .with_context(|| format!("读取 {} 数据流失败", spec.name))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .with_context(|| format!("写入 {} 失败", part.display()))?;
        progress.advance(n as u64);
    }
    file.flush().ok();
    file.sync_all().ok();
    drop(file);
    progress.finish();

    finalize(spec, part, target, idx, total)
}

/// 校验临时文件后原子改名,并写入 sidecar。
fn finalize(spec: &ModelSpec, part: &Path, target: &Path, idx: usize, total: usize) -> Result<()> {
    let len = fs::metadata(part)
        .with_context(|| format!("读取 {} 失败", part.display()))?
        .len();
    if len != spec.size {
        fs::remove_file(part).ok();
        bail!(
            "{} 大小不符:实际 {len} 字节,应为 {} 字节",
            spec.name,
            spec.size
        );
    }
    let hash = sha256_file(part)?;
    if !hash.eq_ignore_ascii_case(spec.sha256) {
        fs::remove_file(part).ok();
        bail!(
            "{} SHA-256 不符:实际 {hash},应为 {}",
            spec.name,
            spec.sha256
        );
    }
    if target.exists() {
        fs::remove_file(target).ok();
    }
    fs::rename(part, target)
        .with_context(|| format!("重命名 {} -> {} 失败", part.display(), target.display()))?;
    let _ = write_sidecar(target, spec.sha256);
    eprintln!(
        "[{idx}/{total}] {:<38} 完成 {} (SHA-256 已校验)",
        spec.name,
        human_size(spec.size)
    );
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("打开 {} 失败", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .with_context(|| format!("读取 {} 失败", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    Ok(out)
}

fn human_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b >= 1024.0 * MB {
        format!("{:.2} GB", b / (1024.0 * MB))
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 单文件进度条(写到 stderr,不污染 stdout 的 Markdown)。
struct Progress {
    label: String,
    total: u64,
    done: u64,
    started: Instant,
    last_paint: Instant,
}

impl Progress {
    fn new(spec: &ModelSpec, idx: usize, total: usize, base: u64) -> Self {
        let now = Instant::now();
        Self {
            label: format!("[{idx:>2}/{total}] {:<38}", spec.name),
            total: spec.size,
            done: base,
            started: now,
            last_paint: now - Duration::from_secs(1),
        }
    }

    fn resumed(&mut self, base: u64) {
        eprint!("{} 从 {} 处续传 ...\r", self.label, human_size(base));
    }

    fn advance(&mut self, n: u64) {
        self.done += n;
        if self.last_paint.elapsed() >= Duration::from_millis(200) {
            self.paint();
            self.last_paint = Instant::now();
        }
    }

    fn paint(&self) {
        let pct = if self.total == 0 {
            100.0
        } else {
            (self.done as f64 / self.total as f64 * 100.0).min(100.0)
        };
        let elapsed = self.started.elapsed().as_secs_f64();
        // 刚开始的几百毫秒内样本太少,速度会虚高到 GB/s 级,直接显示占位符。
        let (speed_text, eta_text) = if elapsed >= 0.5 {
            let speed = self.done as f64 / elapsed;
            let eta = if speed > 1.0 {
                (self.total.saturating_sub(self.done)) as f64 / speed
            } else {
                0.0
            };
            (
                format!("{:>8}/s", human_size(speed as u64)),
                format!("{:.0}s", eta),
            )
        } else {
            ("     --/s".to_string(), "--".to_string())
        };
        let width = 24usize;
        let filled = ((pct / 100.0) * width as f64).round() as usize;
        let bar = format!("{}{}", "#".repeat(filled), "-".repeat(width - filled));
        eprint!(
            "{} [{}] {:>5.1}%  {}  剩 {:>5}\r",
            self.label, bar, pct, speed_text, eta_text
        );
    }

    fn finish(&mut self) {
        self.paint();
        eprintln!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_and_accurate_sets_are_distinct_and_overlap() {
        let fast = specs(ModelSet::Fast);
        let accurate = specs(ModelSet::Accurate);
        let all = specs(ModelSet::All);
        assert!(fast.iter().any(|s| s.name == "pp-ocrv6_small_det.onnx"));
        assert!(
            accurate
                .iter()
                .any(|s| s.name == "pp-ocrv6_medium_det.onnx")
        );
        assert!(fast.iter().all(|s| s.name != "pp-ocrv6_medium_det.onnx"));
        // 共用模型只应出现一次,不重复。
        let names: Vec<_> = all.iter().map(|s| s.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names.len(), sorted.len());
    }

    #[test]
    fn urls_point_at_modelscope_repo() {
        let u = api_url("pp-formulanet-s.onnx");
        assert!(u.starts_with("https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo"));
        assert!(u.contains("FilePath=pp-formulanet-s.onnx"));
        let r = resolve_url("pp-formulanet-s.onnx");
        assert!(r.starts_with("https://modelscope.cn/models/greatv/oar-ocr/resolve/master/"));
    }

    #[test]
    fn v4_is_registered_even_though_library_omits_it() {
        let spec = find("pp-doclayoutv4.onnx").expect("V4 必须内置");
        assert_eq!(spec.size, 136864450);
    }

    #[test]
    fn human_size_formats() {
        assert_eq!(human_size(578), "578 B");
        assert_eq!(human_size(9_880_512), "9.4 MB");
        assert_eq!(human_size(733_525_676), "699.5 MB");
    }
}
