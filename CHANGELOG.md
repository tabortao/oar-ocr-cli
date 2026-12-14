# Changelog

所有值得注意的变更都会记录在本文件中。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/),版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。

## [Unreleased]

## [0.2.1] - 2026-12-14

### Added

- 新增 `--text-model` / `--table-model` / `--table-mode` / `--formula-model` 参数,可分别覆盖档位默认模型并自动补齐。

### Changed

- 表格识别默认改用 SLANeXt 并默认端到端(e2e)模式,提升规整表格还原完整度。

## [0.2.0] - 2026-12-14

### Added

- 新增 GitHub Actions 工作流,推送或打 tag 时自动跑格式/静态检查,并构建 Windows 与 Linux 产物。

### Changed

- 将程序与仓库更名为 suizhi-oar-ocr,可执行文件同步改为 suizhi-oar-ocr.exe。

## [0.1.1] - 2026-12-13

### Added

- 新增 `download` 子命令,支持断点续传、进度显示、失败重试与 SHA-256 校验,内置含 PP-DocLayoutV4 的完整模型清单。
- 新增 `docs/MODELS.md`,记录全部模型的大小、用途与 ModelScope 下载地址及下载机制。

### Changed

- `parse` 与 `ocr` 启动前自动补齐缺失模型,可用 `OAR_NO_AUTO_DOWNLOAD=1` 跳过联网。
- `识别.bat` 改为先下载模型再识别,下载中断可原样重跑续传。

### Fixed

- 修复精度档模型下载中断后需从头重下的问题,临时文件保留并续传。
- 修复 PP-DocLayoutV4 不在库注册表内导致无法自动获取的问题,改为从 ModelScope 直接下载。

## [0.1.0] - 2026-12-13

### Added

- 新增 oar-ocr-cli 命令行工具,基于 oar-ocr 传统 ONNX 路线识别图片与 PDF 的文字、公式和表格。
- 新增快速档与精度档双模型配置,默认快速档,可用 `--accurate` 切换。
- 新增 MinerU 风格输出:MinerU 原生 content_list.json、内联 LaTeX 的 Markdown 和统一 page JSON。
- 新增版面分析(PP-DocLayoutV4)与阅读顺序、公式转 LaTeX(PP-FormulaNet)、表格转 HTML。
- 新增 PDF 逐页渲染与页码、DPI 选择,预留 `--device` 加速开关。
- 新增 `.gitignore`,忽略构建产物、模型文件与测试输出。
- 新增模型本地化:自动下载与 V4 版面模型统一放在 exe 同级 `model/` 目录,可随程序整体拷贝。
- 新增图像区域保留:按版面 bbox 裁剪原图存到 `imgs/`,Markdown 可直接预览、content_list 的 img_path 指向真实文件。
- 新增填空横线识别:检测被 OCR 过滤的填空线,在 Markdown、JSON 和 content_list 中补回下划线。
- 新增一键识别脚本 `识别.bat`,替换文件路径即可运行。

### Changed

- 将可执行文件由 `oar-cli.exe` 更名为 `oar-ocr-cli.exe`。
- 快速档 OCR 模型由 Tiny 改为 Small 并使用全字库字典,提升公式与符号识别准确率。

### Fixed

- 修复 PP-DocLayoutV4 未纳入 crate 自动下载表导致加载失败的问题,改为按绝对路径读取。
- 修复 content_list.json 中同一公式区域重复输出的问题。
