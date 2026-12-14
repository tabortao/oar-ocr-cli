# 模型下载说明

suizhi-oar-ocr 的全部模型都来自 **ModelScope 仓库 [`greatv/oar-ocr`](https://www.modelscope.cn/models/greatv/oar-ocr)**。
本文记录每个模型的下载地址、大小、校验值与下载机制，供离线部署、内网镜像或手工补文件时参考。

> 结论先说：**不要再依赖库自带的自动下载**。用 `suizhi-oar-ocr download --profile accurate` 预下载，
> 它支持断点续传、进度显示、失败重试和 SHA-256 校验；`parse` 也会在启动前自动补齐缺失文件。

---

## 一、下载地址的两种形式

ModelScope 的**稳定入口**是下面两个地址，它们都会返回 `302` 跳转：

| 形式 | 地址模板 | 说明 |
| --- | --- | --- |
| API 端点（推荐） | `https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=<文件名>` | 库内部用的就是这种 |
| resolve 直链 | `https://modelscope.cn/models/greatv/oar-ocr/resolve/master/<文件名>` | 备用入口，同样 302 |

两者都会 302 到 CDN：

```
https://cdn-lfs-cn-1.modelscope.cn/prod/lfs-objects/<hash 前缀>?filename=<文件名>
    &namespace=greatv&repository=oar-ocr&revision=master&tag=model
    &auth_key=<过期时间戳>-<随机串>-0-<签名>
```

⚠️ **关键坑**：`auth_key` 是**按次签发、会过期**的签名，所以
**CDN 直链不能保存、不能写死在脚本或配置里**。每次下载都必须先请求上面两个入口之一，重新解析 `Location`。
本 CLI 已按此实现，因此你看到日志里每次的 CDN 地址都不一样，这是正常的。

CDN 响应头带 `Accept-Ranges: bytes`，这是断点续传能工作的前提。

---

## 二、模型清单与下载地址

### 2.1 两档共用

| 文件 | 大小 | 用途 | 下载地址 |
| --- | --- | --- | --- |
| `pp-doclayoutv4.onnx` | 130.5 MB | 版面检测 + 阅读顺序（D²RO） | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-doclayoutv4.onnx) |
| `pp-lcnet_x1_0_table_cls.onnx` | 6.5 MB | 表格/非表格分类 | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-lcnet_x1_0_table_cls.onnx) |
| `slanext_wired.onnx` | 350.7 MB | 有线表格结构 | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=slanext_wired.onnx) |
| `rt-detr-l_wired_table_cell_det.onnx` | 123.3 MB | 有线表格单元格检测 | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=rt-detr-l_wired_table_cell_det.onnx) |
| `table_structure_dict_ch.txt` | 578 B | 表格结构字典 | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=table_structure_dict_ch.txt) |
| `ppocrv6_dict.txt` | 73.2 KB | PP-OCRv6 全字库字典 | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=ppocrv6_dict.txt) |
| `pp-formulanet-tokenizer.json` | 2.0 MB | 公式识别 tokenizer | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-formulanet-tokenizer.json) |

### 2.2 仅快速档（默认）

| 文件 | 大小 | 用途 | 下载地址 |
| --- | --- | --- | --- |
| `pp-ocrv6_small_det.onnx` | 9.4 MB | 文字检测 small | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-ocrv6_small_det.onnx) |
| `pp-ocrv6_small_rec.onnx` | 20.2 MB | 文字识别 small | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-ocrv6_small_rec.onnx) |
| `slanet_plus.onnx` | 7.4 MB | 无线表格结构（轻量） | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=slanet_plus.onnx) |
| `pp-formulanet-s.onnx` | 221.1 MB | 公式识别 S | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-formulanet-s.onnx) |

### 2.3 仅精度档（`--accurate`）

| 文件 | 大小 | 用途 | 下载地址 |
| --- | --- | --- | --- |
| `pp-ocrv6_medium_det.onnx` | 59.2 MB | 文字检测 medium | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-ocrv6_medium_det.onnx) |
| `pp-ocrv6_medium_rec.onnx` | 73.0 MB | 文字识别 medium | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-ocrv6_medium_rec.onnx) |
| `slanext_wireless.onnx` | 350.7 MB | 无线表格结构 SLANeXt | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=slanext_wireless.onnx) |
| `pp-formulanet_plus-l.onnx` | 699.5 MB | 公式识别 plus-L | [下载](https://www.modelscope.cn/api/v1/models/greatv/oar-ocr/repo?Revision=master&FilePath=pp-formulanet_plus-l.onnx) |

### 2.4 体积合计

| 组合 | 文件数 | 体积 |
| --- | --- | --- |
| 快速档（`fast`） | 11 | 约 871 MB |
| 精度档（`accurate`，含共用） | 11 | 约 1.75 GB |
| 两档并集（`all`） | 15 | 约 2.0 GB |

如果已经下过快速档再切精度档,**增量约 1.15 GB**(仅 medium det/rec、slanext_wireless、formulanet_plus-l 四个文件)。

`download --list` 可直接打印带完整地址的清单，避免手抄出错。

---

## 三、为什么"下载有误"，以及本 CLI 怎么修

### 3.1 库自带下载的三个缺陷

`oar-ocr` 0.11.2 的 `auto-download`（`oar-ocr-core/src/core/download`）：

1. **单流写入、无断点续传**：一次 `GET` 直接写目标文件，网络抖一下就从头开始；
   精度档要下 `pp-formulanet_plus-l.onnx`（699.5 MB）和两个 SLANeXt（各 350 MB），
   中途失败就等于整段重来。
2. **无进度**：全程静默，卡住还是在下完全看不出来。
3. **V4 版面模型不在注册表**：它的 `REGISTRY` 只登记到 `pp-doclayoutv3.onnx`，
   所以裸文件名 `pp-doclayoutv4.onnx` 会被直接放行（当作"未注册"），最后报模型找不到。

### 3.2 本 CLI 的做法

| 能力 | 实现 |
| --- | --- |
| 断点续传 | 先写 `.{文件名}.part`，重试时带 `Range: bytes=<已有>-`，服务端返回 `206` 就接着写 |
| 失败重试 | 单个文件最多 4 次，退避 1s / 2s / 4s；每次失败保留断点 |
| 进度可见 | 百分比 + 已下载 + 速度 + 剩余秒数，打到 stderr（不污染 stdout 的 Markdown） |
| 完整性校验 | 下完先核对**字节数**，再算 **SHA-256**，两者都过才用 `rename` 原子替换正式文件 |
| 快速跳过 | 校验成功后写 `.{文件名}.sha256` sidecar，下次只比对大小+sidecar，不再重算 700 MB |
| 启动前补齐 | `parse` / `ocr` 运行前自动确保模型齐备，缺失才联网 |
| 双入口回退 | API 端点失败自动换 resolve 入口 |
| 离线友好 | `OAR_NO_AUTO_DOWNLOAD=1` 可完全跳过联网，全用本地文件 |

### 3.3 目录约定

模型统一放在**可执行文件同级的 `model/`**（`OAR_HOME` 在启动时指向它），随程序整体拷贝即可离线使用：

```
suizhi-oar-ocr.exe
model/
  pp-doclayoutv4.onnx
  pp-ocrv6_medium_rec.onnx
  .pp-ocrv6_medium_rec.onnx.sha256   <- 校验 sidecar，可安全删除（会重算）
  .pp-formulanet_plus-l.onnx.part    <- 下载中的临时文件，可安全删除（会重下）
```

---

## 四、用法

```bash
# 预下载精度档全部模型（推荐，带进度与续传）
suizhi-oar-ocr download --profile accurate

# 只下快速档
suizhi-oar-ocr download --profile fast

# 看清单和下载地址
suizhi-oar-ocr download --list

# 只检查本地是否齐全（不联网，CI / 交付前用）
suizhi-oar-ocr download --check --profile accurate

# 强制重下（怀疑文件损坏时）
suizhi-oar-ocr download --profile accurate --force

# 指定模型目录（例如拷到 U 盘上的离线包）
suizhi-oar-ocr download --profile all --dir D:\offline\model
```

### 可选模型（由 CLI 参数显式选择）

档位默认值之外,下列模型已纳入清单,`parse --text-model/--table-model/--formula-model` 选中时会自动补齐;
也可 `download --profile all` 一次性全部预下载:

| 类别 | ID | 文件 | 大小 |
| --- | --- | --- | --- |
| 文字 | `tiny` | `pp-ocrv6_tiny_det/rec.onnx` + `ppocrv6_tiny_dict.txt` | 约 6 MB |
| 表格 | `slanet` | `slanet.onnx` | 7.4 MB |
| 表格 | `slanet_plus_v2` | `slanet_plus_v2.onnx` | 7.4 MB |
| 公式 | `l` | `pp-formulanet-l.onnx` | 696 MB |
| 公式 | `plus-s` | `pp-formulanet_plus-s.onnx` | 221 MB |
| 公式 | `plus-m` | `pp-formulanet_plus-m.onnx` | 565 MB |

> **为何没有 LynxTSR / UNet**:那是 RapidDoc 引擎的模型。oar-ocr 的表格后处理固定走
> SLANet 系列(用 `table_structure_dict_ch.txt` 把 token 映射成 HTML),无法解析其他引擎的输出。
> 本内核里表格能力最强的是 `--table-model slanext`(SLANeXt wired + wireless + rt-detr cell det)。
> 需要合并单元格等更强结构时请改用 `suizhi-rapiddoc-ocr`。

`识别.bat` 已改为**先下载再识别**，下载失败会单独报错停下，不会等到解析阶段才报"模型找不到"。

### 手工下载（完全离线场景）

1. 浏览器打开上表的下载链接，或直接按 `<文件名>` 拼 API 地址；
2. 把文件放进 `model/` 目录，**文件名必须一字不差**；
3. 跑 `suizhi-oar-ocr download --check --profile accurate` 确认齐全；
4. 若校验报 SHA-256 不符，说明文件下坏了（浏览器中断续传的常见结果），重下即可。

---

## 五、故障排查

| 现象 | 原因 | 处理 |
| --- | --- | --- |
| `HTTP 403` / 跳转后被拒 | 用了过期或转存的 CDN 直链 | 改用 `api/v1/...` 入口，让服务端重新签 |
| 下载到 99% 失败 | 单流超时或连接被断 | 本 CLI 会保留 `.part` 并续传；重跑同命令即可 |
| `SHA-256 不符` | 文件损坏或来源不对 | 自动删掉临时文件并重试；连续失败就手工重下 |
| `pp-doclayoutv4.onnx` 找不到 | 库注册表不含 V4 | 用本 CLI 的 `download`（已内置 V4） |
| `HTTP 416` | 临时文件比目标还大 | 自动删除重置，无需干预 |
| 内网无法访问 modelscope.cn | 出口被封 | 在可联网机器 `download` 后，把整个 `model/` 拷过去 |
| 磁盘空间不足 | 精度档约 2.0 GB，另加 `.part` 峰值 | 预留 ≥2.5 GB |

> 备用来源：V4 也可从 GitHub Release 取
> `https://github.com/GreatV/oar-ocr/releases/download/v0.11.2/pp-doclayoutv4.onnx`
> （国内网络常不可达，仅在 ModelScope 异常时考虑）。HuggingFace 镜像**没有**该仓库，不要试。