# suizhi-oar-ocr 开发计划

> 版本:1.0 · 状态:已确认,执行中 · 日期:2026-12-13

## 一、目标

一个 Rust 命令行工具,基于 `oar-ocr` 的传统 ONNX 路线,把图片/PDF 转成 **MinerU 风格输出**:内联 LaTeX 的 Markdown + HTML 表格,以及 MinerU 原生 `content_list.json`,供其他项目消费。扫描内容以数学、物理公式为主。

## 二、硬件约束与路线选择(已实测)

| 项目 | 实测值 |
| --- | --- |
| CPU | Intel i5-10400F(6 核 12 线程) |
| 内存 | 24 GB |
| 显卡 | NVIDIA GTX 1650 SUPER,4 GB,算力 **7.5**(Turing),驱动 610.47 |
| CUDA Toolkit | **未安装**(无 nvcc) |

- `oar-ocr-vl`(PaddleOCR-VL / GLM-OCR / HunyuanOCR 等)的 CUDA 自定义 kernel 要求算力 **≥8.0**,且依赖 BF16 与大显存 → **本机构建不可用,排除**。
- `oar-ocr` 传统 ONNX 路线基于 ONNX Runtime,CPU 即可运行,公式识别由独立的 PP-FormulaNet 完成 → **唯一可行路线**。
- 结论:依赖 `oar-ocr` crate,feature 用 `auto-download` + `simd`;GPU 加速先不启用,代码预留 `--device` 开关,后续可接 DirectML(Windows DX12,免装 CUDA Toolkit)。

## 三、模型配置(双档位,默认快速档)

### 快速档(默认,`--fast`)
| 环节 | 模型 | 大小 |
| --- | --- | --- |
| 文字检测 | PP-OCRv6 small det | 9.4 MB |
| 文字识别 | PP-OCRv6 small rec + 全字库 dict | ~28 MB |
| 版面+阅读顺序 | PP-DocLayoutV4 | 130 MB |
| 公式→LaTeX | PP-FormulaNet-S + tokenizer | 223 MB |
| 表格 | SLANet+ / SLAnEt(wireless)+cell det | ~135 MB |

### 精度档(`--accurate`)
| 环节 | 模型 | 大小 |
| --- | --- | --- |
| 文字检测 | PP-OCRv6 medium det | 59 MB |
| 文字识别 | PP-OCRv6 medium rec + dict | 93 MB |
| 版面+阅读顺序 | PP-DocLayoutV4 | 130 MB |
| 公式→LaTeX | PP-FormulaNet_plus-L + tokenizer | 701 MB |
| 表格 | rt-detr-l cell det + SLANeXt wired/wireless | ~820 MB |

公式与表格模型仅在版面检测到对应区域时加载使用。首次运行经 ModelScope 自动下载到 `~/.oar`(SHA-256 校验),之后离线复用。

## 四、输出格式

1. **Markdown**(`--format md`):`StructureResult::to_markdown()`,公式内联 `$...$`/`$$...$$`,表格 HTML。
2. **统一 page JSON**(`--format json`):`StructureResult::to_json(w,h)`,`version/page/blocks[]/markdown`,内置 MinerU 标签映射(`equation_block→formula` 等)。
3. **MinerU 原生 content_list.json**(`--format content_list`):按 MinerU 原生结构输出数组,每项一条内容:

```json
[
  {"type": "text", "text": "正文…", "page_idx": 0},
  {"type": "equation", "text": "E=mc^2", "page_idx": 0},
  {"type": "table", "table": "<table>…</table>", "table_caption": ["表1"], "page_idx": 0},
  {"type": "image", "img_path": "images/xxx.jpg", "image_caption": [], "page_idx": 0}
]
```

按阅读顺序,公式 `type=equation` 且 `text` 为 LaTeX;表格 `type=table` 且 `table` 为 HTML。页码 `page_idx` 从 0 起。附带 `image_path`/`table_caption` 等兼容字段。

## 五、工程结构

```
suizhi-oar-ocr/
├── Cargo.toml              # 依赖 oar-ocr 0.11.2 (auto-download, simd)
├── CHANGELOG.md            # Keep a Changelog + SemVer,只写 [Unreleased]
├── README.md
├── docs/PLAN.md            # 本文件
└── src/
    ├── main.rs             # 入口
    ├── cli.rs              # clap 命令与参数
    ├── pipeline.rs         # OARStructureBuilder 双档位封装
    ├── input.rs            # 图片/PDF 逐页渲染(hayro,--pages/--dpi)
    ├── output.rs           // md / json / content_list 导出
    └── mineru.rs           // MinerU content_list.json 适配层
```

## 四、CLI 命令

```
oar-cli parse <INPUT>...        # 默认:版面 + 文字 + 公式 + 表格 → MinerU 风格
  --accurate                  # 精度档(Medium + plus-L),默认快速档(Small + PP-FormulaNet-S)
  --accurate                  # 精度档(medium + plus-L + SLANeXt),可选
  --format md|json|content_list|all
  --pages 1-3,5 --dpi 144      # PDF 页码与渲染分辨率
  -o DIR                       # 输出目录
  --device auto|cpu            # 预留加速开关
oar ocr <INPUTS>...             # 仅文字(Markdown/文本)
```

- 默认快速档:`pp-ocrv6_small` det/rec + `pp-doclayoutv4` + `pp-formulanet-s`(221 MB)。
- 精度档:`pp-ocrv6_medium` det/rec + `pp-doclayoutv4` + `pp-formulanet_plus-l`(699 MB)+ SLANeXt wired/wireless + rt-detr cell det。
- 版面统一用 `PP-DocLayoutV4`(130 MB,带 D²RO 阅读顺序)。
- 表格识别两档都启用(`pp-lcnet_x1_0_table_cls` + `slanet_plus` 或 `slanext_*`)。

## 五、输出格式

1. `--format md`:`StructureResult::to_markdown()`,公式内联 `$...$` / `$$...$$`,表格 HTML。
2. `--format json`:库统一 page schema(`version`/`page`/`blocks[]`/`markdown`)。
3. `--format content_list`:**MinerU 原生 content_list.json**,字段 `type`/`text`/`image_path`/`table`/`table_caption`/`page_idx`/`bbox` 等,按阅读顺序排列,供下游项目直接读取。

## 六、实施步骤

1. `PLAN.md` 落盘(本文件)。
2. 建 Cargo 项目:`oar-ocr = "0.11.2"`(features `auto-download,simd`)+ `clap` + `anyhow` + `serde_json` + `image` + `hayro`,`edition=2024`。
3. `pipeline.rs`:封装 `OARStructureBuilder`,按 fast/accurate 两档组装模型,默认 fast。
4. `input.rs`:图片直读 + PDF 逐页渲染(`hayro`,`--pages`/`--dpi`)。
5. `output.rs`:md / json / content_list 三种落盘,MinerU 适配层。
6. `main.rs` + `cli.rs`:clap 命令 `ocr` / `parse`,全局参数 `-o` / `--device` / `--pages` / `--dpi` / `--fast`。
7. `CHANGELOG.md`:基于 Keep a Changelog 1.1.0 + 语义化版本,本次开发全部记入 `[Unreleased]`,不新建版本小节、不填发布日期。
8. 编译 `cargo build --release`,用 `docs/test/4.4.1.png` 实测,核对 LaTeX 与 content_list 字段。

## 七、验收标准

- `cargo build --release` 通过。
- `oar-cli parse docs/test/4.4.1.png --format all -o out/` 产出 `.md` / `.json` / `content_list.json` 三份。
- 公式区域 LaTeX 非空、内容合理;表格输出 HTML;content_list.json 可被下游解析。
- CHANGELOG 每条一句话、同类合并、不写实现细节。
