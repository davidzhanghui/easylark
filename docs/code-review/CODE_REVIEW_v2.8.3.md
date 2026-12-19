# 轻雀 EasyLark v2.8.3 项目评审复核与深度分析报告

> **基准提交**：`44df4a2`（`tag: v2.8.3`）  
> **复核日期**：2026-12-19  
> **代码规模**：`src/` 目录共 `112,231` 行 Rust 源码  
> **对照对象**：外部 Agent 评审报告（2026.12.18，15 项）；仓库历史评审 [`docs/code-review/CODE_REVIEW.md`](./CODE_REVIEW.md)（v2.2.0）

---

## 1. 执行摘要与总体评价

### 1.1 对外部评审报告的总体结论

对照 `44df4a2`（v2.8.3）全仓源码逐项核验后，外部 Agent 提交的 15 项评审**核心方向全部成立**（**准确 11 项、被低估 3 项、基本准确但有偏差 1 项、被高估或有误 0 项**）。该报告对启动恢复、异步写入队列、防抖搜索阻塞及 GPUI 布局溢出的问题定位精准，且附带了临时目录复现与界面截图等有效实测证据。

### 1.2 外部报告的 3 个主要局限

1. **安全维度与版本迁移兼容性完全空白**：未审阅自动更新器（`src/updater.rs`）、网页卡片与离屏 WebView（`src/linkcard.rs`、`src/webview.rs`）、本地 HTML 沙箱、外部导入（Excalidraw/HTML/zip/drawio）、全应用 `cx.open_url`、多维表格公式引擎（`src/base/formula.rs`）以及 `v2.8.2` 数据目录与备份文件名切换导致的兼容断裂。
2. **部分高危项（01、02、07）的实际影响被低估**：例如 01 中损坏文档提示页本身也未设只读且备份失败路径甚至没有 `report_error`；02 中 `stage_restore` 直接解压进 `restore-pending/` 且先写 `manifest.json`，崩溃后启动会换入半成品；07 除了内存峰值外，还存在无事务快照、只读文件及 `Base` 修改绕过 7 天宽限期而**误删活跃资源**的风险。
3. **少数基准口径与代码细节需校准**：
   - **05（中文搜索）**：仅在系统 `sqlite3` CLI 测 `instr(lower(...))` 耗时，遗漏了 Rust 侧持锁期间对最多 30 条命中结果执行 `snippet()` 双 `Vec<char>` 分配与扫描（3 字以上 FTS5 路径同样受影响）。
   - **08（画板与草图撤销栈）**：略微高估了图片内嵌造成的内存膨胀——草图导入/操作时已将 `data_url` 落盘清空，画板图片也仅存路径字符串，常规场景不会在内存存 200 份 Base64 图片；但同时漏掉了 `src/board/ops.rs:252` 结束文本编辑时**完全缺少 `> 200` 上限检查**的真实内存泄漏点。
   - **15（十万行多维表格）**：原报告运行 `cargo test --locked base::tests::perf_` 属于 debug 构建压测，绝对耗时被放大，不能作为线上性能基线；且 `perf_incremental` 绕过了 `BaseEditor::rows()`，未计入每帧 JSON 序列化缓存键与先克隆 10 万行 `Vec<String>` 的开销。

### 1.3 核心风险汇总表

| 严重度 | 原报告统计 | 复核调整与深挖补充 | 涉及条目 |
|---|---|---|---|
| **P0（数据丢失 / 阻断级安全）** | 2 项 | 原 2 项均确认（且被低估），另新增高危数据/安全阻断链 3 项（03 退出静默丢数路径接近 P0/P1 边界） | 01, 02, N1, N2, N3 |
| **P1（高危安全 / 崩溃 / 高频卡顿）** | 8 项 | 原 8 项均确认，另新增更新器降级、SSRF、CSP 绕过、本地文件读取、URL scheme 缺失等 5 项 | 03–07, 10, 11, 15, N4–N8 |
| **P2（中危稳定 / 性能 / 交互体验）** | 5 项 | 原 5 项均确认（08 有细微纠偏），另新增解压炸弹、公式 DoS、单实例锁、`sheet_list()` N+1 等 9 项 | 08, 09, 12–14, N9–N17 |
| **Low / Info（工程化与治理）** | 0 项 | 新增 `dev` feature 默认开启、环境变量泄漏、上帝对象、CI/发版/签名硬化缺口等 5 项 | N18–N22 |

> **一句话行动建议**：发布前先阻断数据覆盖与崩溃风险（01、02、03 的退出链路、`N1` 更新恢复链路、`N2` 中文公式切片 Panic、`N3` 旧数据/备份兼容）；随后集中修复 `N4–N8` 高危安全边界与 11（含 `move_picker`）；下一轮按顺序清理 05、06、07、10、15 与 `N9–N13` 性能/体验瓶颈。

---

## 2. 已确认做得好的地方（正资产与安全基线）

为避免评审失衡，以下良好工程实践已通过源码核验确认成立：

- **无 SQL 注入风险**：[`src/store.rs`](../../src/store.rs)、[`src/backup.rs`](../../src/backup.rs)、[`src/base/db.rs`](../../src/base/db.rs)、[`src/sheet/data.rs`](../../src/sheet/data.rs) 与 [`src/objects.rs`](../../src/objects.rs) 全部采用参数化绑定（`?1`、`?2`）或硬编码静态常量 SQL，未见动态 `format!` 拼接用户输入。
- **脚本驱动与自动化隔离良好**：[`src/base/script.rs`](../../src/base/script.rs) 与 [`src/sheet/script.rs`](../../src/sheet/script.rs) 并非用户脚本引擎，而是 `#[cfg(feature = "dev")]` 隔离的端到端测试驱动；自动化执行引擎（[`src/base/model.rs:1683-1837`](../../src/base/model.rs#L1683-L1837)）受 `AUTO_DEPTH = 3` 限制且动作仅限 `update`/`create`/`notify`，无 Shell、HTTP 或文件读写能力。
- **经典解析类漏洞防御到位**：[`src/backup.rs:122`](../../src/backup.rs#L122) 使用 `enclosed_name()` 拒绝 `..` 与绝对路径以拦截经典 Zip Slip；`roxmltree` `0.21` 默认拒绝 DTD（无 XXE / Billion Laughs 风险）；公式引擎使用线性时间 `regex` crate（无回溯型 ReDoS）；`src/base/calc.rs:346` 已有 `visiting` 集合检测字段循环引用。
- **`unsafe` 边界清晰**：全仓库 `unsafe` 仅集中于 6 个文件（`webview.rs`、`clipboard.rs`、`media.rs`、`words.rs`、`autotest.rs` `[dev]`、`updater.rs:227-228` `statvfs`），均为 Objective-C / FFI 边界，未见内存安全滥用。
- **嵌入对象加载与通知转义规范**：[`src/objects.rs:259-293`](../../src/objects.rs#L259-L293) 已区分 `Missing` / `Read` / `Corrupt` 并在损坏时写入 `recovery/` 且拒绝打开编辑（优于文档层）；[`src/sysui.rs:9-24`](../../src/sysui.rs#L9-L24) 的 `quote()` 正确转义了通知正文中的 `\`、`"`、`\n` 并剔除 `\r`。
- **CI 与发布签名校验严格**：[`scripts/check.sh`](../../scripts/check.sh) 与 [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) 已覆盖 `fmt`、`clippy --all-targets --locked -- -D warnings`、`cargo test --locked`、GPUI 排版测试、300 种子 `random_edits` 及 `--no-default-features` 编译校验；[`scripts/build.sh:112-118`](../../scripts/build.sh#L112-L118) 在发版模式下强制校验 `codesign --verify --deep --strict`、拒绝 `cdhash` 并检查 `com.shulan.easylark` 标识，`SHA256SUMS.txt` 附带 Ed25519 签名。

---

## 3. 外部评审报告 15 项逐项核验

### 3.1 核验总览表

| 编号 | 报告主题 | 原评级 | 核验判定 | 建议评级 | 核心补充 / 修正摘要 |
|---|---|---|---|---|---|
| 01 | 启动时禁止把读取失败的原文当空文档编辑 | P0 | **被低估** | **P0** | 损坏提示页也未设只读；备份失败未调用 `report_error`；`list()` 失败污染 `last_doc` |
| 02 | 让恢复流程能从任一步骤中断后继续或回滚 | P0 | **被低估** | **P0** | `stage_restore` 直接写 `restore-pending/` 且先写 `manifest.json`；`swap_in` 吞错并删库；启动开库失败无回滚 |
| 03 | 保存状态应由事务提交结果驱动 | P1 | **准确** | **P1（近 P0）** | `quit_app` 与 `on_app_quit` 漏调 `save_now_queued()`；`objects::flush_dirty` 先清脏标记再写 |
| 04 | 避免失败备份覆盖上一份可用副本 | P1 | **准确** | **P1** | 澄清备份在后台执行；但 `save_now`/`flush_dirty` 在文件框之前运行且忽略 `flush()` |
| 05 | 短词搜索会阻塞键入，拼音组字也会触发 | P1 | **准确** | **P1** | 3 字以上 FTS5 路径亦受 `snippet()` 双 `Vec<char>` 与持锁影响；同源波及文档查找/命令面板等 |
| 06 | 批量导入会漏报失败并反复切换文档 | P1 | **准确** | **P1** | 同步阻塞 UI；单篇触发 1 事务 + 3 `flush` + 2 `list`；`cx.active_window()` 切窗静默丢弃 |
| 07 | 控制启动资源回收的内存峰值 | P1 | **被低估** | **P1** | 10 表扫描无事务快照（TOCTOU）；只读老文件与 `Base` 更新绕过 7 天宽限期可能误删活跃资源 |
| 08 | 给画板与草图的撤销历史增加内存预算 | P2 | **基本准确但有偏差** | **P2** | 常规导入已落盘清空 `data_url`，图片膨胀略被高估；但漏掉 `board/ops.rs:252` 撤销栈无上限 bug |
| 09 | 将表格首次打开与自动保存分开测量 | P2 | **准确** | **P2** | `base::db::load` 已有 `LOAD_US` 但混入 `flush()` 等待；`sheet` 完全无埋点且在 UI 线程同步编码 |
| 15 | 优先优化多维表格的首次筛选和公式排序 | P1 | **准确** | **P1** | 补出 `calc.rs:666` 无效克隆、每行克隆 `Expr` AST、缓存常规字段；debug 压测口径需校准 |
| 10 | 缩窄窗口时优先保住正文 | P1 | **准确** | **P1** | 480 px 最小高度下，3 个居中浮层 `pt(110)` + `max_h(400–420)` 也会纵向裁切底部 |
| 11 | 方向键选中项必须始终可见 | P1 | **准确** | **P1** | 遗漏同源的 `move_picker`（`mp-results` 同样缺失 `ScrollHandle`） |
| 12 | 恢复操作需要可撤销的待处理状态 | P2 | **准确** | **P2** | `stage_restore` 开始即删旧 `restore-pending`；缺乏常驻横幅提示期间编辑归档规则 |
| 13 | 统一全屏编辑器的返回动作 | P2 | **准确** | **P2** | 4 个全屏编辑器均未接入 `tr()`；`Board::is_dirty()` 全量 JSON 对比；`close_embed` 不刷 `sheet` |
| 14 | 更新旧品牌截图与架构图示例 | P2 | **准确** | **P2** | 15 张 `.webp` 均早于更名提交；`board-arch.webp` 有未清理脑图残影；`scripts/` 无截图脚本 |

---

### 3.2 数据与稳定性（01–04、06、07、12）

#### Item 01（P0）：启动时禁止把读取失败的原文当空文档编辑
- **判定与评级**：**被低估**，维持 **P0**。
- **核实结论与代码依据**：
  - [`src/store.rs:443-453`](../../src/store.rs#L443-L453)：`Store::row` 将 `try_row` 的 `Err` 吞成 `None`（并调用 `report_error`），导致上层无法分辨「文档不存在」与「SQLite 读取失败」。
  - [`src/store.rs:540-556`](../../src/store.rs#L540-L556)：`Store::load` 在 `self.row` 为 `None` 时返回 `None`；JSON 解析失败时尝试写入 `recovery/{id}-{now_ms()}.json`，若写备份失败（548–551 行）仅 `eprintln!`，**甚至没有调用 `report_error`**，随后直接返回 `None`；备份成功时返回 `Some((DocContent::corrupt_notice(...), Some(Corrupt { backup })))`。
  - [`src/store.rs:580-606`](../../src/store.rs#L580-L606)：`Store::save` 按 `id` 无条件 `UPDATE docs SET ...`，缺少「该 `id` 已正常加载且未损坏」的写回门禁。
  - [`src/workspace.rs:636`](../../src/workspace.rs#L636)：`Workspace::new` 执行 `store.load(&current).unwrap_or_else(|| (DocContent::new_empty(""), None))`。当 `load` 返回 `None` 时，真实 `current` 文档 ID 被绑定到一个空 `DocContent` 且可编辑（虽然 `Editor::new` 初始 `dirty = false`，零操作不会自动保存，但只要用户输入任意字符，600 ms 后即会以空文档+测试文字**无备份覆盖**原数据库行）。
  - 手动切换文档 [`src/workspace.rs:952-963`](../../src/workspace.rs#L952-L963)：`open_doc` 在 `None` 时提示 `"文档无法打开"` 并提前 `return`，确实不会当空文档打开。
  - 嵌入对象对比：[`src/objects.rs:259-293, 366-403`](../../src/objects.rs#L259-L293) 与 [`src/workspace.rs:260-271`](../../src/workspace.rs#L260-L271) 已区分 `Missing` / `Read` / `Corrupt`，解码失败进 `BROKEN` 并拒绝编辑，实现比文档层更安全。
- **原报告遗漏点**：
  1. **损坏提示页仍可编辑覆盖**：无论启动 `Workspace::new`（636–641 行）还是手动 `open_doc`（957–968 行），在 `corrupt.is_some()` 时**均未调用 `set_read_only(true)`**。尽管提示页宣称“未做任何修改”，用户只要敲击键盘，就会把提示页正文写入 `docs` 原行（仅靠之前的 `recovery/` 备份兜底）。
  2. **`store.list()` 失败污染 `last_doc`**：`Workspace::new`（624–629 行）若遇瞬时读库错误返回空列表，会新建一篇欢迎文档并覆写 `last_doc`。
  3. **`recovery/` 写入非原子且可碰撞**：`store.rs:546-547` 与 `objects.rs:254-255` 均使用 `create_dir_all` + 直接 `fs::write`（无临时文件 `rename`、无 `create_new`、无 UUID 后缀），且 `objects.rs:254` 未清洗来自数据库的 `kind`/`id`。
- **修复建议补充**：除报告建议外，需对 `corrupt.is_some()` 强制只读锁、备份失败接入 `report_error`、`Store::save` 拒绝未成功加载的文档 ID，并将 `recovery/` 备份改为 UUID 命名 + 临时文件原子落盘。

#### Item 02（P0）：让恢复流程能从任一步骤中断后继续或回滚
- **判定与评级**：**被低估**，维持 **P0**。
- **核实结论与代码依据**：
  - [`src/backup.rs:101-145`](../../src/backup.rs#L101-L145)（`stage_restore`）：校验 zip 后直接删空并解压至 `data_dir/restore-pending/`（115–117 行），既不用唯一临时目录，也无完成标记。由于 [`src/backup.rs:82`](../../src/backup.rs#L82) 在导出时最先写入 `manifest.json`，若解压中途崩溃，`restore-pending/` 会残留完整 `manifest.json` 与半残 DB/assets，下次启动 `apply_pending` 会直接将其换入。
  - [`src/backup.rs:150-168`](../../src/backup.rs#L150-L168)（`apply_pending`）：启动仅确认 `pending.exists()` 与 `manifest.json` 可反序列化（不复核 `format`、`schema`、`DB_FILE` 存在性及完整性）；任意出错分支统一拼接 `"从备份恢复失败：{e:#}{kept}。当前数据未改动"`（165 行），存在虚假承诺。
  - [`src/backup.rs:171-203`](../../src/backup.rs#L171-L203)（`swap_in`）：
    1. 第 172 行创建 `recovery/pre-restore-<now_ms()>`（无 UUID，同毫秒可碰撞）。
    2. 第 175–180 行依次 `fs::rename` 移出 `easylark.db`、`-wal`、`-shm`、`assets`，直接使用 `?` 返回且**毫无回滚**。若 DB 已移出而 `-wal` 或 `assets` 失败，活动目录无数据库，随后 `Store::open` 会创建空库。
    3. 第 181–189 行移入新库与 `assets`，无状态日志；若移入新库后崩溃，下次启动会新建第二个 `pre-restore-*` 目录并因 `pending/easylark.db` 缺失而失败，导致新库与旧附件混用或裂开。
    4. 第 190–200 行回滚分支中，所有 `remove_file` / `remove_dir_all` / `rename` 全被 `let _ =` 吞错，且预先删除了 `dir/easylark.db`（已由 `pending` 移出），回滚失败既报告“当前数据未改动”，又使 `restore-failed-<ts>` 缺失数据库。
    5. 第 201 行 `let _ = fs::remove_dir_all(pending);` 吞错：若删除失败且 `manifest.json` 仍存，下次启动会**再次**执行 `apply_pending` 并因 `pending/easylark.db` 已消失而报错。
  - [`src/main.rs:333-355`](../../src/main.rs#L333-L355)：若 `apply_pending` 返回 `Ok(old)` 但后续 `Store::open()` 失败（如迁移异常或备份库不兼容），344 行仅在 `Some(Err(r))` 时附加提示，既不自动回滚，也不向用户展示旧库位于 `recovery/pre-restore-...`。
- **修复建议补充**：`stage_restore` 解压至 `restore-staging-<uuid>` 并完成 `schema` + `integrity_check` 校验后原子 `rename` 到 `restore-pending`；`swap_in` 持久化两阶段状态文件并支持启动断点恢复/回滚；`Store::open()` 在恢复后首次打开失败时自动回滚或在致命弹窗中给出旧库路径。

#### Item 03（P1）：保存状态应由事务提交结果驱动
- **判定与评级**：**准确**，维持 **P1（接近 P0 边界）**。
- **核实结论与代码依据**：
  - [`src/editor/mod.rs:938-967`](../../src/editor/mod.rs#L938-L967)：`save_now_queued`（951–963 行）把请求送入异步 `self.store.save`（960 行）前，就同步将 `self.dirty = false`（956 行）、`self.save_task = None`（957 行）、`self.doc_times.1 = now_ms()`（962 行），并调用 `push_sync()`（[`src/editor/sync.rs:80`](../../src/editor/sync.rs#L80)）与 `flush_stats()`（[`src/editor/mod.rs:1215`](../../src/editor/mod.rs#L1215)）提前更新同步与今日字数。`is_saved()`（965–967 行）仅判断 `!self.dirty`；[`src/workspace.rs:2301, 2396-2397`](../../src/workspace.rs#L2301) 据此显示绿点与 **`"已保存到本地"`**（注：原报告简写为“已保存”）。
  - [`src/store.rs:266-294, 370-403`](../../src/store.rs#L266-L294)：`Writer::run` 将写入报错或 panic 写入**单个 `Option<String>` 槽位**，在 [`src/workspace.rs:800-808`](../../src/workspace.rs#L800-L808) 的 `1500 ms` 轮询消费前可被后续消息（甚至读库错或恢复成功提示）覆盖；仅弹 6 秒普通 toast，不会重置 `dirty`。`flush_timeout`（380–398 行）返回 `true` **仅表示队列空且 `!busy`**，即使全部事务失败或写线程 panic 仍返回 `true`；且**全仓调用方均忽略 `flush()` 的 `bool` 返回值**。
  - [`src/main.rs:302-314, 389-395, 431-436`](../../src/main.rs#L302-L314)：`flush_all()` 忽略 `s.flush()` 结果；`on_window_should_close` 调用 `save_now_queued()` + `flush_all()` 后无条件返回 `true`。
- **原报告遗漏点**：
  1. **退出链路漏调 `save_now_queued()`**：`quit_app`（`main.rs:310-314`，Action `Quit`）与 `cx.on_app_quit`（`main.rs:391-395`，Dock 右键退出/系统关机）**均直接调用 `flush_all()` 而未调用 `editor.save_now_queued()`**（仅 `Workspace::quit` 与 `on_window_should_close` 调用）。焦点不在工作区按 `Cmd+Q` 或通过 Dock 退出时，≤600 ms 防抖窗口内的输入将静默丢失。
  2. **嵌入对象同样“先清脏再异步写”**：[`src/objects.rs:406-421`](../../src/objects.rs#L406-L421) 的 `flush_dirty` 在调用 `persist()`（419 行）**之前**即清零 `e.dirty_since = None`（413 行），顶栏`"已保存到本地"`也完全忽略脏电子表格与在途嵌入对象写入。
- **修复建议补充**：引入文档/对象级单调 `revision`（`dirty_rev` vs `committed_rev`），仅在提交成功后刷新 `committed_rev` 与同步/统计状态；将 `Store::error` 改为带级别的错误队列；在 `quit_app` / `on_app_quit` 补全 `save_now_queued()`；`on_window_should_close` 在超时或失败时阻断关闭并提供导出。

#### Item 04（P1）：避免失败备份覆盖上一份可用副本
- **判定与评级**：**准确**，维持 **P1**。
- **核实结论与代码依据**：
  - **执行线程澄清**：[`src/workspace.rs:1240-1262`](../../src/workspace.rs#L1240-L1262) 通过 `cx.background_spawn` 在后台线程调用 `backup::export`，**不阻塞 UI**。但 `e.save_now` 与 `objects::flush_dirty(true)` 在打开保存对话框 `rx.await` **之前**执行（1241–1242 行），若选路径耗时较长或期间有改动，不会纳入快照。
  - [`src/backup.rs:47-97`](../../src/backup.rs#L47-L97)：第 74 行 `File::create(dest)?` 立即截断已有备份，第 94–96 行在失败后执行 `let _ = fs::remove_file(dest)`，导致旧可用备份被彻底清除；第 67 行固定使用 `backup-snapshot.db` 且界面无导出互斥；第 48 行 `fs::read_dir(dir)?.flatten()` 丢弃条目读取错并忽略软链；第 66 行丢弃 `store.flush()` 返回值；`add_dir` 未排除 `dest` 本身位于 `assets/` 内的情况。
- **修复建议补充**：`save_now`/`flush_dirty` 移至 `rx.await` 之后并校验 `flush()` 成功；采用独立临时快照名 + 同目录临时 `.zip` 包完成校验后原子 `rename` 覆盖目标。

#### Item 06（P1）：批量导入会漏报失败并反复切换文档
- **判定与评级**：**准确**，维持 **P1**。
- **核实结论与代码依据**：
  - [`src/workspace.rs:1308-1376`](../../src/workspace.rs#L1308-L1376)：第 1333 行 `let Ok(s) = std::fs::read_to_string(&p) else { continue };` 直接跳过读失败与非 UTF-8 文件，全部失败时 `failed` 与 `n` 均为空/零而毫无提示；1308–1318 行对文件夹与不支持后缀亦静默忽略。（注：[`src/docxml.rs:98-100`](../../src/docxml.rs#L98-L100) 保证至少返回 1 个 `Title` 块，`blocks[0]` 不会越界 panic。）
  - 逐篇调用 [`src/workspace.rs:979-988`](../../src/workspace.rs#L979-L988) `create_doc` → [`src/store.rs:558-577`](../../src/store.rs#L558-L577) `Store::create`（内部调用 `write_sync` 370–373 行，无 `Result` 返回值、忽略 `flush()` 与 SQL 错误）。**实测放大**：每导入 1 篇文件，在 **UI 线程同步**触发 1 次独立事务、3 次 `store.flush()`（`write_sync` + `create_doc` 的 `reload_docs` + `open_doc` 的 `reload_docs`）、2 次全量 `store.list()` 与 1 次完整 `open_doc` 重载。
  - [`src/workspace.rs:1364-1366`](../../src/workspace.rs#L1364-L1366) 有失败时 toast 只报失败数量与首条原因，掩盖成功数；[`src/workspace.rs:1294`](../../src/workspace.rs#L1294) 取 `cx.active_window()`，选文件期间切窗会静默丢弃。
- **修复建议补充**：改为后台解析 + 单事务 `create_batch` 返回精确 `Result` + 绑定具体 `WindowHandle`/`WeakEntity` + 末尾统一刷新目录并仅打开首篇成功文档。

#### Item 07（P1）：控制启动资源回收的内存峰值
- **判定与评级**：**被低估**（内存问题成立，且存在多处**误删活跃资源/对象**的逻辑与竞态漏洞），维持 **P1**。
- **核实结论与代码依据**：
  - [`src/main.rs:360-381`](../../src/main.rs#L360-L381) 在启动后台线程顺序执行 `prune_history` → `objects::gc` → `asset_reference_texts` → `assets::gc_assets` → `trim_cache`。
  - [`src/store.rs:711-750`](../../src/store.rs#L711-L750)：`reference_texts` 与 `asset_reference_texts` 先后执行，其中后者一次性读取 **10 张表**全部内容进 `Vec<String>`，且对 `objects.data`（含二进制电子表格）调用 `String::from_utf8_lossy` 驻留内存。
- **原报告遗漏的高风险误删点**：
  1. **10 表扫描无只读事务快照（TOCTOU）**：`asset_reference_texts`（725–748 行）是 10 条独立 `SELECT`。若 GC 扫描期间引用从后扫描表（如 `kv`/`objects`/`templates`）移动到已扫描表（如 `docs`），引用将被漏扫，超过 7 天宽限期的文件将被误删。
  2. **遗漏两张表**：扫描未包含 `base_history`（180 天记录历史）与 `comments`（所幸目前设计引用多在正文或 `base_records`）。
  3. **忽略 `flush()` 超时**：第 712、722 行丢弃 `self.flush()` 返回值，超时未落盘时引用集合不完整仍继续删除。
  4. **只读文件与 `Base` 修改绕过 7 天宽限期**：[`src/assets.rs:124-130`](../../src/assets.rs#L124-L130) `import_copy` 用 `File::options().write(true).open(dst)` 刷新 `mtime` 并忽略失败——导入只读（`0444`）老文件会刷新失败；且 `sheet/objs.rs:395` 将文件直接写进 `assets/<uuid>.<ext>`，若启动 GC 在 400 ms `SHEET_DEBOUNCE` 落盘前运行，活跃老文件会被立即清理。此外 [`src/base/db.rs:24-60`](../../src/base/db.rs#L24-L60) `base::db::write` 不更新 `objects.updated`，导致长期仅改记录的旧多维表在删块后 1 秒内即满足 `> 7 天` 条件而被 `objects::gc` 不可逆删除。
  5. **`collect_refs` 特殊字符截断与连接争用**：[`src/assets.rs:144`](../../src/assets.rs#L144) 在空白、`'`, `)`, `<`, `>` 处截断顶层名；[`src/objects.rs:553`](../../src/objects.rs#L553) 后台调用 `store.object_ids()` 直接争用 UI 共享的 `self.conn`（[`src/store.rs:777-779`](../../src/store.rs#L777-L779)）。
- **修复建议补充**：使用独立只读连接开启事务快照流式扫描提取 `HashSet`；`flush()` 超时或有脏对象在途时跳过本轮 GC；修复只读文件 `mtime` 刷新（如改权或写入时重建）及 `base::db::write` 同步刷新 `objects.updated`。

#### Item 12（P2）：恢复操作需要可撤销的待处理状态
- **判定与评级**：**准确**，维持 **P2**。
- **核实结论与代码依据**：[`src/workspace.rs:1265-1280`](../../src/workspace.rs#L1265-L1280) 仅提供 12 秒 toast 提示，无二次信息确认弹窗、无并发锁；[`src/backup.rs:100-116, 150-168`](../../src/backup.rs#L100-L116) 与 [`src/workspace/panels.rs:1375-1383`](../../src/workspace/panels.rs#L1375-L1383) 未提供待恢复查询、常驻状态条与撤销接口，且 `stage_restore`（116 行）会在开始解压新包前删掉旧 `restore-pending`。建议结合 Item 02 一并重构。

---

### 3.3 性能、批处理与架构（05、08、09、15）

#### Item 05（P1）：短词搜索会阻塞键入，拼音组字也会触发
- **判定与评级**：**准确**（影响面与长词路径上的 `snippet()` 开销被略微低估），维持 **P1**。
- **核实结论与代码依据**：
  - [`src/line_input.rs:95-98, 395-417`](../../src/line_input.rs#L95-L98)：`changed()` 无条件触发 `InputEvent::Changed`；`replace_and_mark_text_in_range()` 在第 398 行设置私有字段 `self.marked`（53 行）后仍调用 `self.changed(cx)`（416 行），且 `submit`/`up`/`down`（214–228 行）均未检查 `marked.is_some()`。
  - [`src/workspace.rs:1390-1439`](../../src/workspace.rs#L1390-L1439)：`quick_open` 在第 1395 行调用 `e.save_now(cx)`（**仅入异步队列不 `flush()`**，刚编辑完立刻搜索可能漏检）；第 1398 行监听 `Changed` 直接在 UI 线程同步调 `self.store.search(q.trim(), 30)`，经 `with_conn()` 锁住共享只读连接（[`src/store.rs:346-349, 413-416`](../../src/store.rs#L346-L349)）。
  - [`src/store.rs:215-217, 679-706, 975-983`](../../src/store.rs#L215-L217)：`docs_fts` 使用 `fts5(..., tokenize = 'trigram')`。`q.chars().count() >= 3` 走 `MATCH`，但 `ORDER BY` 仍需对全量命中排序；`< 3` 字符退回全表 `instr(lower(...))`（SQLite `lower()` 仅对 ASCII 生效）。**`snippet()` 对最多 30 条命中全文分配两份 `Vec<char>`**（976、978 行，每字符 8 字节，百万字正文单篇即 ~16 MB），且在持有 `Store::conn` 互斥锁期间执行；此外 `needle` 用 `flat_map(char::to_lowercase)` 而 `lower` 取 `.next()`，对 `İ` 等 1-to-many 小写折叠会失配。
  - **同类无防抖/IME 路径波及**：文档内查找 `refresh_find()`（[`src/editor/mod.rs:1256-1282`](../../src/editor/mod.rs#L1256-L1282)）、移动选择器 `refresh_move_picker`（[`src/workspace.rs:1497`](../../src/workspace.rs#L1497)）、命令面板（[`src/workspace/panels.rs:1579, 1624`](../../src/workspace/panels.rs#L1579)）、画板查找（[`src/board/find.rs:88`](../../src/board/find.rs#L88)）、电子表格查找（[`src/sheet/mod.rs:1788`](../../src/sheet/mod.rs#L1788)）与多维表格搜索（[`src/base/editor.rs:971`](../../src/base/editor.rs#L971)）。
- **微基准方法论点评**：原报告在 `sqlite3 :memory:` 测得中位数 `145 ms`，虽证明同步全扫风险，但遗漏了：1) Rust 侧持锁期间 `snippet()` 的双 `Vec<char>` 内存分配与扫描（3+ 字 FTS5 路径同样要付最多 30× `snippet()` 成本）；2) `prepare_cached` 与连接互斥竞争；3) GPUI 列表重绘耗时。

#### Item 08（P2）：给画板与草图的撤销历史增加内存预算
- **判定与评级**：**基本准确但有偏差**，维持 **P2**。
- **核实结论与代码依据**：
  - [`src/board/view.rs:378, 572-585`](../../src/board/view.rs#L378) 与 [`src/sketch/view.rs:419, 543-556`](../../src/sketch/view.rs#L419) 确为 `VecDeque` 存储整份 `doc.clone()`（上限 `200`），`commit()` 再次深拷贝送写线程；[`src/sketch/model.rs:63-78, 146-157`](../../src/sketch/model.rs#L63-L78) `SketchDoc` 含 `elements` 与 `files`。
- **偏差与遗漏**：
  - **偏差点（略微高估图片膨胀）**：[`src/sketch/io.rs:93-109`](../../src/sketch/io.rs#L93-L109) 导入与 [`src/sketch/ops.rs:857`](../../src/sketch/ops.rs#L857) 插入图片时已将 `data_url` 落盘到 `assets/` 并调用 `f.data_url.clear()`（仅导出时内联）；`BoardDoc` 的 `ElKind::Image`（[`src/board/model.rs:52`](../../src/board/model.rs#L52)）也仅存路径字符串。常规场景下不会把多 MB Base64 图片乘以 200 份留存内存（除非缺乏逗号或落盘失败）。不过大量自由画笔点集与 `Element.extra` 仍会随 200 次深拷贝膨胀。
  - **遗漏 bug（无界撤销栈）**：[`src/board/ops.rs:252`](../../src/board/ops.rs#L252) 结束文本编辑时直接 `self.undo.push_back(before);`，**未检查 `len() > 200`**，可导致撤销栈无限增长。
  - **全仓撤销栈对比**：文档编辑器（[`src/editor/mod.rs:867-869`](../../src/editor/mod.rs#L867-L869)）上限 500 步且基于 `Arc<Block>` 共享，但 5 万块超大文档仅指针向量即约 `200 MB`；多维表格（[`src/base/model.rs:997-1008, 1263-1266`](../../src/base/model.rs#L997-L1008)）上限 200 步增量 `Change`，但全表批量改 10 万行单步仍持全量镜像；电子表格委托 IronCalc `UserModel::undo()`。

#### Item 09（P2）：将表格首次打开与自动保存分开测量
- **判定与评级**：**准确**，维持 **P2**。
- **核实结论与代码依据**：
  - [`src/base/db.rs:143-190`](../../src/base/db.rs#L143-L190)：`load()` 已记录 `stress::LOAD_US`，但内部 `load_inner()` 在 152 行于 UI 线程阻塞调用 `store.flush()`，随后顺序查 4 张表并解码装配，`LOAD_US` 混淆了「等待写队列」与「读取+解码装配」。
  - [`src/objects.rs:131-174, 259-270, 406-421`](../../src/objects.rs#L131-L174) 与 [`src/main.rs:397-402`](../../src/main.rs#L397-L402)：`Board`/`Sketch` 在写线程序列化，而 **`Sheet` 无论加载还是每 `200 ms` 轮询触发 `flush_dirty`（`SHEET_DEBOUNCE = 400 ms`）均在 UI 线程同步全量编解码整个工作簿**，且完全无耗时埋点。

#### Item 15（P1）：优先优化多维表格的首次筛选和公式排序
- **判定与评级**：**准确**（行号补充：`calc.rs` 增量逻辑延续至 `760` 行），维持 **P1**。
- **核实结论与代码依据**：
  - [`src/base/editor.rs:523-548`](../../src/base/editor.rs#L523-L548)：`rows()` 第 529 行**每次调用（含每帧渲染）**用 `serde_json::to_string` 序列化 `v.filter` 和 `v.sorts` 拼接缓存键；第 536 行在调用 `refresh_rows` **之前**就整份克隆了整个 `Vec<String>`（10 万行即 10 万次堆 `String` 分配），即便无变更或增量失败退回全量重建（545 行）也已白白克隆。
  - [`src/base/calc.rs:682-760`](../../src/base/calc.rs#L682-L760)：视图缓存失效且日志断层、结构变更、涉及计算列或变更数 `> 2000` 时同步退回全量 `view_records()`；增量插入对每条变更行 `partition_point` + `Vec::insert`（最坏约 `2000 × N` 挪动）。
- **报告未点出的三个核心热路径瓶颈**：
  1. [`src/base/calc.rs:666`](../../src/base/calc.rs#L666)（`sort_records`）：`std::mem::take(&mut r.clone())` 对临时克隆取值，10 万行白做 10 万次 `String` 堆分配。
  2. [`src/base/calc.rs:389-400`](../../src/base/calc.rs#L389-L400)（`eval_formula`）：第 392 行每行求值都整棵克隆已解析的 `Expr` AST，并每次分配 `BaseEnv`。
  3. [`src/base/calc.rs:334-362`](../../src/base/calc.rs#L334-L362)（`fval`）：连普通存储字段（如 `Number`/`Select`）也写入 `cache.vals`，单次 cache miss 伴随 3 次 `RefCell::borrow_mut()` 与多次 `String` 克隆。
- **压测方法论点评**：[`src/base/tests.rs:963-999, 1040-1066`](../../src/base/tests.rs#L963-L999) 注释明确要求 `--release` 构建。原报告命令 `cargo test --locked base::tests::perf_ ...` 跑在 debug 模式，绝对耗时被放大 10–30 倍；且测试置 `b.persist = false`（跳过写队列与 `log_history`），`perf_incremental` 还直接调用 `b.refresh_rows` 绕过了 `BaseEditor::rows()` 的 10 万行克隆开销。

---

### 3.4 交互与界面（10、11、13、14）

#### Item 10（P1）：缩窄窗口时优先保住正文
- **判定与评级**：**准确**（纵向高度与浮层溢出略有低估），维持 **P1**。
- **核实结论与代码依据**：
  - [`src/main.rs:406, 416`](../../src/main.rs#L406) 设默认尺寸 `1320 × 860`、最小尺寸 `720 × 480`。
  - 左文档树 `256 px`（[`src/workspace.rs:2021-2023`](../../src/workspace.rs#L2021-L2023)）、右大纲 `220 px`（[`src/workspace.rs:2737-2739`](../../src/workspace.rs#L2737-L2739)）、右评论 `280 px`（[`src/workspace.rs:2578-2580`](../../src/workspace.rs#L2578-L2580)）均为 `.flex_none()` 且开关互不排斥。三栏齐开总宽 `756 px > 720 px`，承担压缩的 `.flex_1().min_w(px(0.))` 正文区（[`src/workspace.rs:3279-3299`](../../src/workspace.rs#L3279-L3299)）宽度归 `0 px` 并横向溢出 `36 px`。
- **原报告遗漏点**：在 `480 px` 最小窗口高度下，`render_switcher`（`workspace.rs:2923-2954`）、`render_palette`（`panels.rs:1633-1671`）与 `render_move_picker`（`workspace.rs:1562-1606`）均硬编码顶部 `pt(110)` + 列表 `max_h(400–420)`，总高度达 `560–616 px > 480 px`，弹层底部条目及提示栏会被裁切。

#### Item 11（P1）：方向键选中项必须始终可见
- **判定与评级**：**准确**（遗漏 `move_picker`），维持 **P1**。
- **核实结论与代码依据**：
  - 命令面板（[`src/workspace/panels.rs:1567-1605, 1621-1696`](../../src/workspace/panels.rs#L1567-L1605)）共 27 条固定命令（约 `972 px > 400 px`）与快速打开（[`src/workspace.rs:1397-1422, 2912-3015`](../../src/workspace.rs#L1397-L1422)）最多 30 条结果（约 `1080–1620 px > 420 px`），均只改选中索引而未绑定 `ScrollHandle` / `.track_scroll(...)`。
  - **遗漏的同类缺陷**：移动文档选择器 `move_picker`（[`src/workspace.rs:1498-1509, 1526, 1604-1608`](../../src/workspace.rs#L1498-L1509)）同样支持 `Up`/`Down` 键选择，且 `mp-results` 为 `.max_h(px(400.)).overflow_y_scroll()`，**同样缺失 `ScrollHandle`**。
  - 可直接复用大纲（`UniformListScrollHandle` + `scroll_to_item`，`workspace.rs:204, 2787`）或斜杠菜单（`ScrollHandle` + `scroll_to_item` + `scrolled` 防抢滚轮，`editor/menus_render.rs:388, 427`）的成熟模式。

#### Item 13（P2）：统一全屏编辑器的返回动作
- **判定与评级**：**准确**，维持 **P2**。
- **核实结论与代码依据**：
  - 四端按钮位置与文案确实不统一：电子表格左上角 `"退出"`（[`src/sheet/view.rs:653, 697`](../../src/sheet/view.rs#L653)）、画板右上角 `"取消"` + `"完成"`（[`src/board/ui.rs:601, 616`](../../src/board/ui.rs#L601)）、草图右上角 `"完成"`（[`src/sketch/ui.rs:272`](../../src/sketch/ui.rs#L272)）、多维表格右上角 `"所有修改自动保存在本机"` + `"完成"`（[`src/base/chrome.rs:78-82`](../../src/base/chrome.rs#L78-L82)）。
  - **补充细节**：1) 4 个全屏编辑器均未接入 [`src/i18n.rs`](../../src/i18n.rs) 的 `tr()`；2) `Board::is_dirty()`（`board/view.rs:598`）通过全量 `serde_json::to_string` 比较；3) `Workspace::close_embed`（`workspace.rs:616-621`）退出电子表格时不触发 `objects::flush_dirty(true)`，存在 ≤400 ms 内存滞留（依赖应用退出刷盘）。

#### Item 14（P2）：更新旧品牌截图与架构图示例
- **判定与评级**：**准确**，维持 **P2**。
- **核实结论与代码依据**：
  - `docs/screenshots/` 下 15 张 `.webp` 均来自旧版 `8f595f8` 提交（早于 `0717f0e` 更名）。直读图片确认：`welcome.webp` 含「石渠 / Stonebrook」旧品牌文案；`board-arch.webp` 架构图底层确实叠着未清理的思维导图残影（“排期紧张”及被遮挡的橙/蓝连线），且缺少 v2.8.0 新增的 `取消` 按钮；`scripts/` 目录下目前没有任何截图生成脚本。
  - **其他旧品牌文档与导出残留**（不含 `Cargo.toml` crate 名及兼容用 `stonebrook://asset/`）：[`docs/FEATURES.md:1, 228, 424`](../../docs/FEATURES.md#L1)、[`docs/VENDOR_PATCHES.md:3-4`](../../docs/VENDOR_PATCHES.md#L3-L4)、[`assets/iconlib/THIRD_PARTY_LICENSES.txt:1`](../../assets/iconlib/THIRD_PARTY_LICENSES.txt#L1)、[`src/sketch/model.rs:94`](../../src/sketch/model.rs#L94)（`https://stonebrook.app`）与 [`src/sketch/svg.rs:55`](../../src/sketch/svg.rs#L55)（`svg-source:excalidraw (stonebrook)`）。

---

## 4. 关键机制与风险路径可视化

### 4.1 数据启动恢复、异步写入与退出风险链路

```mermaid
flowchart TD
    Start["应用启动 main()"] --> Lock["single_instance() 非.app或带环境变量跳过锁"]
    Lock --> Apply["backup::apply_pending()"]
    Apply -->|"swap_in 移出旧库无回滚 / 回滚吞错"| BrokenDir["活动目录缺库或新旧混杂"]
    Apply -->|"通过"| Open["Store::open()"]
    Open -->|"恢复后开库失败"| Fatal["致命弹窗 未告知旧库位置且不自动回滚"]
    Open -->|"正常"| WS["Workspace::new()"]
    WS -->|"load() 返回 None 绑定真 ID 到空文档"| Overwrite["输入后 600ms 覆盖原库内容"]
    WS -->|"corrupt.is_some() 未设只读"| Overwrite
    WS -->|"正常编辑"| Save["save_now_queued() 立即清 dirty"]
    Save -->|"仅入队 忽略 flush 返回值"| Writer["Writer 单槽位错误覆盖 退出无 checkpoint"]
    Quit["Cmd+Q 或 Dock 退出 (quit_app / on_app_quit)"] -->|"未调用 save_now_queued()"| Loss["最近 <=600ms 文档输入与未刷盘 Sheet 丢失"]
```

### 4.2 备份恢复串联更新器越权替换 `.app` 链路（N1）

```mermaid
sequenceDiagram
    participant Attacker as "恶意备份包 (.zip)"
    participant Backup as "backup::stage_restore / swap_in"
    participant DB as "easylark.db + assets/"
    participant Updater as "updater::restore_pending / schedule_install"
    participant Shell as "/bin/sh INSTALL_SH"

    Attacker->>Backup: "导入含伪造 easylark.db 与 assets/evil.app 的备份"
    Backup->>DB: "swap_in 整体替换 easylark.db 与 assets/"
    Note over DB: "kv 表预设 auto_install_update=1 与 pending_update"
    Note over DB: "路径设为 /Users/<name>/EasyLark/updates/../assets/evil.app"
    Updater->>DB: "启动调用 restore_pending()"
    Updater->>Updater: "仅用逻辑 Path::starts_with(updates_dir) 校验，无 canonicalize 与验签"
    Updater-->>Updater: "State 置为 Ready（高版本号且 Info.plist 匹配）"
    Note over Updater,Shell: "应用退出触发 install_on_quit() -> schedule_install()"
    Updater->>Shell: "mv 替换已签名的 轻雀.app 为未校验 evil.app 并执行 xattr -cr"
    Shell->>Shell: "rm -rf stage（parent.parent 误删非预期目录）"
```

### 4.3 搜索与十万行多维表格 UI 线程阻塞路径

```mermaid
flowchart LR
    Key["LineInput 按键 / 拼音组字"] -->|"无防抖 响应 marked"| SyncSearch["UI 线程同步调用 Store::search"]
    SyncSearch -->|"短词 <3 字"| Scan["全表 instr(lower()) 扫描"]
    SyncSearch -->|"长词 >=3 字"| FTS["FTS5 MATCH + 全命中排序"]
    Scan --> Lock["持有 Store::conn 互斥锁调用 snippet()"]
    FTS --> Lock
    Lock --> Alloc["最多 30 篇全文各分配 2 份 Vec<char>"]

    BaseUI["BaseEditor::rows() 每次渲染/交互"] -->|"每帧 JSON 序列化 filter+sorts"| Clone100k["先整份克隆 100k Vec<String>"]
    Clone100k -->|"缓存失效 / 变更 >2000"| Full["UI 线程同步全量 view_records()"]
    Full --> Hot["sort_records 无效 clone + 每行克隆 Expr AST + fval 全字段写缓存"]
```

---

## 5. 原报告未覆盖的深度发现（N1–N22）

### 5.1 新增发现总览表

| 编号 | 类别 | 严重度 | 标题 | 核心源码位置 |
|---|---|---|---|---|
| N1 | 安全 / 更新 | **P0** | 更新器 `restore_pending` 未验签 + 逻辑路径穿越（可与备份恢复串联替换 `.app`） | `src/updater.rs:514-536, 319-373`；`src/backup.rs:171-189` |
| N2 | 崩溃 / 国际化 | **P0** | 中文/非 ASCII 字符串 UTF-8 字节边界切片确定性 Panic | `src/sheet/funcs.rs:134-136, 170-171`；`src/webview.rs:526-527` 等 |
| N3 | 迁移 / 兼容 | **P0** | v2.8.2 数据目录与备份文件名切换导致旧数据不可见且拒绝恢复旧备份 | `src/store.rs:27-30, 148-153`；`src/backup.rs:113` |
| N4 | 安全 / 更新 | **P1** | 更新器版本回滚 / 降级漏洞（未校验 `zip_name` 匹配版本号） | `src/updater.rs:150-165` |
| N5 | 安全 / 网络 | **P1** | 网页卡片 `fetch` 与离屏 `snapshot_url` SSRF 及任意 JS 执行 | `src/linkcard.rs:87-95, 311-312`；`src/webview.rs:70, 185, 370-387` |
| N6 | 安全 / 沙箱 | **P1** | 本地 `WKWebView` 离线 CSP 注释绕过与同目录过宽读权限 | `src/webview.rs:70, 516-533`；`src/editor/attach.rs:308-314` |
| N7 | 安全 / 文件 | **P1** | 任意本地文件读取 / 外泄（Excalidraw `stonebrookPath` 与 HTML 粘贴 `file://`） | `src/sketch/model.rs:153-154`；`src/sketch/io.rs:90-144`；`src/convert.rs:534-547, 1473-1476` |
| N8 | 安全 / 系统 | **P1** | 全应用 10+ 处 `cx.open_url` 缺少 URL scheme 白名单 | `src/editor/button.rs:186`、`src/editor/links.rs:161` 等 9 处 |
| N9 | 安全 / DoS | **P2** | 解压炸弹与无上限文件读入（zip / drawio / Excalidraw LZ / attach） | `src/backup.rs:104-131`；`src/board/drawio.rs:68`；`src/sketch/io.rs:194-260` |
| N10 | 稳定 / DoS | **P2** | 多维表格公式引擎 DoS 与运行时 Panic（无深度/内存预算、`TEXT`/`SORT` 崩溃） | `src/base/formula.rs:147-1218` |
| N11 | 稳定 / 持久化 | **P2** | 单实例锁跳过与误判、无 `SIGTERM`/`SIGINT` 处理、退出无 WAL checkpoint、`load` 不 `flush` | `src/main.rs:317-331`；`src/store.rs:252-293, 322, 540-556` |
| N12 | 性能 / 内存 | **P2** | `sheet_list()` UI 线程 N+1 全表 `LIKE` + 全量解码、`board/ops.rs:252` 撤销无上限等 | `src/sheet/data.rs:723-745`；`src/board/ops.rs:252`；`src/store.rs:564-666` |
| N13 | 安全 / 注入 | **P2** | 导出 HTML 协议注入、`video_page` 属性注入与 CSV 公式注入 | `src/convert.rs:354, 470, 505`；`src/editor/attach.rs:330-345`；`src/base/io.rs:47` |
| N14 | 稳定 / 进程 | **P2** | 外部命令（`bsdtar`/`qlmanage`/`sips`）缺超时与 `--`、`notify` 线程风暴 | `src/editor/archive.rs:56-62`；`src/editor/attach.rs:388`；`src/sysui.rs:33-41` |
| N15 | 稳定 / 并发 | **P2** | 资源与配置写入非原子、作者名乱序覆盖、`shortcuts.rs` 失败清零、`DefaultHasher` 持久化 | `src/assets.rs:43-130`；`src/settings.rs`；`src/shortcuts.rs:76-85`；`src/webview.rs:425-432` |
| N16 | 安全 / 网络 | **P2** | `linkcard` DNS Rebinding / 代理绕过及更新器 URL/跨卷 `mv` 次级风险 | `src/linkcard.rs:193-272`；`src/updater.rs:163-165, 251-274, 332-339` |
| N17 | 稳定 / 代码 | **P2** | 生产代码 160 处 `unwrap`/`expect`（重点：`NaN` 排序与 `Mutex` 锁中毒级联 panic） | `src/diagram/sugiyama.rs`、`src/settings.rs`、`src/board/view.rs` 等 |
| N18 | 工程 / 安全 | **Low** | `default = ["dev"]` 与正式版 4 处未隔离 `STONEBROOK_SCRIPT` 环境变量 | `Cargo.toml:11`；`src/main.rs:318, 419`；`src/updater.rs:468`；`src/sysui.rs:28` |
| N19 | 架构 / 维护 | **Low** | `src/workspace.rs`（3,338 行）上帝对象与 20+ 超 1,200 行单文件 | `src/workspace.rs` 等 |
| N20 | 工程 / CI | **Low** | CI 缺 `cargo audit`/集成测试、`release.yml` 缺 tag 校验/Hardened Runtime/超时 | `.github/workflows/ci.yml`、`.github/workflows/release.yml`、`scripts/build.sh` |
| N21 | 体验 / 杂项 | **Info** | 备份不含快捷键/CSS、跨卷 `EXDEV`、`panic.log` 无轮转、4 处未接入 `tr()` 等 | `src/backup.rs`、`src/workspace.rs:2959-2996`、`src/workspace.rs:3239-3260` |
| N22 | 演进对照 | **Info** | 与 `docs/code-review/CODE_REVIEW.md`（v2.2.0）对比：已修与新引入缺口梳理 | `docs/code-review/CODE_REVIEW.md` |

---

### 5.2 高危发现（P0 / P1）

#### N1（P0）：更新器 `restore_pending` 未验签 + 逻辑路径穿越（可与备份恢复串联）
- **位置**：[`src/updater.rs:514-536`](../../src/updater.rs#L514-L536)（`restore_pending`、`bundle_version`）、[`src/updater.rs:319-373`](../../src/updater.rs#L319-L373)（`schedule_install`）、[`src/backup.rs:171-189`](../../src/backup.rs#L171-L189)（`swap_in`）
- **根因与攻击链**：
  - `restore_pending` 从 SQLite `kv: pending_update` 读取 `(Release, PathBuf)`，仅用 `app.starts_with(updates_dir())` 做**逻辑前缀比较**（未 `canonicalize()`，亦未拒绝符号链接或 `..`），随后只拆字符串比对 `Info.plist` 版本号，**不重验 Ed25519 签名或 SHA-256**。
  - 若攻击者诱导用户导入一份恶意 `.zip` 备份，在 `easylark.db` 中预设 `auto_install_update=1` 与指向目标默认目录（如 `/Users/<name>/EasyLark/updates/../assets/evil.app`）的 `pending_update`，并将伪造的 `.app` 放进备份 `assets/` 内；`swap_in` 换入库与附件后，重启即把状态置为 `Ready`，退出时 `schedule_install` 会用 `/bin/sh` 把已签名的 `轻雀.app` 替换为未校验的 `evil.app` 并执行 `xattr -cr` 清除隔离属性；同时 `stage = app.parent().parent()` 可能导致 `rm -rf "$stage"` 误删父级目录。
- **修复建议**：`restore_pending` 不信任 DB 存储的路径，改为仅按版本号推导固定目录，执行 `canonicalize()` + `starts_with`（拒绝符号链接）并重新校验代码签名/哈希；`backup::swap_in` 恢复后清除 `pending_update`、`auto_install_update`、`skipped_version` 等本机更新态 KV。

#### N2（P0）：中文 / 非 ASCII 字符串 UTF-8 字节边界确定性 Panic
- **位置**：
  - [`src/sheet/funcs.rs:134-136, 170-171`](../../src/sheet/funcs.rs#L134-L136)（`completion_prefix`、`current_call`）
  - [`src/webview.rs:526-527`](../../src/webview.rs#L526-L527)（`load_file`）
  - [`src/board/drawio.rs:27, 78, 115`](../../src/board/drawio.rs#L27)（`is_drawio`、`url_decode`、`color`）
  - [`src/sketch/io.rs:121`](../../src/sketch/io.rs#L121)（`urlencoding_decode`）
- **根因与触发路径**：
  - 在电子表格单元格输入以 `=` 开头的中文公式（如 `=中文` 或 `=SUM(中文`），`rfind(...).map(|i| i + 1)` 会在多字节 UTF-8 字符内部产生非法字节索引，随后的 `&text[start..]` / `&head[s..]` **必然触发 Rust 切片越界 Panic**，导致整个应用崩溃。
  - `webview.rs:526-527` 将 `html.to_lowercase()` 的字节偏移直接用于切片原 `html` 字符串，遇小写化前后字节长度变化的 Unicode 字符（如 `İ`、`K`）同样 Panic；`drawio.rs` 与 `sketch/io.rs` 存在固定字节截断和 `%` 后多字节切片 Panic。
- **修复建议**：全面改用 `str::floor_char_boundary`、`char_indices`、基于字节 slice 的解析或 `eq_ignore_ascii_case`。

#### N3（P0）：v2.8.2 数据目录与备份文件名切换导致旧版数据不可见且拒绝恢复旧备份
- **位置**：提交 `d3334d8`、[`src/store.rs:27-30, 148-153`](../../src/store.rs#L27-L30)、[`src/backup.rs:113`](../../src/backup.rs#L113)
- **根因与影响**：
  - v2.8.2 将 `DATA_DIR_NAME` 从 `"Stonebrook"` 改为 `"EasyLark"`、`DB_FILE` 从 `"stonebrook.db"` 改为 `"easylark.db"`，并移除了对 `STONEBROOK_DATA_DIR` 的兼容。
  - 老用户（v2.8.1 及更早）升级到 v2.8.3 后，应用启动会直接创建全新的空库 `~/EasyLark/easylark.db`，原有 `~/Stonebrook/stonebrook.db` 数据看似“全部丢失”；即使用户手动使用旧版备份 `.zip` 执行恢复，`backup::stage_restore`（113 行）严格查找 `ar.by_name(DB_FILE)`（即 `easylark.db`），也会报错 `"备份里没有数据库"` 而拒绝导入。
- **修复建议**：在 `Store::open` 之前检测若 `~/EasyLark` 不存在而 `~/Stonebrook/stonebrook.db` 存在，提供一键迁移/复制引导；`backup::stage_restore` / `swap_in` 兼容识别旧版备份中的 `stonebrook.db` 并重命名为 `easylark.db`。

#### N4（P1）：更新器版本回滚 / 降级漏洞
- **位置**：[`src/updater.rs:150-165`](../../src/updater.rs#L150-L165)（`parse_release`）
- **根因**：`parse_release` 仅要求资产名后缀为 `-{arch}.app.zip`，**未校验 `zip_name` 匹配 `rel.version`**。虽然 `SHA256SUMS.txt` 有 Ed25519 离线验签，但若发布渠道（GitHub Release 元数据）被篡改，攻击者只需挂一个更高 `tag_name`，配上旧版已签名 `.app.zip` 与旧版 `SHA256SUMS.txt` + `.sig`，即可通过全部密码学校验并把用户降级到存在已知漏洞的旧版本（且由于跳过 `bundle_version` 二次校验的时机问题或旧版自身替换，存在持续降级风险）。
- **修复建议**：强制检查 `zip_name == format!("EasyLark-{version}-{arch}.app.zip")`，并在解压后校验 `bundle_version(&app) == Some(version)`。

#### N5（P1）：网页卡片 `fetch` 与离屏 `snapshot_url` SSRF 及任意 JS 执行
- **位置**：[`src/linkcard.rs:87-95, 311-312`](../../src/linkcard.rs#L87-L95)；[`src/webview.rs:70, 185, 370-387`](../../src/webview.rs#L70)
- **根因**：
  - `src/linkcard.rs:247-272` 虽实现了带公网 IP 校验的 `get_public_bytes`，但 `linkcard::fetch`（312 行）实际调用的是未校验的 `get_bytes`（直接随默认策略跟踪重定向，无 IP/scheme 黑白名单）。打开包含恶意 URL 的 `LinkCard` 文档即可在联网开启时探测本机回环、局域网或云元数据服务。
  - 当网页缺少 `og:image` 时，`start_fetch`（89 行）调用 `webview::snapshot_url`，使用的 `fetch_view`（`webview.rs:185`）开启了 JS 且置 `allow_remote = true`。`NavGuard::decide`（70 行）在 `allow_remote == true` 时对**一切协议**放行，允许执行远程任意脚本或跳转内网/`file://` 并把首屏截图写入 `assets/`。
- **修复建议**：`linkcard::fetch` 改用 `get_public_bytes`；`snapshot_url` 前校验 `is_public_http`，且 `NavGuard` 在 `allow_remote` 下仍须阻断非 `http`/`https` 协议及非公网主机。

#### N6（P1）：本地 `WKWebView` 离线 CSP 注释绕过与同目录读权限过宽
- **位置**：[`src/webview.rs:70, 516-533`](../../src/webview.rs#L70)；[`src/editor/attach.rs:308-314`](../../src/editor/attach.rs#L308-L314)
- **根因**：
  - 离线模式（`network = false`）`load_file` 用 `html.to_lowercase().find("<head")` 注入 CSP `<meta>`。若上传 HTML 在真实 `<head>` 前包含 `<!-- <head> -->`，CSP 标签将被插进 HTML 注释内部而完全失效；同时因允许 `'unsafe-inline'` 且 `NavGuard::decide`（70 行）对 `!main`（iframe）无条件放行，攻击者可通过 iframe 或外联脚本发起请求。
  - `Preview::Pdf`（`attach.rs:312`）使用 `network = true` 路径，开启 JS 且无 CSP，同时用 `loadFileURL_allowingReadAccessToURL` 授权读取整个父目录。
- **修复建议**：离线 HTML 直接将 CSP 前置到文档最开头或借助 `WKContentRuleList` 强制拦截网络；`NavGuard` 对 `!main` 子框架执行同等校验；PDF 预览禁用 JS 并采用独立临时/子目录隔离。

#### N7（P1）：任意本地文件读取 / 外泄（Excalidraw `stonebrookPath` 与 HTML 粘贴 `file://`）
- **位置**：[`src/sketch/model.rs:153-154`](../../src/sketch/model.rs#L153-L154)；[`src/sketch/io.rs:90-113, 134-144`](../../src/sketch/io.rs#L90-L113)；[`src/convert.rs:534-547, 1473-1476`](../../src/convert.rs#L534-L547)
- **根因**：
  - `SketchFile::local_path`（JSON 字段 `stonebrookPath`）可随外部 `.excalidraw` 文件或剪贴板反序列化带入；`externalize_files` 在 `data_url` 为空时保留该路径；后续用户导出 JSON 或复制元素时，`inline_files`（137 行）会直接 `std::fs::read` 任意本地文件（如 `~/.ssh/id_rsa`）并 Base64 编码进 `dataURL`。
  - HTML 粘贴（`convert.rs:1473-1476`）接收 `<img src="file:///...">` 并在文件存在时直接记录路径，后续导出 HTML 时 `img_src`（534–547 行）同样 `std::fs::read` 并 Base64 内联（且读取失败回退路径 L545 未做 `html_escape`）。
- **修复建议**：外部导入/粘贴草图强制清空 `local_path`；`inline_files` 与 `img_src` 仅允许读取经过 `canonicalize()` 校验归属 `assets/` 目录的文件；HTML 导入拒绝 `file://`。

#### N8（P1）：全应用 10+ 处 `cx.open_url` 缺少 URL scheme 白名单
- **位置**：[`src/editor/button.rs:186`](../../src/editor/button.rs#L186)、[`src/editor/links.rs:161`](../../src/editor/links.rs#L161)、[`src/base/editor.rs:689`](../../src/base/editor.rs#L689)、[`src/base/cells.rs:244`](../../src/base/cells.rs#L244)、[`src/base/detail.rs:99`](../../src/base/detail.rs#L99)、[`src/sheet/objs.rs:273, 1038`](../../src/sheet/objs.rs#L273)、[`src/sketch/interact.rs:468`](../../src/sketch/interact.rs#L468)、[`src/sketch/tools.rs:363`](../../src/sketch/tools.rs#L363)、[`src/editor/blocks.rs:1580`](../../src/editor/blocks.rs#L1580)
- **根因**：上述入口直接把文档或表格中的任意字符串传给 `cx.open_url`（macOS 调 `NSWorkspace.openURL`），未像 `NavGuard` 那样限制协议，点击恶意文档链接或按钮可唤起 `file://`、`smb://`、`ssh://` 等本地或外部高危处理器。
- **修复建议**：封装统一 `open_external_url()`，严格白名单 `http://`、`https://`、`mailto:`。

---

### 5.3 中危发现（P2）

- **N9（P2）解压炸弹与无上限读入**：[`src/backup.rs:104-131`](../../src/backup.rs#L104-L131) 对 `ar.len()`、`manifest.json` 及 `io::copy` 均无大小/条目数/压缩比上限；[`src/board/drawio.rs:68`](../../src/board/drawio.rs#L68) `DeflateDecoder::read_to_string` 无上限；[`src/sketch/io.rs:194-260`](../../src/sketch/io.rs#L194-L260) `lz_decompress` 无字典/输出上限且 `1u32 << n` 存在移位溢出；[`src/editor/attach.rs:228`](../../src/editor/attach.rs#L228) 与 [`src/webview.rs:524`](../../src/webview.rs#L524) 整文件 `fs::read` 无上限。
- **N10（P2）多维表格公式引擎 DoS 与 Panic**：[`src/base/formula.rs`](../../src/base/formula.rs) 的递归下降 `Parser`、`ev`、`project`、`refs` 与 `FVal::flat` 均无递归深度上限，深层嵌套可致栈溢出；多层嵌套 `REPT`（L955）、`SUBSTITUTE`、`FILTER`/`MAP` 无步数与输出字节预算；`REGEXREPLACE` 每次求值调用 `Regex::new`（L1151）无编译缓存；`TEXT()`（L975）传入非法 `chrono` 格式串（如 `%Q`）会 panic；`from_ymd`/`EDATE` 存在 `i32` 溢出与日期越界 panic；`SORT`/`SORTBY`（L1211–1218）跨类型比较不满足严格弱序可能触发 `sort_by` panic。
- **N11（P2）单实例锁、信号处理与 SQLite WAL 生命周期**：
  - [`src/main.rs:317-331`](../../src/main.rs#L317-L331)：非 `.app` 运行或设置 `STONEBROOK_SCRIPT` 时完全跳过单实例锁；建锁失败通过 `.ok()?` 静默继续无锁运行；`try_lock()` 把所有 I/O 错误（不止 `WouldBlock`）均当成已有实例并退出。
  - 缺少 `SIGTERM` / `SIGINT` 信号处理，杀进程时不会刷新脏状态；[`src/store.rs:252-293, 322`](../../src/store.rs#L252-L293) 写线程永久 detach，退出时无显式 `PRAGMA wal_checkpoint(TRUNCATE)` 与 `close()`，且未开 `PRAGMA foreign_keys=ON`。
  - [`src/store.rs:540-556`](../../src/store.rs#L540-L556) `Store::load` 不调用 `self.flush()`，异步 `save()` 后紧接 `load()`（如 `link_mention` 后）可能读到旧内容。
- **N12（P2）额外性能与内存隐患**：
  - [`src/sheet/data.rs:723-745`](../../src/sheet/data.rs#L723-L745) `sheet_list()` 对每张本机电子表格在 UI 线程执行全表 `LIKE '%id%'` 扫描 `docs.content`，并调用 `objects::sheet(&id)` 把全部电子表格完整解码进内存（冲刷 `CACHE_CAP = 32` 的 LRU）。
  - [`src/board/ops.rs:252`](../../src/board/ops.rs#L252) 结束文本编辑时 `self.undo.push_back(before);` 漏掉 200 步上限裁剪。
  - [`src/base/editor.rs:564-566`](../../src/base/editor.rs#L564-L566) 每次 `update_view` 同步查 `get_kv`；[`src/base/detail.rs:631`](../../src/base/detail.rs#L631) 拉取全篇文档所有评论后在 Rust 中过滤；[`src/store.rs:564-666`](../../src/store.rs#L564-L666) `create`/`move_doc`/`set_deleted`/`purge` 在 UI 线程调用 `write_sync()` 阻塞等待队列清空；`set_deleted` 不清理 `docs_fts` 索引。
- **N13（P2）导出 HTML 协议注入、`video_page` 属性注入与 CSV 公式注入**：[`src/convert.rs:354, 470, 505`](../../src/convert.rs#L354) 仅对 `<a href>` 做 `html_escape` 而未拦截 `javascript:`/`data:`；[`src/editor/attach.rs:330-345`](../../src/editor/attach.rs#L330-L345) 直接将提取的扩展名拼入 `<video src="video.{ext}">`；[`src/base/io.rs:47`](../../src/base/io.rs#L47) CSV 导出未对 `=`/`+`/`-`/`@` 前缀转义。
- **N14（P2）外部命令健壮性与通知线程风暴**：[`src/editor/archive.rs:56-62`](../../src/editor/archive.rs#L56-L62) `bsdtar -tvf` 无超时、无 stdout 缓冲上限且未防 `-`；[`src/editor/attach.rs:388`](../../src/editor/attach.rs#L388) `qlmanage` 与 [`src/editor/imgview.rs:64`](../../src/editor/imgview.rs#L64) `sips` 依赖 `PATH`、无超时与 `--`；[`src/base/model.rs`](../../src/base/model.rs) 批量自动化触发通知会在 `sysui::notify` 无上限 `std::thread::spawn` 调用 `osascript`。
- **N15（P2）资源/配置非原子写入与竞态**：[`src/assets.rs`](../../src/assets.rs) 及调用方（`linkcard.rs`、`convert.rs`、`base/editor.rs`）落盘均非临时文件原子替换；`to_ref_with`（`assets.rs:43-45`）的 `!rel.contains("..")` 会误伤如 `report..v2.png` 的合法文件名；[`src/workspace.rs:700-706`](../../src/workspace.rs#L700-L706) 每次击键异步写 `author` 易乱序覆盖；[`src/shortcuts.rs:83`](../../src/shortcuts.rs#L83) 序列化失败会写入空文件；[`src/webview.rs:425-432`](../../src/webview.rs#L425-L432) 将跨版本不稳定的 `DefaultHasher` 用于持久化缓存文件名；[`src/base/db.rs:119-190`](../../src/base/db.rs#L119-L190) 部分损坏记录直接跳过且不备份。
- **N16（P2）`linkcard` DNS Rebinding / 代理绕过与更新器次级风险**：`get_public_bytes`（[`src/linkcard.rs:193-272`](../../src/linkcard.rs#L193-L272)）先解析检查再交 `ureq` 二次解析存在 DNS Rebinding 窗口，且启用系统代理时可被代理侧 DNS 绕过，IPv6 黑名单遗漏 `64:ff9b::/96` 等；`updater.rs:163-165, 251-274` 未强制限制下载 URL 必须为 `https://` 与 GitHub 域名，且 `INSTALL_SH` 跨卷 `mv` 非原子。
- **N17（P2）生产代码 160 处 `unwrap`/`expect` 风险**：精确统计生产代码含 `unwrap` 149 处、`expect` 10 处、`unreachable!` 1 处（测试/dev 代码另含 448 处）。高风险点包括遇到 `NaN` 即 panic 的浮点 `partial_cmp().unwrap()`（[`src/editor/mod.rs:1315`](../../src/editor/mod.rs#L1315)、[`src/diagram/sugiyama.rs:235, 824, 841`](../../src/diagram/sugiyama.rs#L235)、[`src/diagram/flowchart.rs:199, 535, 620`](../../src/diagram/flowchart.rs#L199)）以及多处 `Mutex::lock().unwrap()`（[`src/settings.rs:23, 56, 61`](../../src/settings.rs#L23)、[`src/board/view.rs:193, 1428, 1434`](../../src/board/view.rs#L193) 等）。

---

### 5.4 低危与工程化发现（Low / Info）

- **N18（Low）`dev` 特性与正式版环境变量泄漏**：[`Cargo.toml:11`](../../Cargo.toml#L11) 设 `default = ["dev"]`，手动执行 `cargo build --release` 会意外编入 `autotest.rs`（含 `STONEBROOK_SHOT_CMD` 命令执行）；且即便用 `--no-default-features` 打包，正式版仍有 4 处未加 `cfg` 隔离地读取 `STONEBROOK_SCRIPT`（`main.rs:318, 419`、`updater.rs:468`、`sysui.rs:28`），可绕过单实例锁与自动更新检查。
- **N19（Low）上帝对象与文件膨胀**：[`src/workspace.rs`](../../src/workspace.rs) 高达 `3,338` 行，全仓有 20 余个单文件超过 `1,200` 行，模块边界耦合度较高。
- **N20（Low）CI / 发布与依赖治理缺口**：
  - CI（[`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)）缺少 `cargo audit` / `cargo deny` 漏洞与许可扫描、缺少 `cargo clippy --no-default-features`、`dependabot.yml` 未监控 `cargo`、`tests/` 下仅有 `fixtures/` 而无集成测试 `.rs` 文件。
  - 发版（[`.github/workflows/release.yml`](../../.github/workflows/release.yml)、[`scripts/build.sh`](../../scripts/build.sh)）未校验 Git tag 与 `Cargo.toml` `version` 一致、签名私钥写入 `/tmp/release-signing.pem`（建议改用 `$RUNNER_TEMP` + `trap` 清理）、未启用 `--options runtime`（Hardened Runtime）与 Apple 公证、`release.yml` 的 `build` job 缺少 `timeout-minutes`；`.git` 体积已达 `61 MB`（含 `10 MB` 的 `docs/assets/easylark-promo.mp4`）。
- **N21（Info）杂项体验与工程细节**：备份未含 `shortcuts.json` 与自定义 CSS；`recovery/` 与 `assets/` 若跨挂载点 `rename` 会报 `EXDEV`；`panic.log` 无大小轮转；[`src/workspace.rs:2959, 2961, 2996`](../../src/workspace.rs#L2959) 与 [`src/editor/links.rs:302`](../../src/editor/links.rs#L302) 共有 4 处文案在 `en.tsv` 已有译文却未调用 `tr()`；全局 `escape` 捕获未覆盖 `about`、`shortcuts_panel` 与 `more_menu`。
- **N22（Info）与 [`docs/code-review/CODE_REVIEW.md`](./CODE_REVIEW.md)（v2.2.0）演进对比**：v2.2.0 评审提出的 P0/P1 核心整改（相对资源路径、GC、LRU、写线程 `catch_unwind`、`NavGuard`、`is_public_http`、初始更新器）已在 `2026-11-11` 的两轮迭代中基本落地；本次发现的 `N1–N16` 均为历史评审未覆盖领域（公式、UTF-8 切片、URL scheme）或在 `v2.2 → v2.8.3` 演进（如更新器恢复、数据目录迁移）中新引入的缺口。

---

## 6. 修订后的分阶段实施路线图

### 6.1 实施路线图

```mermaid
flowchart LR
    P0["Phase 0: 发布前阻断 (1-3天)\n01/02 恢复回滚与只读锁\nN1 恢复验签与路径安全\nN2 中文公式 UTF-8 Panic\nN3 旧目录与备份兼容"] --> P1["Phase 1: 安全与可靠性加固 (~1周)\n03 提交回执与退出刷盘\n04 备份原子写 / 11 滚动随动\nN4 防降级 / N5 SSRF / N6 CSP\nN7 本地文件防外泄 / N8 URL白名单"]
    P1 --> P2["Phase 2: 性能与高频交互 (1-2周)\n05 异步防抖搜索与片段裁剪\n06 批量导入 / 07 流式快照 GC\n10 窄窗保正文 / 12 恢复横幅\n15 多维表后台排序与热路径\nN9 解压上限 / N10 公式预算 / N12"]
    P2 --> P3["Phase 3: 体验统一与工程治理 (持续)\n08 撤销字节预算 / 09 埋点拆分\n13 四端返回统一 / 14 截图重录\nN14-N21 拆分大文件、CI 审计、公证"]
```

> 注：若上述排期需进一步细化，可按以下优先级表执行验证与门禁。

### 6.2 关键回归测试与性能校准清单

1. **必须补入 `tests/` 的故障注入集成测试**：
   - `01`：模拟数据库读取失败、`recovery/` 写入失败、损坏 JSON 启动与切换，验证编辑被只读阻断且数据库原行字节级不变。
   - `02 + N1`：在 `stage_restore` 与 `swap_in` 每步 `rename` 之间注入错误；构造恶意备份含 `pending_update` 路径穿越，验证 `apply_pending` 回滚完整且 `restore_pending` 拒绝未验签或越界路径。
   - `03`：测试慢写、事务失败、`flush` 超时关闭窗口、`Cmd+Q` 与模拟应用退出，验证“已保存到本地”仅在事务提交后亮起且 ≤600 ms 内容不丢。
   - `N2 / N5 / N6 / N7`：测试电子表格输入 `=中文` 与 `=SUM(中文`、HTML 注释伪造 `<!-- <head> -->`、导入含 `stonebrookPath` 的外部 `.excalidraw` 文件及 `linkcard` 重定向至 `127.0.0.1`。
2. **性能基线校准命令（必须在 Release 配置下执行）**：

```sh
# 1. 多维表格十万行基准（务必加 --release，避免 debug 放大耗时）
cargo test --release --locked base::tests::perf_ -- --ignored --nocapture --test-threads=1

# 2. 完整本地检查与更大规模随机编辑测试
STONEBROOK_FUZZ_SEEDS=2000 scripts/check.sh

# 3. 正式打包（自动启用 --no-default-features 剔除 dev 代码）
scripts/build.sh --no-dmg
```

---

## 7. v2.8.4 修复追踪

在 `v2.8.4` 迭代中，对照本报告逐项完成整改与验证（含按用户确认保留现状及跳过的条目）：

| 编号 | 状态 | v2.8.4 处理说明 |
|---|---|---|
| 01 | **已修复** | 新增 `DocLoad`、`load_detail`、`try_list`、`blocked_docs` 写保护、`recovery/` 原子写入；对损坏/读错文档强制只读锁 |
| 02 | **已修复** | `stage_restore` 使用唯一暂存目录 + DB/schema 校验 + `.ready` 标记；`swap_in` 引入 `restore-journal.json` 与严格回滚、`rollback_restore` 兜底 |
| 03 | **已修复** | `Editor` 按 `saved_rev`/`committed_rev` 提交确认驱动「已保存到本地」；`Store` 队列化错误/通知；补全退出与关窗前全部窗口刷盘及失败确认弹窗 |
| 04 | **已修复** | `export_backup` 先选路径后刷盘并加导出并发锁；`backup::export` 使用唯一临时快照与同目录临时 `.zip` 原子 `rename` 覆盖 |
| 05 | **已修复** | 新增 `LineInput::is_composing()` 屏蔽拼音组字阶段搜索；`quick_open` 120ms 防抖 + 独立只读连接后台搜索 + O(关键词) 流式 `snippet()` |
| 06 | **已修复** | 捕获窗口句柄、`background_spawn` 解析并记录全部读取/解析失败、单事务 `create_batch` 写入、汇总成功与失败提示 |
| 07 | **已修复** | `visit_asset_references` 在 `BEGIN DEFERRED` 快照内流式扫描（含 `base_history`/`comments`、`sheet` 尾部 ext）；修复只读文件 `mtime` 与 `base::db::write` 时间戳更新 |
| 08 | **已修复** | 为画板与草图撤销/重做栈增加 `approx_bytes()` 128 MiB 字节预算上限（至少保留 1 步） |
| 09 | **已修复** | 拆分多维表格 `FLUSH_US` 与 `LOAD_US` 指标，并为电子表格补充 `SHEET_SAVE_US` / `SHEET_LOAD_US` 埋点 |
| 10 | **已修复** | 窄窗口下自动临时折叠辅助侧栏保住正文最小宽度；短窗口下动态收缩居中浮层高度与顶部留白 |
| 11 | **已修复** | 为命令面板（`palette-list`）、快速打开（`sw-results`）与移动选择器（`mp-results`）绑定 `ScrollHandle` 随动滚动 |
| 12 | **已修复** | `restore_backup` 并发保护、新增 `pending_restore_info` / `cancel_restore` 与工作区顶部常驻「立即重启恢复 / 取消恢复」横幅 |
| 13 | **已修复** | 四端全屏编辑器统一 `tr("返回文档")` 返回动作与英文译文；`close_embed` 退出时立即 `flush_dirty(true)` |
| 14 | **按确认跳过** | 保留现有 `docs/screenshots/` 与历史说明文档不变 |
| 15 | **已修复** | `BaseEditor::rows()` 取消每帧 JSON 缓存键序列化及前置整份克隆；`calc.rs` 使用 `Rc<Expr>` 并移除 `sort_records` 无效克隆 |
| N1 | **已修复** | `restore_pending` 严格按版本号固定路径推导并拒绝符号链接 + `codesign` 校验；`stage_restore` 剥离备份中本机更新器 KV |
| N2 | **已修复** | 修复 `sheet/funcs.rs`、`webview.rs`、`board/drawio.rs`、`sketch/io.rs` 中文/非 ASCII UTF-8 字节边界切片 Panic |
| N3 | **按确认保持现状** | 保持 `v2.8.2` `EasyLark` 数据目录与 `easylark.db` 独立策略（不恢复旧 `Stonebrook` 目录或 `stonebrook.db` 兼容） |
| N4 | **已修复** | `parse_release` 与 `download` 强制校验资产名匹配 `EasyLark-{version}-{arch}.app.zip` 及解压后 `bundle_version` 一致 |
| N5 | **已修复** | `linkcard::fetch` 改用 `get_public_bytes`；`snapshot_url` 前置公网校验；`NavGuard` 远程导航禁止 `file://` 与回环/内网地址 |
| N6 | **已修复** | 离线 `WKWebView` 改为紧跟 `<!doctype>` 前置注入 CSP（防 `<!-- <head> -->` 绕过）；拦截 `!main` 子框架；PDF 预览禁用 JS 并收敛单文件读权限 |
| N7 | **已修复** | 外部 Excalidraw 导入/剪贴板强制清空 `local_path`；`inline_files` 与导出 `img_src` 限制仅读取 `assets/`（及缓存 `cache/`）内文件；HTML 粘贴拒绝 `file://` |
| N8 | **已修复** | 新增 `ui::open_external_url` 仅放行 `http`/`https`/`mailto` 协议并全仓替换 14 处 `cx.open_url`；HTML 本地打开限定 `assets/` 内文件 |
| N9 | **已修复** | 备份 zip 限制条目数/单文件/总体积及禁用符号链接；限制 draw.io 解压、LZ 解压及 HTML/附件读入大小上限 |
| N10 | **已修复** | 公式引擎增加递归深度 `MAX_DEPTH = 64`、`REPT`/文本/迭代上限、有界 `Regex` 缓存、`TEXT()` 非法格式容错、溢出安全日期算术与 `cmp_sort` 严格弱序 |
| N11 | **已修复** | `single_instance` 仅在 `WouldBlock` 时退出激活前窗；新增 `Store::shutdown()` 在退出前执行 `PRAGMA wal_checkpoint(TRUNCATE)`；`load_detail` 读前 `flush` |
| N12 | **已修复** | 修复 `board/ops.rs:252` 撤销栈 200 步上限裁剪；`sheet_list()` 消除 N+1 `LIKE` 扫描；`set_deleted` 同步清理/恢复 `docs_fts` |
| N13 | **已修复** | 导出 HTML 增加 `safe_href` 协议过滤；`video_page` 扩展名 ASCII 清洗；CSV 导出前缀转义防公式注入 |
| N14 | **已修复** | `archive.rs` 拒绝 `"-"` 并限制 `bsdtar` stdout 8 MiB 及建树深度；`qlmanage`/`sips` 规范绝对路径与 `--`；`sysui::notify` 限制最大 4 并发 |
| N15 | **已修复** | 原子写入覆盖 `assets`/`shortcuts`/`recovery`/`backup`；`has_parent_dir` 放行 `report..v2.png`；`author` 走有序队列；字号限制 12..=20；`hash_key` 改用 SHA-256 |
| N16 | **已修复** | 更新器 URL 强制 `https://` 与 `INSTALL_SH` 选项 `--` 终止符；扩展 IPv6 保留地址段拦截 |
| N17 | **已修复** | 排序改用 `f32::total_cmp` 消除 NaN Panic；多处 `Mutex::lock()` 改用 `unwrap_or_else(|e| e.into_inner())` |
| N18 | **已修复** | 4 处 `STONEBROOK_SCRIPT` 环境变量读取全部限定 `cfg!(feature = "dev")` |
| N19 | **按确认跳过** | 保留 `src/workspace.rs` 及大文件现有模块划分 |
| N20 | **部分已修复（其余跳过）** | 已加固 `release.yml` tag 版本一致性/60 分钟超时/`$RUNNER_TEMP` 密钥清理、`build.sh --locked`、`check.sh --no-default-features clippy`；Apple 公证与 `.git` 历史重写按确认跳过 |
| N21 | **已修复** | `panic.log` 超过 5 MiB 自动轮转；补全 `tr()` 国际化接入；全局 Escape 捕获补充关闭 `about`、`shortcuts_panel`、`more_menu` |
| N22 | **说明项** | 与 `docs/code-review/CODE_REVIEW.md` 演进对照说明 |
