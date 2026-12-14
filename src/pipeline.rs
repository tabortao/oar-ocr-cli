//! 双档位 OCR 流水线:组装 OARStructureBuilder,提供版面 + 文字 + 公式 + 表格识别。

use anyhow::{Result, bail};
use oar_ocr::core::config::{OrtExecutionProvider, OrtSessionConfig};
use oar_ocr::oarocr::{OARStructure, OARStructureBuilder};

use crate::models::{ModelSelection, TableMode};

/// PP-DocLayoutV4 未登记进 crates.io 0.11.2 的自动下载注册表(只到 V3),
/// 因此始终按绝对路径交给底层:文件由 `download` 模块(或 `parse` 的自动补齐)落到
/// exe 同级 `model/`,路径不存在时错误信息也能直接指出缺哪个文件。
fn v4_model() -> String {
    crate::model_dir()
        .join("pp-doclayoutv4.onnx")
        .to_string_lossy()
        .into_owned()
}

/// 模型档位。默认快速档。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Profile {
    /// 快速档:PP-OCRv6 Small + PP-FormulaNet-S + SLANeXt 表格(端到端)。
    #[default]
    Fast,
    /// 精度档:PP-OCRv6 Medium + PP-FormulaNet_plus-L + SLANeXt 表格(端到端)。
    Accurate,
}

/// 设备选择。默认 CPU(本机器子 7.5 无法用 VL,GPU 加速未编译)。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Device {
    #[default]
    Cpu,
    Auto,
}

impl Device {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "cpu" => Ok(Self::Cpu),
            "auto" => Ok(Self::Auto),
            other => bail!("不支持的设备 {other:?},仅支持 cpu / auto"),
        }
    }

    fn session_config(self) -> OrtSessionConfig {
        match self {
            Self::Cpu => {
                OrtSessionConfig::new().with_execution_providers(vec![OrtExecutionProvider::CPU])
            }
            Self::Auto => OrtSessionConfig::auto(),
        }
    }
}

/// 构建结构分析器。公式与表格模型由版面检测按需触发。
pub fn build(selection: ModelSelection, device: Device) -> Result<OARStructure> {
    let ort = device.session_config();
    Ok(builder(selection).ort_session(ort).build()?)
}

/// 按用户选择组装流水线:文字三件套 + 可选表格 + 可选公式。
fn builder(sel: ModelSelection) -> OARStructureBuilder {
    let [det, rec, dict] = sel.text.files();
    let mut b = OARStructureBuilder::new(v4_model())
        .layout_model_name("PP-DocLayoutV4")
        .with_ocr(det, rec, dict);

    if sel.table.wireless().is_some() {
        b = b
            .with_table_classification("pp-lcnet_x1_0_table_cls.onnx")
            .with_wired_table_structure("slanext_wired.onnx")
            .with_wireless_table_structure(sel.table.wireless().unwrap())
            .with_wired_table_cell_detection("rt-detr-l_wired_table_cell_det.onnx")
            .table_structure_dict_path("table_structure_dict_ch.txt");
        if sel.table_mode == TableMode::E2e {
            // 有线表也走端到端,跳过单元格检测。
            b = b.use_e2e_wired_table_rec(true);
        }
    }

    if let Some(formula) = sel.formula.file() {
        b = b.with_formula_recognition(formula, "pp-formulanet-tokenizer.json", "pp_formulanet");
    }

    b
}
