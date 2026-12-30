# Mac 分支 v0.9 验收证据采集（pawko-mac-desktop-v07）

> 只读采集自 `/Users/gouzi/orca/workspaces/pawko/pawko-mac-desktop-v07` 的 HEAD（全部用 `git show HEAD:<path>` 读取）。采集时该工作区存在未提交改动（`docs/MACOS_V07_ACCEPTANCE.md`、`tools/mac.sh`、`tools/test-mac-fault.sh` 及未跟踪 `test/v09/`、`test/mac-exporter-gate.py`、`tools/test-mac-exporter.sh` 等），本文一律不采用，仅记 HEAD 提交内容。

## 1. 分支 / HEAD / 日期 / 版本与工具链

| 项 | 内容 |
|---|---|
| 分支 | `gouzil/pawko-mac-desktop-v07` |
| HEAD | `28f824f5db36c13c9790725c51152f885b39de2c`（短 `28f824f`），2026-12-30 21:28:13 +0800，`Index M05 transcript, three window readings, synthetic receipt boundaries and offline Mac results` |
| 文档版本口径 | PRD v0.9；各记录自称「Mac 隔离子集 / 部分通过」，正式 `Pawko.app` 始终锁定，只构建、签名与静态检查，未启动、未安装 |
| 构建产物 | arm64 `Pawko.app`（正式，3 文件：Info.plist、CodeResources、主程序）与 `PawkoTest.app`（隔离测试，3 文件）；本机 ad hoc 签名，`codesign --verify --deep --strict` 通过 |
| 工具链 | 原生 rustup Rust 1.98.1（P06/M04/M05 记录）与 1.99.1（P08 接收端、M01–M06 索引 R 轮）；Swift 6.4.4（R 轮）；官方 NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`（短 `9b9260c`）+ 对应 CLI；独立离线 Cargo 缓存（`CARGO_NET_OFFLINE=true`、禁 wrapper/增量）；无 Java/JVM 工具链（构建日志、依赖树、包内容、进程树抽样均 0 命中） |
| 宿主环境 | macOS arm64 图形登录会话（历史 `docs/ACCEPTANCE.md` 记为 Apple M3 Max、64 GiB、macOS 27.3 arm64 26C62、Xcode 27.3；v0.9 文档只写「arm64 隔离包、本机图形会话」） |
| 真实模型 | v0.9 全部 P01–P10 / M01–M06 记录均声明**未调用模型**；N08 使用上游模型结构经手写转译的页面，未重新推理；历史 v0.3 `docs/ACCEPTANCE.md` 用过本机 MiniCPM-o 4.5（不属 v0.9） |
| 真实录音/播放 | **未使用**麦克风或扬声器；语音均为合成文本片段、合成播报/停止回执、模拟授权 |
| 真机/模拟器 | Mac 无真机；Android 模拟器/真机未由本分支启动。P08 双端仅**只读核对**固定记录（Android `df86963` + Mac `54446f4`）；历史 v0.3 `docs/ACCEPTANCE.md` 有 Redmi K30 5G 真机与 AVD 记录（不属 v0.9） |
| 平台侧提交链（本分支） | P01/P02：`d8de824`→`42d1168`；P10：`3724e45`→`86979ad`；P07：`292ceef`→`13688ab`；P09：`c1b122a`→`e1ccb9b`；P06：`390489a`→`356eb1e`；M04 语音：`b545691`→`64da040`；M04 相册控制：`a9bb60e`→`d6cc487`；M05：`984f03d`→`28f824f`（均在本分支） |

### 文档引用的共用核心 / 公共层提交

| 提交 | 主题（git log 摘要） | 引用文档 |
|---|---|---|
| `6d8991e`（全 `6d8991e6627706b19ecbe181d4f4f166d59130f0`） | Store scoped conversations, references, drafts and interviews in one version-fenced native vault book | 正式构建固定相册：P01/P02、P06、P07、P09、P10、M03_RESTART、M04_ALBUM_CONTROL、M04_VOICE、M05、NATIVE_TASK_VIEW |
| `9992965` | Separate pinned role compatibility, old window evidence and trusted record checks from device acceptance | 隔离测试相册：P06、P09、M04_ALBUM_CONTROL、M04_VOICE、M05 |
| `023bf6d` | Checkpoint album pause requests, executor confirmation and explicit fenced resume | M04_ALBUM_CONTROL：隔离包逐字取 `task.rs`、`checklist.rs`，`scheduler.rs` 同版；共用 171 项库测试全过 |
| `34b46f6` | Fence synthetic voice mute and explicitly resume the same authorized session | M04_VOICE：隔离构建固定共用语音；M05 沿用 |
| `c0b486e` | Exercise mute handoff, route receipts, unknown results and terminal fences | M04_VOICE：语音运行文件与固定版相同 |
| `f2d4396` | Exercise mock authentication and scoped reauthorization | P07：`mock_auth` 限于私有 `#[cfg(test)]`，外部宿主从固定对象逐字提取；test/mac-core-contract 复跑其 5 项测试 |
| `c726f1f` / `543df7d` | Fence built-in album build changes… / Separate shared P09 upgrade evidence… | P09：核对升级用例、范围记录与旧窗口记录 |
| `ef2b42a4f4fecb4daded63b4cf3ea54eedb59344`（`ef2b42a`） | Persist P08 phone dispatch and split isolated stdio roles with explicit Mac review | P08_RECEIVER：独立调试 example（`shared/album/src/vault/p08/isolated.rs`、`p08.rs`、`tests/p08_host.py`） |
| `fef753bf31a8c7f1991a2ff43215d4f4de7d36e2`（`fef753b`） | Relay only a durable, revision-bound synthetic Mac refusal… | P08_WINDOW：Mac `54446f4` 与 Android `df86963` 共用的拒绝回执版本 |
| `fbd0e943defa216902f3ce5cce528ebc4b3806b8`（`fbd0e94`） | Relay album Agent and scheduler handoffs across isolated native role restarts with vault counters | P08_WINDOW：714a4bd 原轮固定接收核心；Android 旧轮 |
| `8d04adc`（`8d04adcc63b115e1c328f0b5f63886bf3e734c09`） | Expose native album rendering through C ABI | PLUGIN_PROGRESS：原生宿主仅接内存渲染（非文件导出） |
| `5dd9c9d` / `87ae093` / `253ccdc` | Issue one fenced write permit after checkpoint / Add task handoff transition contract / Persist task handoff and verify uncertain album writes | PLUGIN_PROGRESS：均未接 Mac 原生宿主；`87ae093` Lease 未接 Engine，P03/P04 未验 |
| `1d0f984` / `84db04e` / `5c22d83` / `58f2e46` | Add built-in synthetic voice service contract… / Require durable interaction event claims / Add guarded built-in interaction handoff / Keep native voice controls available… | P06：从 `1d0f984` 提取 `voice_service.rs`；旧交互固定 `84db04e`；`58f2e46` 为旧宿主历史证据 |
| `dc39cc2` / `82c7150` / `1dd2ea0` | 旧相册核心 / 导出器版本绑定 | PLUGIN_PROGRESS 历史对照（旧 Engine + Rust gate） |
| `f397c3c` / `3fa36a9` | Queue authorized conversation generation requests / Exercise authorized conversation with local model | PLUGIN_PROGRESS：个人应用队列未接 Mac 提交控件，共享 Rust 测试不代表平台接入 |
| `be0a777` / `55de4b0` | Bind encrypted task summaries to trusted checkpoints / Add locked native task views… | M03_CHAT 基线；NATIVE_TASK_VIEW 历史基线 |
| `8fbe619` | verify offline revision with local model | N08_APPVIEW：只读输入与共享 Rust 固定提交 |
| `2cc404c` / `c0d0609` / `600effc` / `1f9d745` / `5dfe8ed` / `04271ff` | 个人应用/分账页/AppView/隔离 | DIRECT_PACKAGE_TEST、VERSION_FENCE_APPVIEW、SIGNED_SPLIT_APPVIEW（均 `Bundle::source` 或同进程，非原包直接加载） |
| `b651f1c` / `ebd10a5` / `9297ff7` | 原生会话宿主 / session.rs+policy.rs / render_fds | NATIVE_SESSION_EVIDENCE：3 项原生测试；无平台授权 |
| `8b7dc22b99a067dd018eea7a449da7509d90f9fe` | （test/mac-album-task 固定相册提交） | test/mac-album-task/README.md：P03/P04 旧宿主测试 |
| `c38b0a8` / `b747540` / `81260eb` / `cb13a5e` | 服务状态/清单/撤权复查/AlbumRuntime | PANEL_SANDBOX_DIAGNOSTICS、PHOTO_PICKER_EVIDENCE：共享层，Mac 未接 |

## 2. P01–P10 逐项证据

### P01 内置/停用/不兼容/仅 Mac 实现清单
- **状态：部分**（隔离测试包内可信服务清单与观测子集；真实平台发现、认证远端、真实服务生命周期未验）。
- **平台实现 / 记录**：`d8de824`（PawkoTest 新增仅测试编译的「服务」页与 `mac/nsh-host/services_fixture.rs`，基于 `d8127fd`）；记录 `42d1168`。正式 `Pawko.app` 不编译该模块与页面，正式配置锁定。
- **共用核心**：`6d8991e` 固定归档（未升级/改写）：`services::{built_in_album_declarations, inspect, Availability, Location, Declaration, Service, Registry, ResolveError}`、`discovery::{discover, RemoteReport, Selection}`、`lifecycle::{AlbumLifecycle, RemoteDependency, RemoteObservation}`。
- **覆盖**：同一页四行——`画册（本机）`（built-in、启用/兼容 true、必需 `album.auth@1`/可选 `album.notes@1`、已选、`Available`）；`紧凑（本机）`（built-in、停用、`Disabled`）；`画册（远端 remote-mac）`（`Remote`、仅远端可用、本机安装：否）；`紧凑（远端 legacy-platform）`（`compatible=false`、`Incompatible`、本机安装：否）。`actual`/`effective` 三态 `None`/`Some(false)`/`Some(true)`；观测来源「未观测 / 宿主健康检查 / 受监管本机进程（`/bin/sleep 30`，读取仅 `try_wait`，停止 `kill`+`wait`）」；统计 `spawns/stops/grants/installs/dynamic_loads`。**未列第三方或 Mac-only 实现，仅两个内置包名**。
- **实窗标记**：`NATIVE_SERVICES_READ_PASS: entries=4 builtin=1 disabled=1 incompatible=1 remote=1 switch=no-spawn spawns=0 stops=0 grants=0 installs=0 dynamic=0`；`NATIVE_SERVICES_CATALOG_PASS`；`NATIVE_SERVICES_OBSERVE_PASS`；`NATIVE_SERVICES_READ_WINDOW_PASS`（读中观测变化整份 `unavailable` 并清空旧行，再读恢复）。
- **构建/依赖检查**：两包 arm64、严格本地签名、各 3 文件；锁定依赖树 620/655 行；`otool -L` 33/34 项；警告 0；正式包测试/服务标记扫描 0、`nm` 中 `pawko_services_*` 与 `pawko_test_album_entries` 0，隔离包 `pawko_services_*` 7 个；无 Java/JNI/JVM；`desktop/state.rs` 2/2 通过；本轮 20 个子进程全退出 0（M03 13 + M02 5 + 服务 2）。
- **Rust 单测/集成**：通过共用 `services/discovery/lifecycle` 契约在隔离包内驱动；未单列 Rust 测试数量；服务 `read`/`observe` 进程采样（约 50 ms）只见受监管 `sleep`，无 JVM。
- **模拟 vs 真实**：声明、选择、远端报告、依赖组合、观测均为合成或可信宿主模拟；不接真实平台发现、远端认证或真实插件进程；未启用第三方安装/动态加载/授权扩展。
- **真实 Mac 隔离应用**：是（`PawkoTest.app` 实窗，程序化无障碍动作驱动）；真实设备/录放未做；Mac+Android 联测未记录。
- **失败/未验**：首次构建缺 `services_fixture`（`build-nsh-macos.sh` 显式文件列表未含新模块），补入后通过；一条 `never read` 警告已移除。未验：真实平台/认证发现源、真实服务生命周期与健康检查、远端身份/签名/真实网络、第三方安装与动态加载、真实依赖事件与跨端等待、人工界面/键盘/VoiceOver、正式配置运行时。

### P02 依赖缺失/恢复/可选/循环
- **状态：部分**（与 P01 同源的依赖子集；完整端上场景仍缺）。
- **平台实现 / 记录**：同 P01（`d8de824`、`42d1168`）；共用 `6d8991e` 的 `Registry`/`AlbumLifecycle`。
- **实窗**：`画册依赖` 等待本机 `album.auth@1`（启动 0）；`紧凑独立` 运行中（启动 1）；`画册循环` 成环 `album.export@1`（启动 0）；`紧凑远端` 等待远端 `remote-mac:album.export@1（unknown）`（启动 0）。`dep-register` 仅登记仍等待（启动 0）；`dep-active` 后运行（启动 1）；`dep-refresh` 再刷新两次仍启动 1（只注册一次）；`dep-optional-remove` 移除可选提供方后仍运行（启动 1），`dep-optional-add` 重新登记仍启动 1；`dep-remote-online` 后远端报告 `online` 仍等待（启动 0），独立 `紧凑` 仍运行、循环组合只阻断自身。
- **标记**：`NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online`。
- **构建/依赖/模拟/真实 Mac/联测**：同 P01；依赖注册与激活由测试操作触发，真实系统依赖事件、跨设备传输、端上服务生命周期未验；Mac+Android 未记录。
- **未验**：P02 完整端上场景仍缺（PLUGIN_PROGRESS、SERVICES_CATALOG 均明示）。

### P03 相册待确认时切换 Agent + 访谈转写继续
- **状态：本分支未整项证明**。`docs/MACOS_V09_PLUGIN_PROGRESS.md`：「P03、P04、P05、P08 在此 Mac 分支仍未整项证明；共用 `87ae093` 的 Lease 尚未接 Engine，不能将原相册确认当成 Agent 或调度切换。P03 的正式访谈执行器仍未接入」；M05_INTERVIEW：「P03 真实执行端缺口保留」「P03 旧宿主已验合成访谈多来源顺序，未重做 Agent 交接」。
- **平台/共用**：v0.9 正式 Mac 宿主未接 Agent 切换；`f397c3c`/`3fa36a9` 个人应用队列未接 Mac 提交控件；`87ae093` Lease 未接 Engine。
- **旧宿主历史证据（非 v0.9 全项通过）**：`test/mac-album-task/README.md`，固定共用 `8b7dc22b99a067dd018eea7a449da7509d90f9fe`（2026-12-29 干净构建全流程退出 0）：覆盖两种内置规则 Agent 切换、旧 Agent Lease 确认/渲染拒绝且零输出、新 Agent 读原状态；两个测试线程经共用 `interview::Interview` 写三段合成转写（第一段切换前、第二段切换任务持久化回调中、第三段切换后，独立单宿主明文夹具），同步信号与全局序号证明顺序；待确认时结束进程，新进程重开访谈并核对三段全局顺序/每来源序号/重复事件原序号/冲突与缺序拒绝、恢复第二张封面/草稿/进度/待确认，旧 Agent 原票据不能确认或渲染。标记 `P03_AGENT_SWITCH_INTERVIEW_PASS`、`INTERVIEW_REVIEW_SAVED_FOR_REOPEN`、`INTERVIEW_REOPEN_REVIEW_AND_STALE_PASS`、`INTERVIEW_REOPEN_MENU_A_SINGLE_EXPORT_PASS`、`INTERVIEW_DISTINCT_PROCESS_REOPEN_PASS`。文档明示：Agent 为共用核心两个内置规则实现，切换由隔离测试宿主执行；访谈存储为隔离明文夹具，非正式受保护存储、模型、语音或真人录放；正式应用 Agent 切换/平台授权/双端接力未验，**不能视为 P03 全项通过**。
- **未记录**：v0.9 隔离包中「相册待确认时切换 Agent 且访谈转写继续」的组合实窗、正式访谈执行器、真实设备/录放/双端。

### P04 替换调度器 + 迟到回执 + 重连，单写者，重发前核对
- **状态：本分支未整项证明**。PLUGIN_PROGRESS：「P04/P08 尚待 Android 协调的隔离联测」；「`5dd9c9d` 的 `FencedWrite` 是检查点成功后签发的一次性 Rust 内存许可。当前 Mac 的 A、B 均进入 `Engine.confirmReview`，实际写在同步 `Engine.tick`；既有短命 gate 只回 `apply` 字符串、退出后 Java 再执行 `Vault.put`，不能携带或消费此许可。仍需共用可信宿主桥接在同一任务锁下持久提交、持有并消费许可、结合授权后执行写入，且在检查点或回执不确定时停写并按操作 ID 可信回读……此处没有接通新许可，Agent/调度交接和 P03/P04 保持未验。」
- **旧宿主历史证据（非 v0.9 全项通过）**：`test/mac-album-task/README.md` 另一独立安装：输出写入后、写入回执提交前测试进程正常退出；新进程重开加密存档、模拟新会话与权限，先验证撤销恢复权限及旧 Lease 无权读取，再由 `RuntimeAccess` 与当次 `ReadPermit` 只读核对原操作摘要、无恢复写入；仅测试模式经 `deliver_result`/`NativeVault::read_result` 核对受保护内容与第二张封面，模拟撤权后拒绝再次交付。标记 `TEST_PROCESS_EXIT_AFTER_WRITE`、`READPERMIT_RECOVERY_AND_RESULT_PASS`、`NSH_B_SELECT_MENU_A_SINGLE_EXPORT_PASS`。文档明示为本机进程退出及合成授权测试，不是系统撤权、断电或跨端故障；正式相册写入保持关闭。
- **相关但不等于 P04**：`docs/MACOS_V09_M04_ALBUM_CONTROL.md`（`a9bb60e`）用共用调度器选相册候选，验证暂停/回执/恢复（`task.pause`、`task.pause.ack`、`task.resume`）与暂停期间 9 次未选中及直接 `execute` 全 Denied、清单独立 7 步、重开后显式继续并再确认导出 1 份；这是任务暂停/恢复，不是替换 scheduler。
- **未记录**：v0.9 调度器替换、迟到回执/重连、单写者、重发前核对的平台实窗；Mac+Android 联测未做。

### P05 替换记忆插件、迁移失败恢复、删除内容不复活
- **状态：本分支未记录 / 未验**。`docs/MACOS_V09_NATIVE_TASK_VIEW.md`：「P05 的完整 Mac 生命周期仍缺证据」；`PLUGIN_PROGRESS` 未列 P05 实现或记录。
- **平台实现 commit / 共用核心 / 构建 / Rust 测试 / 实窗**：均**未记录**（P05 专项）。
- **相关但不构成 P05**：`f397c3c`/`3fa36a9` 个人应用队列与本地模型、`b119575`/`61edd83`/`7264055` 个人应用签名包/AppView、`6d8991e` vault book、`f2d4396` mock_auth 等；文档明确共享 Rust 测试不代表 Mac 平台接入。
- **未验**：替换记忆插件、迁移失败恢复、删除内容不复活、真实用户数据。

### P06 语音期间替换交互插件，关页后从系统入口停止
- **状态：部分（隔离合成通过）**。`docs/MACOS_V09_P06_INTERACTION.md`（`390489a`，记录 `356eb1e`）；后续 `M04_VOICE`（`b545691`）替换其中「静音落到整场停止」一格为同会话静音+显式继续并保留其余；`M04_ALBUM_CONTROL`（`a9bb60e`）补已确认相册暂停。
- **共用核心**：正式相册 `6d8991e`、隔离相册 `9992965`；从本地对象 `1d0f984` 提取 `voice_service.rs`；旧交互 `84db04e`/`5c22d83`；`FileJournal`/`Journal` 契约；`M04_VOICE` 起固定共用语音 `34b46f6`，`c0b486e` 运行文件与固定版相同；`M04_ALBUM_CONTROL` 从 `023bf6d` 逐字取 `task.rs`/`checklist.rs`。
- **实窗**：驱动直接启动隔离 `PawkoTest.app`，真实 NSH/AppKit 控件。B 中 NSH 待确认任务、第二张封面；按「切换交互方式」依次读取 `synthetic-clear 已生效`→`等待收音与播报停止后生效 · synthetic-guided`→`等待播报停止后生效 · synthetic-guided`→`synthetic-guided 已生效`；切换请求立即隔离旧代，收音回执只解除收音等待，第二份播报回执落盘后新票激活；另验播报先回的顺序；部分回执重复被拒、最终回执重放过期、两资源序号进入共用停止记录；模拟撤权立即取消候选，旧请求/回调被拒，分两次确认停止后重新授予仍已停。退出交互页实际卸载 AppView、关闭主窗和伴随窗；从本应用 `NSStatusItem` 菜单派发动作，校验窗口隐藏、菜单项可用与处理结果：切换前/等待两份回执时/生效后 × 打断/静音/紧急停止九格（打断结束当前旧播报、收音可继续；静音整场停；急停 `emergency_stop`）。
- **重开/竞争**：新进程验证两代共 4 请求、2 监听重复，探测 4 旧片段；日志只增激活与两个新请求开始，收播片段各新增 0；检查点分别 3、5，无关相册头 2 且文件一致，待确认保留，输出零新增。两独立进程各导出 0、0。
- **标记**：`P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS`、`P06_CLOSED_VIEW_SYSTEM_MENU_PASS`、`P06_JOURNAL_REOPEN_DEDUP_PASS`、`P06_JOURNAL_TWO_PROCESS_RACE_PASS`、`NATIVE_P06_SWITCH_PASS`、`NATIVE_P06_REVOKE_PASS`、`NATIVE_P06_MENU_PASS`（9 格）、`NATIVE_P06_REVIEW_PASS`、`NATIVE_P06_REOPEN_PASS`、`NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0`。
- **构建/依赖检查**：Rust 1.98.1、NSH 0.11.1（`9b9260c`）；两包 arm64 临时 ad hoc 签名、3 文件、严格签名通过；锁定树 620/655 行；`otool -L` 33/34；警告 0；JVM 命中 0；正式包筛选 `pawko_nsh_test_interaction|interaction_fixture|voice_service|interactionControl|testInteraction`：`nm` 0、`strings` 0，隔离 162 行/20 行；正式构建副本 43 项逐文件与 pin 相同。
- **Rust 测试**：旧 P06 独立宿主 `test/mac-interaction/run.sh` 四项通过（固定 `84db04e`，2026-12-29）；`M04_VOICE` 定向 `voice_service::` 28 项通过（含 mute 10 项），旧静音路径 `mac_same_session_mute_probe` 保留为预期失败反例；`M04_ALBUM_CONTROL` 共用 `023bf6d` 171 项库测试全过（含 `d_scenarios::album_pause_fences_dispatch_until_executor_ack_and_user_resume`）。
- **模拟 vs 真实**：回执、设备、授权、身份、数据、文字片段来自程序/合成；未开麦、未播放、未测真实音频资源释放/听感/延迟。
- **真实 Mac 隔离应用**：是（`PawkoTest.app`，含真实 NSH/AppKit 控件、私有目录、持久领取日志、加密相册检查点、独立进程重开）；真实设备/录放未做；Mac+Android 未做。
- **失败/未验**：开发期 crate 根可见性、闭包签名、返回局部借用、缺状态库、驱动多写目录前缀等失败已修；关页为正常卸载/隐藏 + 正常退出重开，未模拟崩溃/强杀；当前接口缺可恢复独立静音与真实设备打断命令（M04_VOICE 已补同会话静音+显式继续）；真实麦克风、扬声器、系统授权与撤权、系统级后台独占、生产日志防回滚、双端未验；正式包锁定。

### P07 鉴权服务缺失/超时/拒绝/目录撤权
- **状态：部分（Mac 隔离相册鉴权子集）**。`docs/MACOS_V09_P07_EXPORT_AUTH.md`（`292ceef`，记录 `13688ab`，基线 `86979ad`）；仅记 Mac 隔离子集。
- **平台/共用**：复用 M02 B 封面控件、A 菜单、`album_entries_fixture.rs`、`test/mac-m03-restart.py`；新增 `PAWKO_M02_PHASE=auth` 独立安装。相册 `6d8991e`；共用 `f2d4396` 将 `mock_auth` 限于私有 `#[cfg(test)]`；Mac 外部宿主无法链接该单测模块，测试构建只从本地固定提交提取原始 `mock_auth.rs`，以测试宿主 `crate::policy` 别名绑定固定相册库并逐字节核对；正式包锁定。
- **实窗结果**（B 选第 2 张、切任务再返回、收 B 后 A 菜单逐次提交；计数仅本安装受限导出）：鉴权缺失/超时/拒绝 → 分别 `Missing`/`Timeout`/`Denied`，改为通过后相同请求均 `Replay`，累计 0；已绑票、鉴权前撤目录权限 → `Approved` 得 `Directory`，显式复权后原票 `Replay`，0；`Approved` 后暂存回调、撤目录权限 → 无关相册仍能预览/确认并推进至检查点 2，复权后原票 `Replay`、迟到回调失效，0；显式复权且新建票、A 再次确认 → 同一任务检查点 3→6，唯一密文回读封面第 2 张，1；同一菜单重复回调及直接重交票据 → 拒绝，版本和写入计数保持，外部重新枚举仅一个对应任务非空 `body/out_*`，1。
- **标记**：`NATIVE_P07_BLOCK Missing/Timeout/Denied/Directory/Pending replay=refused writes=0`；`NATIVE_P07_PASS late=refused peer=2 writes=0`；`NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2`。
- **构建/依赖**：干净重建通过，24 个隔离应用进程全退出 0（M03 13 + M02 5 + 服务 5 + 本安装 1）；两包 arm64 严格签名、各 3 文件；锁定树 620/655；`otool -L` 含头 34/35；警告 0；`nm` 筛选正式 0 行、测试 36 行；正式 `strings` 全量隔离标记 0 命中；JVM 0；结束后无残留进程。
- **Rust 测试**：无 P07 专项单测数量记录；通过隔离实窗与磁盘/子进程断言。
- **模拟 vs 真实**：`MockAuth.challenge` 响应、回调时机、合成目录 `Policy.revoke/grant`、身份均为输入；迟到回调同进程显式延后；未验真实语音及其他语音命令、系统目录授权、正式鉴权、跨重启防重放、实际模型与个人数据；跳过系统面板。
- **真实 Mac 隔离应用**：是；真实设备/录放未做；Mac+Android 未做。

### P08 手机调用 Mac 专用导出插件、断开/恢复、拒绝必需文件
- **状态：部分**。Mac 侧记录为**隔离接收端**（`docs/MACOS_V09_P08_RECEIVER.md`）与**隔离确认窗口**（`docs/MACOS_V09_P08_WINDOW.md`，含拒绝回执专用入口 `--refusal`）；新版双端为**只读核对固定记录**（Android `df86963` + Mac `54446f4` 共用 `fef753b`），Mac 本分支未重跑该轮；真实配对、系统身份、权限、目录同意、受保护密钥、防回滚与网络故障未验。PLUGIN_PROGRESS 仍写「P08 在此 Mac 分支仍未整项证明」「P04/P08 尚待 Android 协调的隔离联测」。
- **平台/共用**：接收端沿用 `ef2b42a4f4fecb4daded63b4cf3ea54eedb59344` 的独立调试 example（`--features experimental-p08-fixture --example p08-isolated`；源码 `shared/album/src/vault/p08/isolated.rs`、`p08.rs`、`tests/p08_host.py`、`docs/evidence/p08-phone-restart/README.md`）；Mac 固定 `54446f4d7a37e1c2ab8a7a6809112167c8b8c992`（短 `54446f4`）与 Android `df86963` 共用 `fef753bf31a8c7f1991a2ff43215d4f4de7d36e2`；原轮 Mac `714a4bd` 用 `fbd0e943defa216902f3ce5cce528ebc4b3806b8` 与内置 NSH 任务详情宿主 `9d3d1fc3ea11a8f179df3e1828b4b545610c351d`。`tools/build-mac-p08-window.sh`、`test/mac-p08-window/check.py`、`tools/verify-mac-p08.py`。
- **Mac 本机接收端实测**：原生 arm64、稳定 rustc 1.99.1、私有 target、空白白名单环境、离线锁定构建成功；`otool` 仅 `libiconv` 和 `libSystem`。自有 0700 空安装单测写完 LF 保持 stdin 打开，错误安装号退出 2 且 stdout 空，有效查询及重开再次查询均退出 0 返回 `unknown`、`write_calls=0`，输出文件数始终 0。首次手拼请求把 `query` 键误写为 `operation` 退出 2，改按固定源 `query_bytes` 复验通过。未重跑手机收发、批准或导出；成功导出与封面断言为共用代码核对。
- **Mac 隔离确认窗口（`714a4bd` 原轮四组新安装，同机两个合成进程角色，真实 NSH 审核页 + Swift 窗口）**：拒绝：关闭和仅看零导出，拒绝后重复审批仍 denied，导出 0；批准：写入 1，重复当前票进窗拒绝，重开受权核对两次、封面 2、新增导出 0；写后丢回执：退出 73、stdout 空、导出 1、核对两次无补写；窗口打开后换 Agent：原票 NSH 点击被共用层拒绝、旧票预检拒绝、直接旧票退出 2 无输出，新票实窗批准并失回执、导出 1、回查封面 2。`READY` 后约 0.5 秒由应用内 `accessibilityPerformPress` 驱动，非真人点击。
- **`54446f4` `--refusal` 五组实窗（空 0700 目录完整重建，严格签名及两产物依赖检查成功）**：`reject` 1/2/2 关窗 pending 再按拒绝，手机复核及重开 rejected，导出 0；`handoff-reject` 3/4/2 切换时旧窗拒绝动作失效，新窗先关后拒绝，导出 0；`approve` 1/2/2 当前票批准一次、重试拒绝、只核对结果，导出 1；`approve-loss` 1/2/2 写后退出 73、只核对结果，导出 1；`handoff` 3/4/2 旧窗批准失效、新票批准丢回执、核对结果，导出 1。
- **新版双端固定记录（只读核对，Mac 未重跑）**：按 Android `docs/ANDROID_P08_DECISIONS.md`、`.pair.txt`、`.role.txt` 复核七组：`deny` 手机本地拒绝、未发送素材/未建立提交、Mac 接收与导出 0；`direct` 代次 2 Mac 明确拒绝，随后批准仍阻止，手机仅核对后显示已核实拒绝、重开仍拒绝零重传，1 次查询、导出 0；`mac-withheld-v2` 决定丢失，裸状态/另一任务决定/截短数据保持待核实，正确查询恢复终态、第二次重开零传送，4 次查询+1 负例、导出 0；`mac-close` 关窗无决定，原审批仍可用，手机重开仍 unknown，2 次查询、导出 0；`stale` 旧代次 2 先拒绝后未受理换手，回查仍旧决定，手机以过期代次拒绝并退出 2，2 次查询+1 零素材换手、导出 0；`switch` 新代次 4（检查点 3/修订 4），过期批准与拒绝均退出 2，新票明确拒绝，1 次查询+1 零素材换手、导出 0；`approve-loss` 写一次、退出 73、stdout 空，检查点 1→5→7、导出 0→1→1，手机核对唯一结果摘要/封面 2/同一导出。汇总：11 次原操作查询、1199 字节查询正文、允许组首次共 138 字节素材、两次换手请求零素材；Android 为 API 35 arm64 模拟器官方 NSH 实窗经系统注入触摸，Mac 为真实 NSH 审核窗口程序触发控件，本机 ADB 私管信箱与进程标准流中继，授权/素材/配对均合成；**不是真机或系统授权验收**，Mac 当前提交重跑双端待统筹。旧轮 Android `af6b25a` + Mac `714a4bd` + 共用 `fbd0e94` 亦只读核对。
- **模拟 vs 真实**：授权、素材、配对、审批、故障输入均合成；程序触发 NSH 控件，真人未点击；Mac 同机原生夹具、本机测试权限、两张固定合成图。真实 Android 联测、真机、系统凭据、外部存储授权、可靠密钥、防回滚、正式发布未验；正式导出、传账、动态包加载关闭。
- **失败/边界**：首次手拼 query 键写错；本机两阶段首次脚本末段引号错误后修复；`query` 的 `write_calls` 仅当次导出调用数，协议无历史累计写入审计计数；即使已核实，probe 也会 `rebind_view` 并 checkpoint，首次恢复可能更新核对状态（导出零补写，以控制器审批及查询完整记录核对次数）。

### P09 升级新增网络权限、拒绝保留旧版/停用、卸载重装
- **状态：部分（Mac 隔离子集）**。`docs/MACOS_V09_P09_ALBUM_UPGRADE.md`（`c1b122a`，记录 `e1ccb9b`，基于 `13688ab`）；未验外部插件包安装卸载、平台真实同意与联网、真实用户数据、内置版二进制迁移、跨设备交接、系统选择面板；正式包继续锁定。
- **共用/构建接缝**：正式构建固定 `6d8991e`；测试构建从 `9992965` 导出测试专用相册库；核对 `c726f1f` 升级用例、`543df7d` 范围记录与 `9992965` 旧窗口记录；隔离构建副本只解除 `services.rs` 3 处和 `render.rs` 1 处候选编译条件，并在 `supervisor.rs` 追加固定内置候选桥 `mac/nsh-host/upgrade_bridge.rs`；逐文件对照两个 Git 归档：正式相册副本差异 0，测试副本仅这 3 个文件不同；P07 固定模拟鉴权文件与原对象一致。
- **实窗（三个独立 `PawkoTest.app` 进程，真实 AppKit 菜单与 NSH 控件；A 菜单项为隔离测试临时插入并校验标题）**：`upgrade`（B 选第 2 张、切任务返回；隐藏 B 后 A 拒绝联网扩权、停用并注销、重装原版、模拟同意后停旧、注入初始化失败；目标检查点 3/无关任务 2/新增导出 0；拒绝后原版仍能渲染、候选初始化 0 次、联网许可缺失；停用时移交结束并等待子进程，注销后解析失败；重装同一声明重复注册被拒、解析仅一个服务；复用监听编号 9 各代先验证无残留再注册一次；停旧前有效票在停旧/重装/候选失败后均不能派发）；`rollback`（新进程读故障与待确认草稿，手动选回 1.0.0；恢复后再切任务，B 核对封面，A 用新票确认，真实密文写入并读回后注入回执丢失；7/2/1；模拟授予新增联网范围后共用预检仍要求先停旧；初始化函数先从磁盘检查已落阻断，再以两张夹具图执行共用候选渲染与原图摘要检查后注入明确失败；磁盘保留 `RestartFailed`，自动启动原版被拒；新进程在确认停止前及只确认停止未显式启用时都无法启动；撤回模拟联网权、手动回退仅启用 1.0.0，旧预览不能确认；进度 2、第二张封面、原照片顺序、合成草稿、待确认且无回执保留；界面显示结果未知、只可核对，重复确认被拒）；`reconcile`（新进程读原操作和摘要，拒绝重发；经独立模拟核对权核实已存在结果，重复核对不再交付写入；B 历史页单独获准读回并检查封面；9/2/0；核对探针写入调用 0；结果交付另验无权拒绝，获准后检查封面标签、两图各一次、第二张在前与首图数据相符）。
- **标记**：`NATIVE_P09_CHOICE` 四条；`NATIVE_P09_REINSTALL old=refused callbacks=0 fresh=1 duplicate=refused writes=0`；`NATIVE_P09_FAILURE old=refused stopped=1 init=1 persistent=1 auto=0 writes=0`；`NATIVE_P09_REVIEW explicit=1 cover=2 progress=2 draft=verified pending=1 writes=0`；`NATIVE_P09_UNKNOWN submitted=1 receipt=0 repeat=denied writes=1`；`NATIVE_P09_QUERY reissue=denied reconcile=verified repeat=denied writes=0`；`NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2`。
- **构建/依赖**：本轮 `tools/test-mac-native.sh` 退出 0，27 个应用进程全退出 0（M03 13 + M02 9 + 服务 5）；两包 arm64 临时签名、各 3 文件、严格签名通过；锁定树 620/655 行；`otool -L` 含头 34/35；干净重建警告 0；符号筛选正式 0 行、测试 33 行；正式包测试标记与候选摘要字符串 0 命中，隔离包检出选择/回退/拟升级/初始化失败/候选摘要标记；JVM 0；离线缓存预检缺 18 项，用已有固定缓存副本补齐。
- **Rust 测试**：无 P09 专项单测数量记录；实窗 + `test/mac-m03-restart.py` 独立驱动核对私有目录仅新增唯一对应任务非空 `body/out_*`、前后文件集合、inode、纳秒 mtime、密文字节相同，无关任务文件三阶段一致。
- **模拟 vs 真实**：注销/重装是隔离内置注册表移除与重新登记；联网授权、用户选择、进程存活标记、初始化失败与回执丢失均合成输入；任务文件、状态原子存储、渲染、真实加密导出与跨进程回读在本机完成；测试状态文件与锚点未提供生产级防回滚；此次候选没有成功上线，未知结果来自回退后的 1.0.0；未访问真实网络和系统权限。
- **失败/未验**：开发期首次历史页回读未先选中首页任务卡在第 6 步（已沿用 M02 第 5 步）；结果未知的首次 UI 断言从内存任务判断提交失败，改为核实会话阻断和已落盘 `Submitted`；核对路径首次编译快照借用冲突已修；调试命令漏传工具链路径/`rust-objcopy` 缺动态库告警。未验见状态行。

### P10 初始化失败/插件崩溃/重启再失败，无关任务继续，恢复并关闭故障项
- **状态：部分（Mac 隔离测试包内 P10 场景）**。`docs/MACOS_V09_P10_FAULT_ISOLATION.md`（`3724e45`，记录 `86979ad`，基于 `42d1168`）；共用相册 `6d8991e` 固定归档。声明、授权、远端/无关任务数据、个人数据与故障注入条件均为合成或受控输入。
- **共用契约**：`supervisor::{AlbumSupervisor, IsolationStore, IsolationState, Fault, InitOutcome, Recovery}`（持久隔离、故障项、阻断、`acknowledge_stopped`、`enable`、`begin_disable`、`start`、`poll_and_recover`）；`handoff::{Lease, Write, Error}`；`services::{AlbumRuntime, AlbumTicket}` 与 `policy::Policy`；`render` 两个内置布局（`画册` `<figcaption>` / `紧凑` `<small>`）。
- **实窗（三个独立进程，同一隔离 `TMPDIR`）**：`fault-crash`（初始化 `pawko-service-p10/`、`personal.json`、`peer.json`；`p10-task`/`p10-peer` 均授权；`AlbumSupervisor::new` 接管真实本机子进程 `/bin/sh` 等待标志后 `printf 73` 并 `exit 73`；`AlbumRuntime` 激活 `画册` 票据、注册监听 77 并成功派发 1 次回调；`Lease` 提交 `export`（43 位摘要）进入 `Submitted` 落盘；无关 `p10-peer` 实例激活并渲染。`fault-crash-child` 写标志 → `fault-poll`：`try_wait` 发现真实退出 73，初始化 `画册` `InitOutcome::Failed` → 隔离为 `RestartFailed`，回退初始化 `紧凑` `InitOutcome::Ready(Some(/bin/sleep 30))` → `Recovery::Recovered("紧凑")`，`selected` 仍 `画册`；旧 `AlbumTicket` `current=false`/`render` 拒绝/`dispatch` 拒绝且回调仍 1 次；重复 `submit` 返回 `Pending`、`write` 仍 `Submitted`；无关实例与 `peer.json` 正常。`fault-disable-compact`：`begin_disable("紧凑")` 先置阻断并记 `DisabledByUser`，kill+wait 回收真实子进程，再 `acknowledge_stopped`，生效无）。`fault-recover`（`AlbumSupervisor::restore` 读 `state.json`，`needs_check=true` 使 `blocked=true`，保留 `画册：RestartFailed`/`紧凑：DisabledByUser`，主作用域未授权；`Lease` 恢复换手旧票 `Stale`、新票 `Pending`、写仍 `Submitted`；未确认旧进程停止时按「关闭故障项 画册」被拒；门禁：`fault-start` 未确认 → `Blocked`（需确认旧进程已停止）→ 按确认解除 → `fault-start` 仍隔离 → `Blocked`（需显式启用）→ 按关闭故障项仅剩 `紧凑` → `fault-start` 未授权 → `Blocked`（需授权，`blocked=true` 持久化）→ 再确认解除；`fault-grant` 显式授权并激活新票据/监听/回调 1 次；`fault-start-fail` 初始化 `Failed` → `Blocked`、`画册` 再次 `RestartFailed`、无回退（`紧凑` 未启动、生效无、阻塞否、门禁隔离中（无回退）），启动 2 回退 1；关闭故障项后按「启动 画册」→ `Ready(Some(崩溃子进程 2))` → `Recovered("画册")`，新票据激活后旧票据 `current`/`render`/`dispatch` 均拒绝，观测受监管本机进程，恢复状态「已恢复到 画册 · 启动：3 回退：1」；再写标志使恢复后子进程再次 73 退出 → `fault-poll` 仅尝试 `画册`（`紧凑` 已用户停用隔离被跳过），再次 `RestartFailed` 返回 `Blocked`，阻塞是、生效无、尝试画册、恢复状态已阻断（无回退）、最近退出 73，旧票据/旧回调保持拒绝，个人数据完整）。`fault-restart`（读上次失败 `state.json`：`画册：重启失败（已隔离）`、`紧凑：用户停用（已隔离）`、阻塞是、门禁需确认旧进程已停止、生效无、重开 2、启动 3 回退 1；旧任务票据再次 `Stale`、新票据 `Pending` 不重派；确认旧进程停止前 `fault-start` `Blocked`，确认后仍因隔离阻断（需显式启用）不启动不回退）。
- **持久状态核对**：最终 `state.json` `faults: {画册: RestartFailed, 紧凑: DisabledByUser}`、`blocked: false`、`revision: 18`；`meta.json` `crash_seq: 2, exit: 73, fallbacks: 1, restores: 2, spawns: 3, starts: 3, stops: 1`；`crash-1.txt`/`crash-2.txt` 均 73；`personal.json` 与 `peer.json` 三进程前后 inode、mtime、字节一致；`pawko-service-p10/` 与视图目录 0700、状态/租约/个人数据 0600。
- **标记**：`NATIVE_P10_CRASH_PASS`、`NATIVE_P10_DISABLE_PASS`、`NATIVE_P10_REOPEN_PASS`、`NATIVE_P10_RECOVER_PASS`、`NATIVE_P10_RESTART_PASS`；`NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged`。
- **构建/依赖**：本轮 `test.8cz26gIw`（2026-12-30）退出 0；23 个子进程全退出 0（M03 13 + M02 5 + 服务 5）；两包 arm64 严格本地签名、各 3 文件；锁定树 620/655 行；`otool -L` 含头 34/35；警告 0；正式包 `pawko_services_*` 0、`pawko_test_album_entries` 0，`NATIVE_P10_`/`fault-setup`/`fault-restore`/`fault-start-fail`/`pawko-service-p10`/`p10-task`/`故障隔离与恢复` 扫描 0 命中；隔离包 `pawko_services_*` 7 个（`nm` 含内部符号共 23 行）；无 Java/JNI/JVM；`desktop/state.rs` 2/2；进程采样：`read` 9 轮 none、`observe` 29 轮 sleep、`fault-crash` 14 轮 `<defunct>,bash,sh,sleep`、`fault-recover` 33 轮、`fault-restart` 13 轮 none；结束无残留 `pawko-service-p10`/`crash-*.flag`/`/bin/sleep 30`。
- **失败/修正**：首次全量运行 `fault-recover` 页面切换超时（`poll()` 顶部先要求 `servicesContainer` 非空且视图已见，切首页后视图被销毁），把页面切换移到该守卫前，重跑 `test.rWmqulhy` 通过；`field peer_scope is never read` 警告已移除；离线缓存只有 `aes 0.9.3`/`inout 0.2.5`，合入已有 `aes-0.9.4`/`inout-0.2.6` 后离线成功。
- **模拟 vs 真实**：子进程是测试宿主的 `/bin/sh` 脚本与回退 `/bin/sleep 30`，不是真实内置服务进程或内存故障信号；未接系统服务管理器、真实健康检查协议或进程组清理；`state.json`/租约/个人数据为隔离 `TMPDIR` 私有文件原子写，非认证加密存储或独立防回滚锚点，未验断电/写入不确定恢复；`Policy` 授予/撤销/恢复由测试操作触发，三个 NSH 按钮由应用内无障碍动作按下，非真人；`personal.json`/`peer.json` 合成；未接真实用户数据、真实无关任务或第三方服务；第三方安装与正式动态加载关闭；正式 `Pawko.app` 仅构建/签名/静态检查未启动。

## 3. 其他原始项（D/A/V/M/N/B）在分支文档中的记录

| 项 | 分支文档中的状态 | 提交/共用核心 | 环境 | 缺口 | 文档路径 |
|---|---|---|---|---|---|
| D01–D08 | **历史 v0.3 全通过**（8/8）；不属 v0.9；v0.9 仅 D04 有组合复测 | 首版产品代码 `2469a36`、原测试基线 `4e42447`（历史）；v0.9 D04：`a9bb60e`/`d6cc487` + 共用 `023bf6d`（171 项库测试）、`34b46f6` | 历史：JVM 两端、甲乙临时档案、编号测试图/旅行清单、模拟或局部；v0.9 D04：隔离 `PawkoTest.app` 合成 | 历史非真机；v0.9 只证静音/继续收音期间相册零导出、相册暂停回执后清单 7 步、重开显式继续并再确认导出 1；D01–D03/D05–D08 在 v0.9 未重跑/未记录 | `docs/ACCEPTANCE.md`、`docs/evidence/regression.txt`、`docs/MACOS_V07_ACCEPTANCE.md`、`docs/MACOS_V09_M04_ALBUM_CONTROL.md`、`docs/MACOS_V09_M04_VOICE.md`、`docs/MACOS_V09_PLUGIN_PROGRESS.md` |
| A01–A13 | **历史 v0.3 现场表**：双真机通过 A01/A02/A05/A07/A08/A13（限子项）；双真机部分 A03/A04/A06/A09/A11/A12；双真机未测 A10；真实公网托管 A10/A11/A12 未测；JVM/AVD 各格见原文 | 历史首版代码 `2469a36`；不属 v0.9 共享核心 | 2026-12-27/28；Redmi K30 5G（Android 15/API 35）真机 + Mac、隔离 AVD、JVM 模拟、MiniCPM-o 4.5 本机模型（仅合成音频） | 非 v0.9；v0.9 Mac 分支未重跑；真人完整播报/插话、断外网、蜂窝、真实公网托管未通过 | `docs/ACCEPTANCE.md`、`docs/FIELD.md`（执行单，非结果）、`docs/evidence/lan-20261227.txt`、`docs/evidence/field-20261227.txt`、`docs/evidence/lan-voice-20261227.txt` |
| V01–V08 | **未记录**（仅 V04 被引用为「静音后恢复收音」组合验证，隔离合成） | V04：`a9bb60e`/`d6cc487`、`b545691`/`64da040`、共用 `34b46f6`/`023bf6d` | 隔离 `PawkoTest.app`，合成语音与回执 | V01–V03/V05–V08 本分支未记录；V04 仅隔离合成，真实录放/设备未验 | `docs/MACOS_V09_M04_ALBUM_CONTROL.md`、`docs/MACOS_V09_M04_VOICE.md`、`docs/MACOS_V09_PLUGIN_PROGRESS.md` |
| M01 | 部分：隔离包从只读发现清单列多任务、逐任务绑定只读元数据/原子快照、收起重开；正式缺可信解锁和认证发现源 | `c900e8b`（含 `b463365`/`25b991d`/`b82dbb0`/`f7911e7`），共用 `6d8991e` | 隔离 `PawkoTest.app`，合成清单/授权/存储，程序驱动 | 正式业务名称/暂停继续操作未接；真实素材/系统授权未验 | `docs/MACOS_V09_NATIVE_TASK_VIEW.md`（E 节） |
| M02 | 部分：B 选第二张、收 B 后 A 确认、唯一密文回读、撤权/重复/旧动作 0 导出；独立相册宿主 `ac09ea9` 另验崩溃窗口恢复 | `c900e8b`、`b82dbb0`、`f7911e7`、`714a4bd`、`2807f82`；共用 `6d8991e` | 隔离 `PawkoTest.app`，合成 PNG 与内部加密产物 | 系统选图/真实照片/受保护目录/外部另存未验；正式锁定 | `docs/MACOS_V09_NATIVE_TASK_VIEW.md` |
| M03 | 隔离回归通过/部分：主对话拆两项、原话回查、B/C 三份草稿/选中项/迟到转写归属跨进程恢复；旧回调/换人/锁定/撤权拒绝 | `55de4b0` 基线 → `9d3d1fc` → `2807f82`；共用 `be0a777`、`6d8991e` | 隔离 `PawkoTest.app`，合成文本、模拟授权/转写、NativeVault 加密快照与测试锚点 | 真人语音归属、真实麦克风/模型/系统授权/双端未验；M03 滚动区取字失败对照保留 | `docs/MACOS_V09_M03_CHAT.md`、`docs/MACOS_V09_M03_RESTART.md`、`docs/MACOS_V09_NATIVE_TASK_VIEW.md` |
| M04 | 隔离合成部分通过：收 B/关交互页后从 A 或 C 静音和显式继续，切换前/中/后保留原会话与未发草稿，结束后重开无自动收播；已确认相册暂停后 9 次调度/直接执行受阻，清单 7 步，重开显式恢复并再确认导出 1 份 | `b545691`/`64da040`、`a9bb60e`/`d6cc487`；共用 `34b46f6`、`c0b486e`、`023bf6d`、`6d8991e`/`9992965` | 隔离 `PawkoTest.app`，合成音频/回执/授权/锚点 | 真实设备、切应用、资源释放、正式后台任务执行未验；正式 A 无会话控制 | `docs/MACOS_V09_M04_VOICE.md`、`docs/MACOS_V09_M04_ALBUM_CONTROL.md`、`docs/MACOS_V09_NATIVE_TASK_VIEW.md` |
| M05 | 隔离合成部分通过：播报中插话先停旧播报、访谈继续写第 2 段；指定暂停后 A/B/C 等匹配回执才显示已暂停，错任务/旧回执仍暂停中，晚到第 3 段被拒；同一相册导出 1 次，离线地图 7→56 字节 | `984f03d`/`28f824f`；共用 `34b46f6`、`6d8991e`/`9992965` | 隔离 `PawkoTest.app`，合成收播/固定短句/模拟执行回执/本机地图 | 真实收播、访谈执行端、已配对 Android 下载、真人插话未验；正式访谈执行器未接（P03 缺口保留） | `docs/MACOS_V09_M05_INTERVIEW.md`、`docs/MACOS_V09_NATIVE_TASK_VIEW.md` |
| M06 | 部分：C 可收起、A 再开同一实例、C 原生按钮返回 B 并保留上下文/草稿；B/C 交叉编辑发送 | `2807f82`（R 轮）；`6d8991e` | 隔离 `PawkoTest.app`，合成文本/通知，程序驱动 | 未与其他应用并排/切桌面/全屏；焦点、遮挡、跨空间返回、真实语音状态、屏幕授权未验 | `docs/MACOS_V09_NATIVE_TASK_VIEW.md`、`docs/MACOS_V09_M03_RESTART.md` |
| N01–N07 | **未记录** | — | — | — | — |
| N08 | 隔离 AppView 通过（三进程同一候选 v1/v2，标题/输入继承、Equal weights 8/8/8、重开回读一致、SQLite 写计数 0,1,2,3,3）；上游模型结构手写转译，未重新推理 | 本地固定 `8fbe619d3108151d3fc119102bb8379cc75bfb9c`；个人应用 `2cc404c` 系列；宿主 `7264055`/`61edd83`/`b119575` | 隔离 Mac 桌面、临时安装、App Sandbox、程序化 AppKit 控件、合成同意/账户/任务作用域 | 无真机/跨端/系统级身份/可信防回滚/生产安装；`DIRECT_PACKAGE_TEST` 与 `VERSION_FENCE_APPVIEW` 为同进程或 `Bundle::source`，非原包直接加载 | `docs/MACOS_V09_N08_APPVIEW.md`、`docs/MACOS_V09_DIRECT_PACKAGE_TEST.md`、`docs/MACOS_V09_VERSION_FENCE_APPVIEW.md`、`docs/MACOS_V09_SIGNED_SPLIT_APPVIEW.md`、`docs/MACOS_V09_NATIVE_SESSION_EVIDENCE.md` |
| B01–B07 | **未记录**（HEAD docs 全量 grep 无 B01–B07 编号；`docs/BUILTINS.md` 仅述 `make test CASE=D06` 与 `make scoped` 换插件限制，不构成 B 项验收） | — | — | — | — |

补充：v0.9 前序版本记录仍保留于 `docs/MACOS_V07_ACCEPTANCE.md`（v0.7，Java Engine，基线 `2060c2d`，M01–M06 均部分）、`docs/MACOS_NSH_V08_ACCEPTANCE.md`（v0.8 隔离，M01–M06 表：M02/M03 隔离模拟通过、M04/M05/M06 未测真实录放/双端）、`docs/MACOS_V08_DESKTOP_PROGRESS.md`（旧版历史对照，旧宿主命令已停用）。

## 4. 已检查文档清单（均为 HEAD 版本，1 行范围）

- `docs/MACOS_V09_NATIVE_TASK_VIEW.md`：v0.9 M01–M06 总索引、E 节 `c900e8b` 多任务发现/原子快照/同一相册三入口、R 节 `2807f82` 三入口基线、P01/P02/P07/P10/P06/P09/P08 汇总与未验项。
- `docs/MACOS_V09_SERVICES_CATALOG.md`：P01 服务清单/观测与 P02 依赖组合隔离实窗、计数、构建检查、失败与未验。
- `docs/MACOS_V09_P10_FAULT_ISOLATION.md`：P10 三进程故障隔离/恢复门禁/再失败/持久状态/进程采样/未验。
- `docs/MACOS_V09_P07_EXPORT_AUTH.md`：P07 模拟鉴权缺失/超时/拒绝/目录撤权/迟到回调与唯一导出、两包核对、边界。
- `docs/MACOS_V09_P09_ALBUM_UPGRADE.md`：P09 三进程升级/拒绝联网/停用注销重装/初始化失败/手动回退/只核对、版本接缝、未验。
- `docs/MACOS_V09_P06_INTERACTION.md`：P06 内置交互切换、双资源分步回执、关页系统菜单九格、撤权/重开/两进程竞争、构建与边界。
- `docs/MACOS_V09_M04_VOICE.md`：M04 同会话静音与显式继续（替换 P06 静音格）、取消四格、三入口同步、共用语音 28 项测试与未验。
- `docs/MACOS_V09_M04_ALBUM_CONTROL.md`：LIVE-06/M04/V04/D04 组合、相册暂停/回执/恢复与 9 次阻断、清单 7 步、共用 `023bf6d` 171 项测试、旧契约失败探针。
- `docs/MACOS_V09_M05_INTERVIEW.md`：M05 插话后仅暂停访谈转写、三入口读数、相册导出 1 次、离线地图 56 字节、失败对照与未验。
- `docs/MACOS_V09_P08_RECEIVER.md`：P08 Mac 隔离接收端（`ef2b42a` example）离线重建、独立核对脚本、本机单测与边界。
- `docs/MACOS_V09_P08_WINDOW.md`：P08 隔离确认窗口、`--refusal` 拒绝回执入口、`54446f4` 五组实窗、Android `df86963` 双端固定记录只读核对、`714a4bd` 四组。
- `docs/MACOS_V09_PLUGIN_PROGRESS.md`：v0.9 方案 C 分项总览、历史对照、旧相册导出器快照、原生宿主迁移、P01–P10 状态汇总。
- `docs/MACOS_V09_M03_CHAT.md`：M03 主子对话隔离回归、对话权限、失败对照与边界。
- `docs/MACOS_V09_M03_RESTART.md`：M03 跨进程恢复（create/拒绝/reopen/rollback/verify）、NativeVault 加密快照与测试锚点、未验。
- `docs/MACOS_V09_N08_APPVIEW.md`：N08 同一候选三进程 AppView 复测、包/根摘要、权重/金额/写计数、隔离与未验。
- `docs/MACOS_V09_DIRECT_PACKAGE_TEST.md`：`b119575` 原包路径隔离验证（`Bundle::from_package`）、同进程 v1→v2、篡改/过期拒绝、边界。
- `docs/MACOS_V09_VERSION_FENCE_APPVIEW.md`：`61edd83` AppView 分账版本隔离对照（`Bundle::source`、同进程先后两视图、在途撤权）。
- `docs/MACOS_V09_SIGNED_SPLIT_APPVIEW.md`：隔离签名分账页 AppView、`Bundle::source`、过期/重签、`5dfe8ed`/`04271ff` 共享层非 Mac 通过说明。
- `docs/MACOS_V09_NATIVE_SESSION_EVIDENCE.md`：`b651f1c` 会话拒绝对照（`ebd10a5` 3 项测试）、`9297ff7` `pawko_album_render_fds` 拒绝、平台证据缺口。
- `docs/MACOS_V09_PANEL_SANDBOX_DIAGNOSTICS.md`：`bb55332` 最小沙箱/选图面板诊断、路径别名与警告、手动探针未运行、`c38b0a8` 服务状态未接。
- `docs/MACOS_V09_PHOTO_PICKER_EVIDENCE.md`：选图面板打开/取消、迟到回调模拟、未读取所选 URL、自动确认失败对照、`b747540`/`81260eb`/`cb13a5e` 未接说明。
- `docs/MACOS_NSH_V08_ACCEPTANCE.md`：v0.8 NSH 隔离验收（JDK 17/Swift/Rust、M01–M06 表、动态包预检/信任库、正式动态加载关闭）。
- `docs/MACOS_V07_ACCEPTANCE.md`：v0.7 独立验收（基线 `2060c2d`，Java Engine，M01–M06 部分、旧命令与失败/缺口）。
- `docs/ACCEPTANCE.md`：v0.3 历史验收（2026-12-27/28，D01–D08 8/8、A01–A13 双真机/AVD/JVM/公网表、Redmi 真机与 MiniCPM-o 4.5、证据文件索引）。
- `docs/MACOS_V08_DESKTOP_PROGRESS.md`：v0.8 旧宿主历史对照（旧引擎/模拟控制、旧命令已停用）。
- `test/mac-album-task/README.md`：P03/P04 旧宿主隔离测试（固定 `8b7dc22`，Agent 切换/三段访谈/写后退出/ReadPermit 恢复、明确非 P03 全项通过）。
- `test/mac-interaction/README.md`：P06 旧交互隔离验证（固定 `84db04e`，切换/关页菜单/日志重开去重/两进程竞争、合成夹具）。
- `test/mac-core-contract/README.md`：`f2d4396` 5 项共用测试在 macOS 复跑，及 Mac 集成边界（非平台验收）。
- `docs/BUILTINS.md`、`docs/FIELD.md`、`docs/ALBUM_HANDOFF_REVIEW.md`、`docs/MACOS_CROSS_UI_TEST.md`、`docs/MACOS_LOGIN_READINESS.md`、`docs/MACOS_PERSONAL_HOST_TEST.md`：仅 grep 命中/引用，未逐行阅读（分别涉及内置测试入口、A01–A13 现场执行单、旧相册交接、旧 NSH 交叉测试、旧登录就绪、个人应用宿主回归）。
- `docs/evidence/*.txt`（17 个：`android-avd.txt`、`clients-voice.txt`、`clients.txt`、`field-20261227.txt`、`journey.txt`、`lan-20261227.txt`、`lan-voice-20261227.txt`、`mac-ui.txt`、`model.txt`、`network.txt`、`regression.txt`、`scoped.txt`、`sources.sha256`、`voice-history.txt`、`voice-live-20261227.txt`、`window-field-20261227.txt`、`window.txt`）：均属 v0.3 历史证据（2026-12-27/28），V09 文档未引用（P08_RECEIVER 引用的是共用提交 `ef2b42a` 内 `docs/evidence/p08-phone-restart/README.md`，不在本分支 HEAD 路径）；仅核对存在与引用关系，未逐文件全文阅读。

---

**采集说明**：以上状态均为文档原文口径，未做升级；「未记录」表示该维度在 HEAD 分支文档中无对应陈述。采集过程只读，未运行构建或测试，未修改被检查工作树。
