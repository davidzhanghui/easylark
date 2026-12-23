<div align="center">
  <img src="docs/assets/app-icon.png" width="112" height="112" alt="轻雀 EasyLark 图标" />
  <h1>轻雀 · EasyLark</h1>
  <p><strong>轻盈书写，灵雀成篇 · Write light, let ideas take flight.</strong></p>

  <p>
    <a href="README.md">English</a> &nbsp;·&nbsp;
    <strong>简体中文</strong> &nbsp;·&nbsp;
    <a href="https://davidzhanghui.github.io/easylark/">交互落地页</a> &nbsp;·&nbsp;
    <a href="docs/FEATURES.md">完整功能清单</a>
  </p>

  <p>
    <a href="https://github.com/davidzhanghui/easylark/releases/latest"><img src="https://img.shields.io/github/v/release/davidzhanghui/easylark?label=release&color=22586A&style=flat-square" alt="Release" /></a>
    <a href="https://github.com/davidzhanghui/easylark/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/davidzhanghui/easylark/ci.yml?label=CI&style=flat-square" alt="CI" /></a>
    <img src="https://img.shields.io/badge/macOS-12%2B-0E2C37?style=flat-square&logo=apple" alt="macOS 12+" />
    <img src="https://img.shields.io/badge/Rust%20%2B%20GPUI-Metal%20%E7%9B%B4%E7%BB%98-3B6CF6?style=flat-square&logo=rust" alt="Rust + GPUI" />
    <img src="https://img.shields.io/badge/%E5%AD%98%E5%82%A8-%E7%BA%AF%E6%9C%AC%E5%9C%B0%20SQLite-2EA866?style=flat-square" alt="纯本地 SQLite" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-555555?style=flat-square" alt="MIT License" /></a>
  </p>
</div>

---

**轻雀（EasyLark）**（原名 *Stonebrook*）是一款纯本地的块级文档编辑器，使用 **Rust + [GPUI](https://github.com/zed-industries/zed)**（Zed 的 GPU UI 框架）编写，Metal 直接绘制。

交互与界面自成一体：块编辑、支持拼音的 `/` 斜杠菜单、浮动工具栏、网页粘贴即还原，外加**画板、手绘草图、电子表格、多维表格**四个全屏编辑器。

没有账号、没有云端，数据只在本机一个 SQLite 文件里（只有「网页卡片」和「检查更新」按需联网，可在设置中一键关闭）。

> **当前版本 2.8.5** · 仅支持 macOS 12+（依赖 AppKit、WKWebView、AVFoundation）。

<p align="center">
  <a href="docs/assets/easylark-promo.mp4"><img src="docs/assets/promo-poster.png" width="760" alt="轻雀 EasyLark 产品宣传片"></a><br>
  <a href="docs/assets/easylark-promo.mp4">▶ 观看 48 秒宣传片</a> · <sub>斜杠菜单 · 网页粘贴还原 · 图表与公式 · 画板与草图 · 电子表格 · 多维表格 · 百万字流畅 · 纯本地 SQLite</sub>
</p>

---

## 为什么做轻雀？

现代块级文档工具大多基于 Electron 或在线 Web，启动重、数据依赖云端。**轻雀 · EasyLark** 选择一条完全相反的路径：

- **Metal 原生极速**：以 Rust + GPUI 直接绘制界面，通过虚拟列表渲染 `Vec<Arc<Block>>`，内建百万字压测文档与帧耗时面板（`src/seed.rs`）。
- **四合一全屏编辑器**：在文档中双击嵌入块，即可切入全屏 **画板**（60 模板 / ~2.3 万素材）、**Excalidraw 兼容草图**、**IronCalc 电子表格**（497 个函数）与 **多维表格**（6 种视图、10 万行双向虚拟滚动）。
- **零绑定本地金库**：所有数据汇总至 `~/EasyLark/easylark.db`（WAL + FTS5 全文检索）与相对路径 `assets/`，整个文件夹复制即可备份迁移。

---

## 界面预览与交互体验

| 主界面与深浅色主题 | 网页粘贴与离线 Mermaid / KaTeX |
| :---: | :---: |
| ![深色主题](docs/screenshots/dark.webp) | ![图表与公式](docs/screenshots/diagram.webp) |
| **全屏画板（60 模板 · 2.3 万素材）** | **Excalidraw 兼容手绘草图** |
| ![画板架构图](docs/screenshots/board-arch.webp) | ![手绘草图](docs/screenshots/sketch.webp) |
| **IronCalc 电子表格（497 函数）** | **多维表格（6 种视图 · 10 万行压测）** |
| ![电子表格](docs/screenshots/sheet.webp) | ![多维表格](docs/screenshots/base-grid.webp) |

欢迎前往 **[交互落地页](https://davidzhanghui.github.io/easylark/)** 体验实时 `/` 斜杠菜单沙盒与完整图库。

---

## 能做什么

| 方向 | 内容 |
| --- | --- |
| **文档编辑** | 六级标题、多级列表与待办、引用、高亮块、代码块（21 种语言高亮）、表格、分栏、图片裁剪缩放；Markdown 快捷语法；评论；同步块；模板 |
| **粘贴与导出** | 从网页粘贴还原格式；复制同时写出 HTML + Markdown；导入 Markdown / 飞书 DocxXML，导出 Markdown / HTML / PDF |
| **图表与公式** | 自研 Mermaid 风格渲染器（流程、时序、类、状态、ER、甘特、饼图、思维导图、时间线）；KaTeX 块级与行内公式 |
| **画板** | 图形、连线、便签、分区、泳道、画笔、思维导图、约 2.3 万个素材、60 个模板；Mermaid / PlantUML 转可编辑图形 |
| **草图** | Excalidraw 兼容的手绘白板：箭头绑定、容器文字、框架；`.excalidraw` / Obsidian 文件与官网剪贴板双向互通 |
| **电子表格** | IronCalc 公式引擎（497 个函数）、条件格式与数据条、数据验证、下拉列表、筛选排序、冻结、多工作表、`.xlsx` / CSV |
| **多维表格** | 21 种字段、公式与关联引用；表格 / 看板 / 画册 / 甘特 / 日历 / 表单六种视图；行列双向虚拟滚动，附 10 万行压测 |
| **富内容与效率** | 网页卡片、视频、文件附件（代码 / PDF / Office / 音频 / 压缩包预览）、HTML 块、倒计时、按钮、时间轴；文档树与回收站、FTS5 全文搜索、命令面板（拼音）、大纲、演示模式、专注模式、写作热力图 |

---

## 系统架构

```mermaid
flowchart TB
    subgraph UI["界面线程 · GPUI + Metal"]
        WS["Workspace<br/>侧边栏 / 顶栏 / 大纲 / 命令面板"]
        ED["Editor<br/>list() 虚拟列表"]
        EMB["全屏编辑器<br/>画板 / 草图 / 电子表格 / 多维表格"]
    end
    subgraph Core["模型与注册表"]
        MODEL["DocContent<br/>Vec&lt;Arc&lt;Block&gt;&gt;"]
        OBJ["objects 注册表<br/>Embed{kind,id} → LRU 对象缓存"]
    end
    subgraph Render["本地渲染服务"]
        CANVAS["canvas<br/>场景图 / 手绘 / SVG·PNG"]
        DIAG["diagram<br/>Mermaid 解析 + Sugiyama 布局"]
        WEB["webview<br/>离屏 WKWebView：公式 / HTML / PDF"]
        IMG["图片 / 视频封面<br/>后台解码 + LRU"]
    end
    subgraph IO["存储与交换"]
        CONV["convert<br/>HTML ⇄ 块 ⇄ Markdown"]
        RD[("只读连接<br/>query_only")]
        WQ["后台单写线程<br/>有序队列 · 按 key 合并"]
        DB[("SQLite · WAL + FTS5<br/>~/EasyLark/easylark.db")]
    end
    WS --> ED --> MODEL
    WS --> EMB --> OBJ
    ED --> DIAG --> CANVAS
    ED --> WEB
    ED --> IMG
    CONV <--> MODEL
    MODEL -- "停手 0.6s" --> WQ
    OBJ -- "画板快照 / 表格停手 0.4s" --> WQ
    WQ --> DB
    RD --> DB
    WS --> RD
```

### 数据与可靠性设计

- **数据位置**：默认位于 `~/EasyLark/`（可用 `EASYLARK_DATA_DIR` 覆盖），包含 `easylark.db`、`assets/`（统一存 `stonebrook://asset/<文件名>` 相对路径）与 `recovery/`。
- **完整备份 / 恢复**：「文件 → 导出完整备份…」打包 `easylark.db` 快照 + `assets/` 为 zip；「从备份恢复…」校验暂存后重启生效，原数据保留在 `recovery/pre-restore-<时间>/`。
- **单写线程 + WAL 无阻塞**：所有写入进同一个后台写线程按提交顺序执行（文档与嵌入对象按 key 合并快照）；UI 使用 `query_only` 只读连接，读写互不阻塞，退出前等待写队列清空。
- **损坏保护与向前兼容**：JSON 或嵌入对象无法解码时先将原始字节备份到 `recovery/` 再拒绝覆盖；旧版遇到新块类型降级为占位并原样写回；升级前自动备份 `recovery/pre-migrate-v<N>-<时间>.db`。
- **WebView 隔离**：所有离屏与内嵌 WKWebView 均使用非持久化数据仓库（不留 Cookie / LocalStorage），外链交由系统浏览器打开，网页卡片抓取拒绝内网与回环地址。

---

## 仓库目录

```text
easylark/
├── .github/workflows/          # macOS CI（fmt/clippy/test/fuzz）与双架构 Release 打包
├── assets/                     # AppIcon.icns、logo.{svg,png}、i18n/en.tsv、iconlib、themes、katex
├── docs/
│   ├── index.html              # 双语交互落地页（GitHub Pages / Cloudflare / Vercel）
│   ├── FEATURES.md             # 完整功能清单
│   ├── VENDOR_PATCHES.md       # 本地魔改 GPUI 与 IronCalc 说明
│   ├── screenshots/            # 实机截图（.webp）
│   └── assets/                 # app-icon.{svg,png}、easylark-promo.mp4、promo-poster.png、covers/
├── scripts/
│   ├── build.sh                # 一键检查 → 编译 → 组装 dist/轻雀.app + DMG
│   └── check.sh                # 提交前与 CI 一致性门禁
├── src/
│   ├── main.rs                 # 启动、快捷键、菜单与退出前 flush_all
│   ├── store.rs                # SQLite WAL + FTS5、后台写线程与迁移
│   ├── model.rs                # 块与富文本模型、向前兼容序列化
│   ├── objects.rs / embed.rs   # 嵌入对象注册表、EmbedEditor 接口与 LRU 回收
│   ├── editor/                 # 文档核心编辑器（EditCore、DocSession、ops、nav、clip、input、render）
│   ├── workspace.rs / workspace/ # 主窗口、设置、拼音命令面板、演示模式、PDF 导出
│   ├── convert.rs              # HTML / Markdown / 飞书 DocxXML 导入导出
│   ├── canvas/ / diagram/      # 2D 场景图、共用几何与 Mermaid/PlantUML 分层布局
│   ├── board/ / sketch/        # 全屏画板与 Excalidraw 兼容草图编辑器
│   ├── sheet/ / base/          # IronCalc 电子表格与六视图多维表格
│   ├── updater.rs              # 应用内更新（SHA-256 与 Ed25519 验签）
│   └── autotest.rs             # 脚本驱动端到端测试（dev feature）
├── tests/                      # 块格式往返测试
└── vendor/                     # 本地补丁版 GPUI 0.2.2 与 IronCalc 0.9.1
```

---

## 快速开始

### 方式一：下载桌面安装包

前往 [GitHub Releases](https://github.com/davidzhanghui/easylark/releases) 下载对应芯片的安装包：

- Apple 芯片（M1–M4）：`EasyLark-<版本>-arm64.dmg`
- Intel 芯片（`x86_64`）：`EasyLark-<版本>-x86_64.dmg`

打开 DMG 将 **`轻雀.app`** 拖入「应用程序」。本地自建包使用 `ShuLan App Signing` 或 ad-hoc 签名，首次打开如遇提示请在「系统设置 → 隐私与安全性」中放行。

### 方式二：从源码编译

环境要求：**macOS 12+**、**Rust 1.85+**（`rustup update`）、**Xcode 命令行工具**（`xcode-select --install`）。无需单独安装 Metal 工具链（已开启 GPUI `runtime_shaders`）。

```bash
git clone https://github.com/davidzhanghui/easylark.git
cd easylark

# 直接运行（含开发调试功能）
cargo run --release

# 完整校验并打包生成 dist/轻雀.app 与 dist/轻雀-<版本>.dmg
scripts/build.sh

# 跳过检查快速打包并启动（已运行的轻雀会先退出）
scripts/build.sh --fast --run
```

`scripts/build.sh` 参数：`--fast`（跳过 fmt / clippy / 单测）、`--dev`（保留脚本测试与压测菜单）、`--no-dmg`（仅打包 `.app`）、`--run`（打包后自动启动）。

---

## 测试与质量保障

```bash
scripts/check.sh                    # fmt --check + clippy (-D warnings) + cargo test
cargo test                          # 单元测试与块格式往返校验
STONEBROOK_FUZZ_SEEDS=2000 STONEBROOK_FUZZ_STEPS=300 cargo test --release random_edits
```

端到端脚本测试通过 `STONEBROOK_SCRIPT=脚本文件` 注入真实按键、输入法与剪贴板事件（见 `src/autotest.rs`）。

---

## 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 新建文档 / 子文档 | `⌘N` / `⇧⌘N` |
| 快速打开（全文搜索） / 命令面板 / 设置 | `⌘P` / `⇧⌘P` / `⌘,` |
| 文档内查找 | `⌘F`（`⌘G` / `⇧⌘G` 下一个 / 上一个） |
| 粗体 / 斜体 / 下划线 / 删除线 / 行内代码 / 链接 | `⌘B` / `⌘I` / `⌘U` / `⇧⌘X` / `⌘E` / `⌘K` |
| 正文 / 一至四级标题 | `⌥⌘0` / `⌥⌘1`~`⌥⌘4` |
| 有序 / 无序 / 待办 / 引用 / 代码块 | `⇧⌘7` / `⇧⌘8` / `⇧⌘9` / `⇧⌘.` / `⌥⌘C` |
| 勾选待办 / 复制块 / 移动块 | `⌘↵` / `⌘D` / `⌃⌘↑` `⌃⌘↓` |
| 侧边栏 / 大纲 / 专注 / 深浅色 / 性能面板 | `⌘\` / `⇧⌘O` / `⇧⌘F` / `⇧⌘D` / `⌥⌘P` |
| 演示模式 | `F5` |

更多画板与表格快捷键请查阅 [docs/FEATURES.md](docs/FEATURES.md#15-快捷键速查)。

---

## 已知限制

- 仅支持 macOS；设计上为纯本地工具，不提供云同步与多人在线协作。
- 短于 3 个字的搜索会跳过 FTS5 trigram 索引，文档极多时检索会略慢。
- 真实鼠标拖拽手感、系统文件对话框、视频播放与部分输入法边界表现需在真机下结合使用。

---

## 「轻系列」家族产品 · [Easy Series](https://easy-series.zkf15138.workers.dev/)

| 产品 | 中文名 | 定位 | 仓库地址 |
| --- | --- | --- | --- |
| **EasyLib** | 轻阅 | 零第三方 Swift 依赖的 iOS/iPadOS 电子书阅读、RSS/AIHOT 与 AI 伴读工作台 | [davidzhanghui/easylib](https://github.com/davidzhanghui/easylib) |
| **EasyBook** | 轻书 | 42 本经典、777 篇问题导向深度拆书静态文库 | [davidzhanghui/easybook](https://github.com/davidzhanghui/easybook) |
| **EasyGame** | 轻游 | 零依赖纯前端 31 款经典小游戏合集（Web & Tauri v2 桌面端） | [davidzhanghui/easygame](https://github.com/davidzhanghui/easygame) |
| **EasyMail** | 轻邮 | 本地优先的多账号 macOS 邮件客户端与归档工具 | [davidzhanghui/easymail](https://github.com/davidzhanghui/easymail) |
| **EasyBar** | 轻吧 | macOS 划词工具条与十二合一桌面工作台（Pure Swift） | [davidzhanghui/easybar](https://github.com/davidzhanghui/easybar) |
| **EasyLark** | **轻雀** | **纯本地块级文档编辑器，内置画板 / 草图 / 电子表格 / 多维表格（Rust + GPUI）** | [davidzhanghui/easylark](https://github.com/davidzhanghui/easylark) |

---

## License

[MIT](LICENSE)
