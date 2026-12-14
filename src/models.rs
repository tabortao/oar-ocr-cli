//! 模型选择:把 CLI 上的语义化 ID 映射到具体 ONNX 文件。
//!
//! 档位只提供默认值,`--text-model` / `--table-model` / `--formula-model` 可分别覆盖,
//! 覆盖后所需模型由 [`ModelSelection::required_files`] 计算,交给 `download` 自动补齐。

use anyhow::{Result, bail};

use crate::pipeline::Profile;

/// 文字检测 + 识别 + 字典三件套。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextModel {
    Tiny,
    Small,
    Medium,
}

impl TextModel {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "tiny" => Ok(Self::Tiny),
            "small" => Ok(Self::Small),
            "medium" => Ok(Self::Medium),
            other => bail!("未知文字模型 {other:?},可选: tiny / small / medium"),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Tiny => "tiny",
            Self::Small => "small",
            Self::Medium => "medium",
        }
    }

    /// 依次是 det / rec / dict。
    pub fn files(self) -> [&'static str; 3] {
        match self {
            Self::Tiny => [
                "pp-ocrv6_tiny_det.onnx",
                "pp-ocrv6_tiny_rec.onnx",
                "ppocrv6_tiny_dict.txt",
            ],
            Self::Small => [
                "pp-ocrv6_small_det.onnx",
                "pp-ocrv6_small_rec.onnx",
                "ppocrv6_dict.txt",
            ],
            Self::Medium => [
                "pp-ocrv6_medium_det.onnx",
                "pp-ocrv6_medium_rec.onnx",
                "ppocrv6_dict.txt",
            ],
        }
    }
}

/// 表格无线结构模型。有线结构在本内核里只有 `slanext_wired.onnx` 一款,固定使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableModel {
    /// 关闭表格识别。
    None,
    /// SLANet(老款,最轻)。
    Slanet,
    /// SLANet+(快速档默认)。
    SlanetPlus,
    /// SLANet+ v2。
    SlanetPlusV2,
    /// SLANeXt wireless(精度档默认,对复杂表格更强)。
    Slanext,
}

impl TableModel {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "none" | "off" => Ok(Self::None),
            "slanet" => Ok(Self::Slanet),
            "slanet_plus" | "lite" => Ok(Self::SlanetPlus),
            "slanet_plus_v2" | "v2" => Ok(Self::SlanetPlusV2),
            "slanext" | "slanext_wireless" | "accurate" => Ok(Self::Slanext),
            other => bail!(
                "未知表格模型 {other:?},可选: none / slanet / slanet_plus / slanet_plus_v2 / slanext"
            ),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Slanet => "slanet",
            Self::SlanetPlus => "slanet_plus",
            Self::SlanetPlusV2 => "slanet_plus_v2",
            Self::Slanext => "slanext",
        }
    }

    /// 无线表格结构模型文件名,`None` 表示关闭表格。
    pub fn wireless(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Slanet => Some("slanet.onnx"),
            Self::SlanetPlus => Some("slanet_plus.onnx"),
            Self::SlanetPlusV2 => Some("slanet_plus_v2.onnx"),
            Self::Slanext => Some("slanext_wireless.onnx"),
        }
    }
}

/// 公式识别模型。tokenizer 全系列共用 `pp-formulanet-tokenizer.json`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormulaModel {
    None,
    S,
    L,
    PlusS,
    PlusM,
    PlusL,
}

impl FormulaModel {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "none" | "off" => Ok(Self::None),
            "s" | "pp-formulanet-s" => Ok(Self::S),
            "l" | "pp-formulanet-l" => Ok(Self::L),
            "plus-s" | "plus_s" => Ok(Self::PlusS),
            "plus-m" | "plus_m" => Ok(Self::PlusM),
            "plus-l" | "plus_l" => Ok(Self::PlusL),
            other => bail!("未知公式模型 {other:?},可选: none / s / l / plus-s / plus-m / plus-l"),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::S => "s",
            Self::L => "l",
            Self::PlusS => "plus-s",
            Self::PlusM => "plus-m",
            Self::PlusL => "plus-l",
        }
    }

    pub fn file(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::S => Some("pp-formulanet-s.onnx"),
            Self::L => Some("pp-formulanet-l.onnx"),
            Self::PlusS => Some("pp-formulanet_plus-s.onnx"),
            Self::PlusM => Some("pp-formulanet_plus-m.onnx"),
            Self::PlusL => Some("pp-formulanet_plus-l.onnx"),
        }
    }
}

/// 表格识别模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableMode {
    /// 有线表走单元格检测 + 结构拼接,无线表走端到端。
    Auto,
    /// 有线表也走端到端(不跑单元格检测),对规整表格更完整。**默认**。
    E2e,
}

impl TableMode {
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "e2e" => Ok(Self::E2e),
            other => bail!("未知表格模式 {other:?},可选: auto / e2e"),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::E2e => "e2e",
        }
    }
}

/// 一次解析的完整模型组合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelSelection {
    pub text: TextModel,
    pub table: TableModel,
    pub table_mode: TableMode,
    pub formula: FormulaModel,
}

impl ModelSelection {
    /// 档位默认值,再按显式传入的 ID 覆盖。
    pub fn resolve(
        profile: Profile,
        text: Option<&str>,
        table: Option<&str>,
        table_mode: Option<&str>,
        formula: Option<&str>,
    ) -> Result<Self> {
        let (t, b, f) = match profile {
            Profile::Fast => (TextModel::Small, TableModel::Slanext, FormulaModel::S),
            Profile::Accurate => (TextModel::Medium, TableModel::Slanext, FormulaModel::PlusL),
        };
        Ok(Self {
            text: match text {
                Some(v) => TextModel::parse(v)?,
                None => t,
            },
            table: match table {
                Some(v) => TableModel::parse(v)?,
                None => b,
            },
            table_mode: match table_mode {
                Some(v) => TableMode::parse(v)?,
                // 默认端到端:实测对三线表等规整表格更完整。
                None => TableMode::E2e,
            },
            formula: match formula {
                Some(v) => FormulaModel::parse(v)?,
                None => f,
            },
        })
    }

    /// 该组合需要的全部模型文件名(去重由调用方的清单查找完成)。
    pub fn required_files(self) -> Vec<&'static str> {
        let mut names = vec![
            "pp-doclayoutv4.onnx",
            self.text.files()[0],
            self.text.files()[1],
            self.text.files()[2],
        ];
        if self.table != TableModel::None {
            names.extend_from_slice(&[
                "pp-lcnet_x1_0_table_cls.onnx",
                "slanext_wired.onnx",
                "rt-detr-l_wired_table_cell_det.onnx",
                "table_structure_dict_ch.txt",
            ]);
            if let Some(wireless) = self.table.wireless() {
                names.push(wireless);
            }
        }
        if self.formula != FormulaModel::None {
            names.push("pp-formulanet-tokenizer.json");
            if let Some(file) = self.formula.file() {
                names.push(file);
            }
        }
        names
    }

    /// 一行摘要,供 `-v` 打印。
    pub fn summary(self) -> String {
        let table = if self.table == TableModel::None {
            "none".to_string()
        } else {
            format!("{}/{}", self.table.id(), self.table_mode.id())
        };
        format!(
            "文字={} 表格={} 公式={}",
            self.text.id(),
            table,
            self.formula.id()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_defaults() {
        let fast = ModelSelection::resolve(Profile::Fast, None, None, None, None).unwrap();
        assert_eq!(fast.text, TextModel::Small);
        assert_eq!(fast.table, TableModel::Slanext);
        assert_eq!(fast.table_mode, TableMode::E2e);
        assert_eq!(fast.formula, FormulaModel::S);
        let acc = ModelSelection::resolve(Profile::Accurate, None, None, None, None).unwrap();
        assert_eq!(acc.text, TextModel::Medium);
        assert_eq!(acc.table, TableModel::Slanext);
        assert_eq!(acc.table_mode, TableMode::E2e);
        assert_eq!(acc.formula, FormulaModel::PlusL);
    }

    #[test]
    fn overrides_apply() {
        let sel = ModelSelection::resolve(
            Profile::Fast,
            Some("tiny"),
            Some("slanet_plus"),
            Some("auto"),
            Some("plus-m"),
        )
        .unwrap();
        assert_eq!(sel.text, TextModel::Tiny);
        assert_eq!(sel.table, TableModel::SlanetPlus);
        assert_eq!(sel.table_mode, TableMode::Auto);
        assert_eq!(sel.formula, FormulaModel::PlusM);
        assert!(sel.required_files().contains(&"slanet_plus.onnx"));
        assert!(sel.required_files().contains(&"pp-formulanet_plus-m.onnx"));
    }

    #[test]
    fn none_disables_tables_and_formula() {
        let sel =
            ModelSelection::resolve(Profile::Fast, None, Some("none"), None, Some("off")).unwrap();
        let files = sel.required_files();
        assert!(!files.iter().any(|n| n.contains("table")));
        assert!(!files.iter().any(|n| n.contains("formulanet")));
    }

    #[test]
    fn invalid_ids_rejected() {
        assert!(TextModel::parse("huge").is_err());
        assert!(TableModel::parse("lynxtsr").is_err());
        assert!(FormulaModel::parse("gpt").is_err());
        assert!(TableMode::parse("fast").is_err());
    }
}
