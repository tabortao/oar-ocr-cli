# suizhi-oar-ocr

[![Build](https://github.com/tabortao/suizhi-oar-ocr/actions/workflows/build.yml/badge.svg)](https://github.com/tabortao/suizhi-oar-ocr/actions/workflows/build.yml)
[![最新版本](https://img.shields.io/github/v/release/tabortao/suizhi-oar-ocr?label=release)](https://github.com/tabortao/suizhi-oar-ocr/releases)

基于 [oar-ocr](https://github.com/GreatV/oar-ocr) 传统 ONNX 路线的命令行 OCR 工具。把图片/PDF 转成 **MinerU 风格输出**:内联 LaTeX 的 Markdown、统一 page JSON,以及供下游项目直接消费的 MinerU 原生 `content_list.json`。

专攻数学、物理公式场景:版面检测(PP-DocLayoutV4)定位公式/表格区域 → PP-FormulaNet 把公式转成 LaTeX → 汇总成 Markdown 与 JSON。

## 为什么不用视觉大模型(VL)

本机 GTX 1650 SUPER 为 Turing 架构(算力 7.5、4GB),而 oar-ocr-vl 的 CUDA kernel 要求算力 ≥8.0 且依赖 BF16/大显存,无法运行。传统 ONNX 路线基于 ONNX Runtime,CPU 即可跑,公式识别由独立的 PP-FormulaNet 完成,精度足够。详见 [docs/PLAN.md](docs/PLAN.md)。

## 构建

```bash
cargo build --release
```

产物:`target/release/suizhi-oar-ocr.exe`。

模型统一放在 **exe 同级的 `model/` 目录**,整个 `suizhi-oar-ocr.exe` + `model/` 可一起拷贝到其他机器离线使用,无需改配置。

### 下载模型(支持断点续传)

推荐用内置的 `download` 子命令预下载,而不是等首次识别时静默自动下:

```bash
suizhi-oar-ocr download --profile accurate   # 精度档,约 1.75 GB
suizhi-oar-ocr download --profile fast       # 快速档,约 1.19 GB(表格默认 SLANeXt)
suizhi-oar-ocr download --profile all        # 全部含可选,约 3.6 GB
suizhi-oar-ocr download --list               # 打印模型清单与下载地址
suizhi-oar-ocr download --check --profile accurate   # 只校验,不联网
```

特性:先写 `.part` 临时文件并用 HTTP `Range` **断点续传**,失败自动重试(退避 1/2/4s),下完校验**字节数 + SHA-256** 才替换正式文件,并写 `.sha256` sidecar 供下次快速跳过。进度、速度、剩余时间打到 stderr。

`parse` / `ocr` 运行前也会自动补齐缺失模型(可设 `OAR_NO_AUTO_DOWNLOAD=1` 完全跳过联网)。

全部模型的下载地址、大小与校验值见 **[docs/MODELS.md](docs/MODELS.md)**。要点:ModelScope 的 CDN 直链带**时效签名会过期**,每次都要从 `https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=<文件名>` 重新解析,不能保存复用。

> PP-DocLayoutV4 不在 oar-ocr 0.11.2 的自动下载注册表里(只到 V3),本 CLI 已把它纳入自己的模型清单,由 `download` 负责落地,不再需要手工放到目录。

## 用法

```bash
# 主命令:版面 + 文字 + 公式 + 表格,输出三份文件(默认快速档)
suizhi-oar-ocr parse page.png -o out/
suizhi-oar-ocr parse report.pdf --pages 1-3,5 --dpi 200 -o out/

# 精度优先档(PP-OCRv6 Medium + PP-FormulaNet_plus-L + SLANeXt 表格)
suizhi-oar-ocr parse page.png --accurate -o out/

# 指定输出格式:md / json / content_list / all(默认 all)
suizhi-oar-ocr parse page.png --format content_list -o out/

# 单独替换某一类模型(档位只给默认值,显式参数优先)
suizhi-oar-ocr parse page.png --table-model slanext -o out/       # 表格换更准的 SLANeXt
suizhi-oar-ocr parse page.png --formula-model plus-m -o out/      # 公式换 plus-M
suizhi-oar-ocr parse page.png --text-model tiny -o out/           # 文字换 tiny(最快)

# 关闭表格/公式识别,省一次模型加载
suizhi-oar-ocr parse page.png --table-model none --formula-model none -o out/

# 仅文字识别(不加载版面/公式/表格模型,更快,可用 --text-model 覆盖)
suizhi-oar-ocr ocr page.png -o out/
```

### 参数

| 参数 | 说明 |
| --- | --- |
| `-o, --output DIR` | 输出目录;每个输入生成同名 `.md` / `.json` / `.content_list.json` |
| `--format` | `md` / `json` / `content_list` / `all`(默认 `all`) |
| `--accurate` | 精度优先档;默认快速档(档位只提供三类模型的默认值) |
| `--text-model ID` | 文字模型:`tiny` / `small` / `medium`(默认随档位,`ocr` 命令也支持) |
| `--table-model ID` | 表格模型:`none` / `slanet` / `slanet_plus` / `slanet_plus_v2` / `slanext`(默认 `slanext`) |
| `--formula-model ID` | 公式模型:`none` / `s` / `l` / `plus-s` / `plus-m` / `plus-l`(默认随档位) |
| `--pages` | PDF 页码范围,如 `1-3,5`(1-based,默认全部) |
| `--dpi` | PDF 渲染分辨率,默认 144 |
| `--device` | `cpu` / `auto`,默认 `cpu`;GPU 加速需自行用 `--features directml` 编译 |
| `-v, --verbose` | 显示模型加载与推理进度 |

## 输出格式

- `*.md`:内联 LaTeX(`$...$` / `$$...$$`)+ HTML 表格。检测到图像/图表区域时会按 bbox 裁剪原图,保存到 `imgs/` 并以 `<img src="imgs/...">` 引用,可直接预览。
- `imgs/`:从原图裁剪出的图像区域(JPEG),文件名与 Markdown 引用一一对应。仅在使用 `-o` 输出目录时生成。
- `*.json`:库统一 page schema(`version` / `page` / `blocks[]` / `markdown`)。
- `*.content_list.json`:MinerU 原生 content_list 数组,按阅读顺序,类型包括 `text` / `interline_equation` / `table` / `image`,字段含 `page_idx` / `text` / `table_body` / `img_path` 等。

公式区域在 content_list 中以 `interline_equation` 出现,`text` 为带 `$$` 包裹的 LaTeX。

试卷中的填空横线会被 OCR 当作噪声过滤;程序从原图按文本块检测这些浅灰细线,在 Markdown、JSON 与 content_list 的对应行末尾补回 `______`,含填空线的行都会保留一个占位符。

## 模型档位

| 档位 | OCR | 版面 | 公式 | 表格 |
| --- | --- | --- | --- | --- |
| 快速(默认) | PP-OCRv6 **Small** | PP-DocLayoutV4 | PP-FormulaNet-S | SLANeXt wired+wireless(端到端) |
| 精度(`--accurate`) | PP-OCRv6 Medium | PP-DocLayoutV4 | PP-FormulaNet_plus-L | SLANeXt wired+wireless(端到端) |

快速档默认用 small(而非 tiny):模型仅约 30 MB,字形识别明显更准,tiny 精简字典易把 `−`/`+` 识成汉字的问题基本消除。

两档的**表格默认均为 SLANeXt + 端到端(`--table-mode e2e`)** 模式:规整表格的还原完整度比旧默认(SLANet+ 单元格检测模式)更好。代价是首次需要下载 SLANeXt(约 350 MB)。

### 单独选模型

档位只是给三类模型各一个默认值,可用参数分别覆盖,**覆盖后所需模型会自动下载**:

| 类别 | 可选 ID | 说明 |
| --- | --- | --- |
| 文字 `--text-model` | `tiny` / `small` / `medium` | det+rec+字典三件套一起切 |
| 表格 `--table-model` | `none` / `slanet` / `slanet_plus` / `slanet_plus_v2` / `slanext` | 默认 `slanext`;要更快可换 `slanet_plus`,`none` 关闭 |
| 表格模式 `--table-mode` | `auto` / `e2e` | 默认 `e2e`(有线表也走端到端);`auto` 用单元格检测拼装 |
| 公式 `--formula-model` | `none` / `s` / `l` / `plus-s` / `plus-m` / `plus-l` | 越大越准也越慢,`none` 关闭 |

> **表格识别说明**:本工具基于 oar-ocr,后处理只支持 SLANet 系列(SLANet / SLANet+ / SLANeXt),
> RapidDoc 的 LynxTSR / UNet 属于另一套引擎,内核无法接入。本内核里最强的一档是 SLANeXt,
> 已设为默认。若仍不满足(如需还原合并单元格),请改用 `suizhi-rapiddoc-ocr`。

## 一键识别脚本(推荐)

项目根目录的 `识别.bat`:双击即可运行,**只需修改脚本顶部的 `INPUT` 一行**为你自己的文件路径(可含空格,保留双引号)。档位 `PROFILE=fast`(默认)/`accurate`。

脚本分两步:先 `download` 确保模型齐备(失败可原样重跑续传),再执行识别;结果输出到输入文件同目录的 `output/` 文件夹,含 Markdown、JSON、content_list 与裁剪图片。

```bat
set "INPUT=D:\你的目录\图片.png"   &rem ← 改这里（路径可含空格,保留双引号）
```

## 测试

```bash
cargo test
cargo run --release -- parse docs/test/4.4.1.png --format all -o docs/test/out/
```

## 持续集成

`.github/workflows/build.yml` 会在 GitHub 上自动构建:

| 触发 | 行为 |
| --- | --- |
| push 到 `main` / PR | 先跑 `cargo fmt --check` 与 `cargo clippy -D warnings`,再在 Windows 与 Linux 上 `cargo build/test --release --locked`,产物上传为 artifact(压缩包) |
| push tag `v*` | 额外把两个平台的 zip 挂到 GitHub Release,自动生成 Release Notes |
| 手动 `workflow_dispatch` | 同上,只构建不发版 |

打包内容是 `suizhi-oar-ocr` 可执行文件 + `README.md` / `CHANGELOG.md` / `docs/MODELS.md`(+ Windows 附带 `识别.bat`),解压即可用,模型首次运行自动下载。

发版流程:改版本号 → 提交 → `git tag v0.1.2 && git push --tags`。

## Changelog

见 [CHANGELOG.md](CHANGELOG.md),采用 Keep a Changelog 格式与语义化版本。
