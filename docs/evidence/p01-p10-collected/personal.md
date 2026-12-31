# 个人分支（gouzil/pawko-personal-nsh-v08）P01–P10 / N01–N08 验收证据采集

采集时间：2026-12-30（Asia/Shanghai）。只读核对 worktree `/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08`（git worktree，主仓 `/Users/gouzi/Documents/git/pawko`），未修改该 worktree（仅原有未跟踪 `personal/__pycache__/`）。本文件是 v0.9 验收聚合的个人分支侧输入；“部分/通过”均按原文档口径照录，不代表 PRD 整项通过，也不把不同轮次、安装或模拟结果拼成端到端成功。

## 1. 分支、HEAD、共用核心版本与环境

| 项 | 值 |
| --- | --- |
| 分支 | `gouzil/pawko-personal-nsh-v08` |
| HEAD | 聚合时实际 HEAD `80b25f616628fd998999f9e477cf4680b5dd58d5`，2026-12-30 22:57:12 +0800，`Reconcile six offline skips and verify ordinary draft host deliveries in both test modes`；采集初读基线为父提交 `10cb3336344d781b3de76673bfae4dda5d1d01f0`（21:16:38，`Bind isolated draft previews to host-selected requests and recorded build outputs`） |
| HEAD 提交链（里程碑） | `9e709d9` 验收索引基线 → `f415d32` → `f0ff842` → `4daa1f6` → `76730a8` → `40aca4b` → `10cb333` → `80b25f6`；另有 `9cc459b` 当前逐项更新（2026-12-30） |
| 工作区状态 | 聚合时仅原有未跟踪 `personal/__pycache__/` 与并行任务新增 `personal/evidence/task-3fe00792d15f/`；本采集未修改工作区 |
| 分支内文档 | `docs/NSH_V08_EVIDENCE.md`（1380 行，标题“NSH v0.8 personal apps: independent evidence, 2026-12-28”，自述 in-progress record, not acceptance）、`docs/ACCEPTANCE.md`（v0.3 验收记录）、`docs/MACOS_V07_ACCEPTANCE.md`（未完成）、`docs/FIELD.md`、`docs/RELEASE.md`、`docs/BUILTINS.md`、`docs/NETWORK.md`、`docs/evidence/*`、`personal/LINK_CONSENT_BOUNDARY.md`、`personal/evidence/**` |
| 分支定位 | 个人侧实验/证据分支；文档反复声明：正式动态加载、跨端个人输入、自动同步、推送、合并和发布均关闭；`personal/` 尚未接入正式宿主 |
| 工具链/环境 | macOS 27.3 (26C62) arm64；rustc 1.99.1 (58cf8f9c3 2026-10-13)；官方 `longbridge/nsh` v0.11.1（`nsh 0.11.1 (9b9260c)`，源码提交 `9b9260cd8ce04e797729e424c6188f79715bce85`），macOS arm64 包 SHA-256 `d9256eac09a4ace10a65efadf1b0251a7bd8da655676c7fa828d42bcad7ecbbd`，Linux arm64 包 `e5e0d2682134d42f060d3e081e18db92f96632b795269995d5ddeb85867a2e23`；TypeScript 7.0.2；Docker 本机镜像 `bbf0c3acf77c`（ubuntu:26.04，`--network none --read-only --cap-drop ALL --security-opt no-new-privileges --pids-limit 64 --memory 1g --cpus 2 --user 65534`） |
| 构建/依赖检查 | 原生 Rust 1.99.1、离线锁定 Cargo、独立 target；`sandbox-exec` 拒绝远端 IP 与 Java 系工具执行；默认与实验（`experimental-build-activation`/`experimental-memory`）依赖树一致；Mach-O arm64 测试二进制直接动态库仅系统 SQLite、iconv、libSystem 等，进程文本映射抽样未命中 Java/JVM/JNI/Gradle/Kotlin；均注明为有限快照、不是完整依赖或生产审计 |
| 真实模型 | 使用本机 MiniCPM-o 4.5 Q4_0 GGUF（SHA-256 `0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947`）+ 本机 llama-server 1.1.0-dev `59b7165`（二进制 SHA-256 `fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19`），CPU 推理、独立回环端口、仅合成输入；无云模型客户端。多轮完整页面生成失败，仅结构化计划/受约束改版有成功记录（见 N01/N08） |
| 真实录音/真机 | 本分支 v0.8/v0.9 个人侧未做真实录音/播报/麦克风/扬声器；未运行真实 Android 或 Mac 设备（文档中的 Android 15 API 35 模拟器与 Mac 隔离 AppView 记录均为对其他平台 worker 报告/提交的只读核对，未由个人侧复跑） |
| 双端联测 | 未记录。Mac 与 Android 只在各自隔离安装中测过同一签名包/规则；`task-dbc0aa779ab8/ACCEPTANCE.md` 明确“没有任一记录显示这两个安装互相发送这些值”，不得当作跨端、同人认账或换机 |

### 共用核心 / 共享层固定版本（个人分支文档引用）

个人分支 HEAD **不包含** `shared/` 目录（`git ls-tree HEAD shared` 为空）；下列共享层提交属于 `gouzil/pawko-core-v09`（部分也在 `gouzil/pawko-mac-desktop-v07`），个人侧通过 `git archive`/提取快照只读消费并核对 blob/文件 SHA-256，不是个人分支祖先。个人分支自己的共享 Rust crate 在 `personal/shared/`（其历史提交 `eae1271`、`f397c3c`、`2ce22d9`、`48b4d50`、`65c49a7`、`27607d8`、`6f2afd2` 等为 HEAD 祖先）。

| 提交 | 主题/日期 | 出处文档与用途 | 状态/边界 |
| --- | --- | --- | --- |
| `37cb29043547e58d6a69a1ab0d856b499cf16908` | Add shared NSH album page and intent contract，2026-12-28 | `docs/NSH_V08_EVIDENCE.md` §Additional independent work | 只读 `git archive` 提取 `shared/album` 跑 `personal/album_n05_test.rs`；1 个 Rust 测试通过（模拟宿主） |
| `408a834d08a3692ddb4300f018ebc10963811d94` | Introduce built-in service selection contract，2026-12-28 | `docs/NSH_V08_EVIDENCE.md` §真实本地模型离线改版（方案 C） | `shared/album/src/services.rs` SHA-256 `31f69f4af0859bcd70f535712e78d26e33af477baa972762c534616c2432dbff`；注册表探针 3/3；只解析静态声明，未运行相册/插件，未验证监听清理 |
| `950cd0b918169e6ed9a0352ac88a6a9c036c89de` | Add experimental anchored memory transactions，2026-12-29 | `docs/NSH_V08_EVIDENCE.md` §P05、`task-51a2f6b7c8dd/RESULTS.md` | 内含早先内存合同 `398d51b7a1b8f83dcedb6ed9b2847da5ca1ee211`；P05 隔离实验来源 |
| `f2d43966d49d695b4c997965a2e3c91061f45281` | Exercise mock authentication and scoped reauthorization，2026-12-29 | `docs/NSH_V08_EVIDENCE.md` §P07、`task-0d0add6e195d`/`task-e5a64a8617dd`/`task-bbd8f586b029` RESULTS | 仅 `cfg(test)` 的共享 mock 鉴权 + 作用域 policy；非产品鉴权 |
| `b7475404d3c2cd65c72fc0481467cdd49ab2a93e` | Expose read-only native service inventory，2026-12-29 | `task-0dc76956a827/RESULTS.md` §P09 | 只读比较确认 `services::inspect` 不启动实现；P09 仍不完整 |
| `11ae7d7a80f87de76c39714821f11cdd0640ecbb` | Classify publication of host-protected immutable record heads…，2026-12-29 | `docs/NSH_V08_EVIDENCE.md` §N08 build proof experiment（`task-e8f0e3bf2ca3`） | 仅共享层实验接口；个人默认恢复仍拒绝会话候选 |
| `c41c279e70feec3f16222474fd75d0516c43be10` | Guard shared album writes with Rust policy，2026-12-28 | `docs/NSH_V08_EVIDENCE.md` §N05 independent probe | 个人侧独立探针发现 4 个适配器反例（失败记录保留） |
| `71bfd0b1fb894a50ecabd8fd395a53f6d8c8f6b5` | Bind album copies to one-shot directory grants，2026-12-28 | `docs/NSH_V08_EVIDENCE.md` §Independent regression | 2/2 Rust + Java/Engine 回归通过（合成路径/模拟权限） |

### 其他分支/平台提交（只读引用，非本分支实现）

- Android：`42517f0`（两合成身份映射）、`6828e93`（JNI/Rust Policy 合成内存计数撤权）、`f101a39`（Android 15 API 35 模拟器 fixed signed split 包触摸/升级/force-stop 保留）、`7f4ad02`（legacy copy 入口拒绝）、`1cbf400`（旧 plan 包三拖拽/升级保留/第二身份）、`f33a93b`（三批固定包 NshView/JNI/Rust）、`d19ce7d`。均为 Android worker 报告，个人侧只读核对或转述，未复跑。
- Mac：`e16c6d2`（独立进程签名/信任核对，未载页）、`629e53c`（CLI 验签+旧 plan 包预检，拒绝执行）、`b90db3c`（`1190124` host-plan 预检，拒绝执行）、`8b58ad5`（手写受控 NSH 页调用 `1190124` Rust 适配器，单进程撤权/重开）、`5babaa1`（手写页 + `65c49a7` 测试监管）、`c47bd0f`（手写 AppView + `6f2afd2` 锁竞争/模拟标记失败/显式恢复）、`af5b25c`（手写 AppView 更新回调被扣留后模拟撤权/身份切换拒绝）、`dc39cc2`（可信内置页面/主对话/相册隔离测试）。均为 Mac worker 报告，个人侧只读，未复跑。
- Mac 当前固定验收记录 `7264055:docs/MACOS_V09_N08_APPVIEW.md`、Android `bed84ef:docs/ANDROID_N08_MODEL_EQUAL.md`（同一 `com.example.n07.healthy` 根 `e747cdde…`、build1 `3c00b24a…`、build2 `d1aaa7ce…`）仅由 `task-dbc0aa779ab8/ACCEPTANCE.md` 引用。

## 2. P01–P10（PRD v0.9 第 22 章）

说明：P01–P10 的题目定义取自核心分支 `docs/PLUGIN_V09_ACCEPTANCE.md` 与 `docs/P10_HOST_HANDOFF.md`（只读参考，非个人分支文档）。**个人分支的文档与证据中只出现 P05、P07、P09**；`grep` 全分支 docs/personal 证据未发现 P01–P04、P06、P08、P10 的逐项记录。以下逐项给出，未记录者明确标注“本分支未记录”，不推断、不升级。

| 项 | 个人分支状态（照录） | 结论 |
| --- | --- | --- |
| P01 清单/发现 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P02 依赖/生命周期 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P03 Agent 切换/交接 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P04 调度/旧执行端 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P05 记忆迁移 | 部分：隔离实验失败恢复/偏好/未授权不可见/删除不复活已测（仅合成锚点） | 未整项通过；平台受保护锚点、真实鉴权、生产记忆整合未验 |
| P06 交互/语音切换 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P07 人员鉴权 | 部分：测试鉴权覆盖缺失/超时/拒绝/目录撤权零写；请求号持久化与模拟锚点迁移已测 | 未整项通过；无真实鉴权/声纹/系统目录权限/抗回滚存储 |
| P08 远端导出 | 本分支未记录 | 未验；个人分支无实现或测试记录 |
| P09 版本/停用/卸载重装/清理 | 部分：隔离宿主 + 真实 NSH Headless 覆盖合成策略拒绝、停用、迟到回调、启动失败、批准后恢复、重复清理、保留回读 | 未整项通过；真实卸载重装、系统外发审计、事件订阅、OS 监听、平台身份/存储未验 |
| P10 宿主监管/故障恢复 | 本分支未记录 | 未验；个人分支无实现或测试记录 |

### P05 记忆迁移（部分）

- **状态口径**：`docs/NSH_V08_EVIDENCE.md` L1211 “P05 记忆迁移、受限读取和删除墓碑……等待事项 105 提供对应固定接口，本轮没有伪造核心或将注册表探针冒充通过”；L1255 与 `task-51a2f6b7c8dd/RESULTS.md` 为隔离 personal host 实验；`task-dbc0aa779ab8/ACCEPTANCE.md` 当前表：“P05 记忆 | 本轮未修改或重跑；既有隔离失败恢复、偏好、未授权读取与删除不复活 | 平台受保护锚点、真实鉴权与生产记忆整合未验”。
- **实现/共用提交**：共享 `950cd0b918169e6ed9a0352ac88a6a9c036c89de`（含 `398d51b7…`）；个人侧 base `b889a5dca7fc04357a5b284fb4a2f9ca57694b9d`；任务 `task-51a2f6b7c8dd`，源码 `personal/evidence/task-51a2f6b7c8dd/run.sh`。
- **构建/依赖/Rust 测试**：离线 `--features experimental-memory` 独立构建；个人 host 组合测试 1/1，原共享记忆测试 4/4（含既有独立进程退出/重开测试），`cargo check --features experimental-memory --lib` 通过；`PAWKO_CARGO_HOME=build/task-f77315418bd4-cargo`、`--offline --locked`、沙箱禁 IP 与 Java 工具。
- **模拟 vs 真实**：全部为合成偏好、合成身份、合成 `ExclusiveHost` 锁、合成 SQLite/候选/锚点；**无真实模型、无真实用户/鉴权、无 OS 权限、无真实录音**。
- **真实 Mac/Android/设备/双端**：均无。测试中的两次重开在同一进程；独立进程仅原共享测试。
- **观察到的行为**：已知切换前失败保留旧 provider/revision 与已确认偏好，无关分账页继续；锚点写入后模拟未知结果要求显式核对，重复打开不重放、候选与锚点字节不变；删/撤权记录回退不复活；旧锚点字节覆盖被拒；撕裂锚点更新阻断两次重新认证打开并保持 host unready。
- **缺口**：`FileAnchor`/候选/状态文件同一 OS 用户、可一并回退，非独立防回滚；`ExclusiveHost::recover` 不等于锚点健康；未做 Android/macOS 集成、生产认证、加密个人存储、断电、非协作并发宿主；正式加载与跨端输入关闭。

### P07 人员鉴权（部分）

- **状态口径**：`docs/NSH_V08_EVIDENCE.md` L1243/1247/1251 三条 P07 记录均标“in-process test authorities, not a real authenticator / not durable replay protection / not a system directory permission”；L1211 “P07 测试鉴权的缺失/超时/拒绝、鉴权后目录撤权与无重放……等待事项 105”；`ACCEPTANCE.md`：“仅测试构建的模拟鉴权……无真实鉴权/声纹/系统目录权限；文件锚点非抗回滚安全存储，未核实状态必须保持阻断”。
- **实现/共用提交**：共享 `f2d43966d49d695b4c997965a2e3c91061f45281`（`shared/album/src/mock_auth.rs`、`vault.rs`、`vendor/policy.rs`，`mock_auth` 仅 `cfg(test)`）；个人侧 `personal/shared` 的 `auth_replay.rs`/`claim_auth_request`/`migrate_auth_replay`。
- **任务与提交**：`task-0d0add6e195d`（base `27b933800e7fa877b3f329dd85295b54b4e4c917`）、`task-e5a64a8617dd`（base `a08fad127db59b0d381f5dd49ef14fc6a4c5b772`）、`task-bbd8f586b029`（base `948c31b805f19afca1cd2b7b3e1804d352992c41`）。
- **构建/依赖/Rust 测试**：三次均以固定共享提交提取快照、只注入测试模块、离线锁定 Cargo、禁 IP/Java；共享 `vault::tests::mock_auth_and_directory_regrant_do_not_replay_restricted_write` + 个人组合测试 2/2；持久化/并发 2/2（个人库 16 passed、5 ignored）；锚点迁移 6/6 + 组合 2/2 + 个人库 16 passed、5 ignored；另独立 Android 合成交接签名（非集成证据）。
- **模拟 vs 真实**：全部为合成鉴权服务（缺响应/超时/拒绝/通过后目录撤权）、合成身份、合成加密相册/文件、模拟目录权限；**无真实声纹、真人、系统设置、真实模型或真实目录授权测试**。Android 侧仅提供两份合成签名包交接，未测试 Android 集成。
- **真实 Mac/Android/设备/双端**：无真实设备、无物理手机、无 Mac 平台窗口；无真实目录读写授权；无真实网络。
- **观察到的行为**：四类拒绝零受限写/零受限文件，无关页面/合成渲染继续；旧票据与请求号在复权后仍拒绝；独立进程先占 `uncertain` 退出 73，另一个进程拒绝 5 个旧号+该号；新请求一次一文件；旧 SQLite 整库快照+新锚点触发 `auth replay anchor mismatch`；缺失/非法历史/锚点写失败/锚点写成功但报错均阻断；并发两个实例仅一个成功。
- **缺口**：`MockAuth` 在内存，`FileAnchor` 为合成分文件夹具、非 OS 保护/单调/抗回滚；数据库/锚点可被整体回退；真实鉴权、系统目录权限、重启后受限操作回读、并行普通语音未验；正式加载与跨端输入关闭。

### P09 版本/停用/卸载重装/清理（部分）

- **状态口径**：`task-169cef785a94/RESULTS.md`：“P09 仍为部分覆盖”；`task-85badbc87ee3/RESULTS.md`：“P09 部分覆盖”；`task-906cc6bff436`：“P09 is not complete”；`task-457b0be6c011`：“P09 remains open”；`task-62573da8a674` / `task-aeb165eb6b57` / `task-52b471f4a7ed` / `task-94be3b354c1f`：P09 部分覆盖；`ACCEPTANCE.md` 当前表与 `task-068da8869f93/RESULTS.md`：P09 部分覆盖，真机卸载重装/系统监听/事件订阅/系统外发未验；`task-0dc76956a827` 对共享 `b7475404` 只读比较后称 P09 仍不完整。
- **个人侧实现/提交**：`personal/shared` 的 `exclusive.rs`/`recovery.rs`/`experimental_activation.rs`/`page.rs`/`lib.rs`/`handoff.rs`/`delivery.rs`，以及实验特性 `experimental-build-activation`/`receipts`；关键基线：`baf4e3c74ea9`(base `6499e65`)、`906cc6bff436`(base `ea4fc86`)、`457b0be6c011`(base `6467d1e`)、`62573da8a674`(base `1c1f818`)、`aeb165eb6b57`(base `41b2e06`)、`169cef785a94`(base `f415d32`)、`85badbc87ee3`(base `f0ff842`)、`52b471f4a7ed`(base `4daa1f6`)、`70ef976bdaa5`(base `76730a8`)、`94be3b354c1f`(base `40aca4b`)、`0dc76956a827`(base `bb051b3`/`600effc`/`1823ff8`)、`4fa6a0097dd9`(base `1f9d745`)、`80615a95d31b`(base `baa8170`)、`a0b854a2883a`(base `c2b783a`)、`e96c89e9d370`(base `55c97d2`)、`0b7ffcbd7bd7`(base `a81ae55`)、`068da8869f93`(base `9cc459b`)、`914e5052f3d6`(base `10cb333`，当前 HEAD `80b25f6` 新增；两配置各 6/6 含 `version_fence::old_view_after_upgrade`，30 次 Rust 进程+3 次历史回放，普通草稿选择调用点核对，正式宿主/外部构建/跨端未验)。共享只读参照 `b7475404d3c2cd65c72fc0481467cdd49ab2a93e`。
- **构建/依赖/Rust 测试**：全部离线锁定 Cargo、独立 target、禁 IP/Java 沙箱；实际运行 macOS arm64 Rust 宿主 + 官方 NSH 0.11.1 Headless + SQLite + 信任库/验签与临时签名。代表计数：`task-068` 默认/实验各 17 passed、0 failed、5 ignored；五项逐项两配置 10 次通过（含基线 44 次顶层通过）；`task-169` 三进程各 1 通过（`signed_pages_without_model`）；`task-85ba` 两进程各 1 通过；`task-52b4` 八次定向/`task-70ef` 21 Rust 进程+3 Python/`task-94be` 30 Rust 进程+3 Python 全通过；`task-e96` 41 项通过/0 失败；`task-0b7` 42 项通过/0 失败；`task-806` 默认与实验各 1；`task-a0b` 默认与实验各 1；`task-4fa6` 共享库 21/21；`task-914e`（当前 HEAD `80b25f6`）默认/实验各 6/6、30 次隔离 Rust 进程+3 次历史存储回放等。
- **模拟 vs 真实**：签名包为真实官方 NSH 包/真实验签与真实 Headless 页面手势，但**密钥临时、信任根/身份/权限/授权/审批/构建证明/Head 接受历史/回执均为测试宿主模拟**；真实模型仅用于先前生成“结构”，后续 Headless 复用人工转译固定页面；无生产模型/凭据/真人审批。
- **真实 Mac/Android/设备/双端**：本分支实测为 macOS arm64 本地 Rust + NSH Headless（不是 Mac 正式 AppView/产品宿主），无 Android 实机/模拟器复跑（仅只读引用其他 worker 记录），无真实卸载/重装、无真实网络外发、无真机、无跨端。
- **覆盖的行为**：签名联网增权候选在预览策略被拒（`capability approval mismatch`）候选/启用/启动/意图均零；旧版保留并可重新授权；停页/撤权后旧页真实在途更新零写、处理器 map 2→0、发送端关闭；启动单节点限额真实失败记录与信任下限保持；独立进程接管显式恢复、旧票据拒绝、批准更高 build 3 后一次启用并重开；重复停用两轮零旧写、三次新页各一写；保留提示页在权限不足时仅显示“本地数据暂时无法核对”，授权后显示草稿/标题/版本1/待处理；普通草稿列表与错配负对照（旧 ID+新包+新摘要被拒）；未知批准/回执/受保护重开/前向恢复与围栏清除均仅实验特性。
- **缺口**：真实插件停用/卸载/重装、系统级外发审计、`host.on` 事件订阅与旧事件队列隔离、重复监听/后台资源释放、数据保留/删除选择、真实身份与系统目录授权、平台可信时钟/防回滚锚点、受保护平台持久 Head/回执/批准存储、物理断电、真机、手机独立生成、真实断网重连、正式动态加载与跨端个人输入。

## 3. N01–N08（PRD v0.9 第 21 章）

以下逐项按状态/提交/构建/Rust 测试/真实模型 vs 模拟/Mac+Android 真机与双端/缺口记录；均照录原文口径，不升级。

### N01 创建（部分/未通过整项）

- 状态：`ACCEPTANCE.md` 当前表与 `task-068`：“模型证据为既有实际本地模型生成；本轮五项只复用人工转译固定合成包，没有再次推理”；缺口为“正式主对话到两端完整链、自由布局和构建加载耗时未验”。`docs/NSH_V08_EVIDENCE.md` 多次结论 N01 未验。
- 提交/任务：`task-7acb4500b313`（base `6c9e73c`，本地模型离线改版+签名+Headless）；`task-38deba28b9c3`（base 文档未载，主对话队列→真实本地模型返回三成员结构、129 输入/210 输出 token、1000 分/5/3/2）；`task-85453bb3a675`（离线改版多轮；run4 成功）；早前 `personal/generate.py`、`structured_generation.py`、`plan_probe.py` 多次完整页面生成失败（非 TSX/React API/缺可导出组件等）。
- 构建/依赖：离线锁定 Cargo + Docker `--network none` 只读根非 root 1 GiB/2 CPU 验证/构建；真实模型 CPU 两线程回环；临时测试根/短期证书。
- 真实模型 vs 模拟：真实模型仅生成受约束“结构”（成员/权重/布局/交互标记），TSX 均为人工转译；多轮自由 TSX/完整业务页失败；无云。
- 真机/双端：Mac `7264055` 与 Android `bed84ef` 只读记录显示同一 `com.example.n07.healthy` 包在各自隔离窗口/模拟器加载；均非联合、非正式主对话、非真机。
- 缺口：正式主对话到两端完整链、模型自由布局/完整页面、手机独立生成、正式构建与可信审批。

### N02 分账（部分）

- 状态：当前表“当前 Rust 适配器保存 30001 分并返回 8824/8824/12353；无输入目标计算 12000/12000/6000；真实 Headless 控件与守恒见 task 4fa6”；缺口“固定三人样例，生产 UI 与任意布局未验”。
- 提交/任务：`task-4fa6a0097dd9`（base `1f9d745`，真实 Headless 三拖拽 30000 分守恒、build2 重开保存值、在途撤权零写）；`task-ba4045bb649e`（跨升级在途 HostCall 拒绝）；`task-62573da8a674`/`task-aeb165eb6b57`（恢复后一个真实手势一写）；`task-143a74a0d736`、`task-7acb4500b313`（人工转译页面真实滑杆）；最早手写 `personal/nsh_split_fixture` 与 0.11.1 容器 3/3。
- 构建/Rust：离线锁定 Cargo、沙箱；共享库 21/21 等多种计数；真实 NSH Headless 引擎 + 共享 Rust `ExclusiveHost`。
- 真实模型 vs 模拟：模型仅给结构；分账计算/保存/TSX 为手写；无模型直接写的完整页。
- 真机/双端：Mac 7264055 与 Android bed84ef 各自隔离安装实测同包控件/300 元守恒（Android 一次滑动产生三次更新）；无联合。
- 缺口：生产 UI、任意布局、真实用户、模型自主完整页面。

### N03 独立复用（部分）

- 状态：`ACCEPTANCE.md`：**页面规则**为本地证据（独立临时安装各自验签并执行同一规则，无输入得 12000/12000/6000；Mac/Android 各自安装内标题/输入继承）；**个人输入**仅两本地临时目录合成内存包显式选择 API 测试；`task-068`：“真实配对同人、换机后规则/数据更新、缓存隔离与系统权限未验；正式入口与跨端个人输入保持关闭”。
- 提交/任务：`task-94be3b354c1f`（选择与独立构建记录绑定、旧 ID 错配被拒）；`task-70ef976bdaa5`（三套合成 Rust 安装列表/会话领取/混配反例）；`task-52b471f4a7ed`（两个旧 pending 保留）；`task-e2583f44172a` 与 `task_ab0b1c1b6151`（两个独立 JVM 不同 Vault 合成用户可完成 Link 配对，暴露无跨设备同人凭据；`delivery::receive` 默认 `Unavailable` 拒绝，Link 未发送个人业务帧）；`task-0d0add6e195d`/`task-e5a64a8617dd`/`task-bbd8f586b029`（P07 模拟鉴权/请求号/锚点）；共享 `f2d4396`、`950cd0b`。
- 构建/Rust 测试：离线 Cargo、独立 target、沙箱；个人库 16 passed/5 ignored、共享组合等；`test/PersonalLinkProbe.java`（`javac 17.0.5 --release 11`）两独立 JVM 真实 Link 配对/断开/重连，旧选择失效，接收端 Rust `delivery::receive` 拒绝且 SQLite `data_version` 未变。
- 真实模型 vs 模拟：全为合成 `synthetic_A/B`、临时安装、合成输入；无真实模型、无真实身份、无真实网络传输。
- 真机/双端：无真实手机/双端/换机；Mac+Android 仅只读引用各自独立同包记录，不构成跨端。
- 缺口：跨设备同人身份、双方逐项授权、会话/撤权串行传输、真实换机、缓存隔离与家庭授权；正式跨端个人输入保持关闭。

### N04 授权边界（部分）

- 状态：当前表“固定包只声明两个宿主调用；本轮 sandbox 禁远端 IP 和 Java 族执行，错误/超长帧及撤权写入被拒；实际在途回调有旧页零写”；缺口“无真实 OS 网络、文件、宿主权限或任意恶意代码隔离实测”。
- 提交/任务：`task-4fa6a0097dd9`（新增 `example.invalid` 联网声明的 build2 在预览被拒，原版本/输入保留）；`task-85badbc87ee3`（同应用 build2 仅增 `example.invalid`，Rust 返回 `capability approval mismatch`，build2 候选/恢复意图/激活/启动全零）；`task-ba4045bb649e`（真实在途回调拒绝零写）；`personal/shared/src/page.rs`、`delivery.rs`、`exclusive.rs`。
- 构建/Rust：离线 Cargo、sandbox 禁远端 IP 与 Java 工具；真实 Headless 回调经 Rust 分发；Firefox 无。
- 真实模型 vs 模拟：策略/权限为合成能力与模拟授权；无真实 OS 授权、无真实外发观测、无任意恶意代码隔离；包声明能力为空/两 host call。
- 真机/双端：Mac 7264055 隔离测试有 sentinel 拒读及回环拒绝只读引用；本分支无真实 Android/Mac 系统权限测试。
- 缺口：同一正式宿主内只授权手填、拒绝原生取数、配置失败拒载联测；真实 OS 网络/文件/宿主权限与沙箱外数据证明。

### N05 撤权（部分）

- 状态：当前表“当前失败标记、接管、旧票据、身份切换和撤权拒绝通过；真实 Headless 在途回调与处理器注销见 task 906”；缺口“真实相册/目录权限、系统提交边界和平台回调未验”。
- 提交/任务：`docs/NSH_V08_EVIDENCE.md` 记录独立探针：`c41c279` 失败（Rust `private-album` 作为 copy 资源被接受；Java 适配器旧视图/`private-album`/目录不一致等 4 反例），`71bfd0b` 回归 2/2 + `N0571Probe.java` + 真实 Engine.copy 链（合成临时目录/模拟权限）；Android `7f4ad02` legacy `saveCopy` 拒绝报告（模拟器报告，个人侧只读）；`task-ba4045bb649e`（跨升级在途 HostCall 零写）；`task-0d0add6e195d`（模拟目录撤权零受限写）；`task-906cc6bff436`（真实撤权后处理器 2→0、发送端关闭、迟到请求零写）；`task-169cef785a94`、`task-85badbc87ee3`、`task-457b0be6c011`、`task-62573da8a674`、`task-aeb165eb6b57`。
- 构建/Rust：离线锁定 Rust + Java 17 临时类；真实 NSH Headless + 共享 Rust；`AlbumGuardTest` 原测试通过。
- 真实模型 vs 模拟：`allowed`/目录选择/系统撤权均为模拟；真实 Engine 写合成临时文件；无真实相册、系统目录选择器/权限变更、原生推送或真实在途提交。
- 真机/双端：无真实手机/相册；Android 7f4ad02 为 Android worker 模拟器报告，未复跑。
- 缺口：真实相册/系统目录撤权后重开、已提交导出逐笔回执、真机在途与平台回调。

### N06 更新/回退（部分）

- 状态：当前表“当前有效证书通过，过期证书、错摘要、低信任下限、旧版重开均拒绝，并发恢复仅提交一次；实验确认、未知回执与清除边界见 a0b/e96/0b7”；缺口“平台防回滚锚点、可信时钟、真实信任文件中断写入和正式升级入口未验”。
- 提交/任务：`task-4fa6a0097dd9`（个人 `verify`/`accept` 加当前时间证书窗口检查：官方 `TrustStore::verify` 接受签名时刻，个人层拒绝过期且不推进下限；版本栅栏/旧票据/旧写拒绝）；`task-baf4e3c74ea9`（启动失败/未确认/失败回执写入失败/预投递标记失败；批准更高 build3 一次启用）；`task-457b0be6c011`（真实单节点启动失败、失败 build2 不可重开、floor 2、build1 拒绝）；`task-62573da8a674`/`task-aeb165eb6b57`（前向恢复至 build3、跨进程接管）；`task-80615a95d31b`（实验受保护激活事务、Head 文件替代、丢失回执/待确认/已确认核对，`inspect_readonly` 只读）；`task-a0b854a2883a`（受控前向恢复、显式围栏清除、负证明、审计行）；`task-e96c89e9d370`（已确认 build2→批准 build3 交接矩阵 20 场景）；`task-0b7ffcbd7bd7`（批准回执丢失三态核对：NotAccepted/Accepted/不确定；28 场景）；`task-e33b5e0ecbe3`/`task-e8f0e3bf2ca3`（会话构建结果权限缺失默认阻断、Head 发布实验 `11ae7d7`）；`task-068da8869f93` 当前有效证书五项复测。
- 构建/Rust：离线 Cargo、独立 target、禁 IP/Java；真实签名/验签、SQLite 事务、子进程退出 72/73/85/86、触发器故障注入、文件锁/Head 模拟；默认与实验配置分别构建。
- 真实模型 vs 模拟：证书/签名/验签/当前时间/事务真实；根/密钥临时、Head 接受历史/回执/当前授权/时间均隔离模拟；无真实模型、无平台可信时钟/防回滚存储。
- 真机/双端：无真机、无真实安装升级；Mac/Android 平台的验签/预检记录仅只读引用（`e16c6d2`、`629e53c`、`b90db3c`、`8b58ad5` 等）。
- 缺口：平台防回滚锚点、可信时钟、真实信任库写入中断、受保护平台 Head/回执、正式升级入口；默认入口仍拒绝实验/会话候选；正式动态加载关闭。

### N07 限额/独立任务（部分）

- 状态：当前表“本轮没有新增限额执行；既有真实 Headless 限额见 task 195，主动退出及接管见 task e90”；缺口“OS CPU/内存、真实语音打断、自动停用和平台任务取消未验”。
- 提交/任务：`task-0133fcc15a66`（base `45fbb48`；两真实 NSH Headless 引擎，`max_nodes=5` 真实停止；另一页可交互并更新；合成队列/会话领取继续；受限/正常 sender 关闭）；`task-1950819a40f7`（base `20928a7`；真实 16 MiB JS heap 耗尽、50 ms 调 JS 中断；50 ms 仅中断调用，VM 仍可用，测试宿主显式 drop 后 sender 关闭）；`task-93b8238f55c8`（自动停止信号仍开放：仅泛化 `Uncaught` 文本，非可信类型化预算原因）；`task-efd3bc11475c`（真实 50 ms 中断+撤权后宿主动 drop，旧调用零写、重开不重放）；`task-e90e46a5eeee`（base `56c2406`；超时后撤销成功/失败、跨进程接管显式恢复、旧票据/旧 queued 不重放）；`task-121b7c5185e0`（跨三进程任务/激活 ID 去重）。
- 构建/Rust：离线 Cargo、禁 IP/Java、sandbox；真实 NSH 0.11.1 Headless 执行真实页面；合成授权/撤销/接管。
- 真实模型 vs 模拟：无真实模型；真实引擎限额；身份/权限/任务回调/撤权模拟；**无真实语音、录音、播放、OS CPU/RSS 配额**。
- 真机/双端：无真机、无 Mac AppView 或 Android 平台视图；Mac 7264055 的 AppKit 隔离记录仅只读引用。
- 缺口：自动停用/可信类型化预算回调、OS CPU/内存/资源配额、真实语音打断与录放、平台任务取消、真机；N07 为部分覆盖（未整项通过）。

### N08 离线改版（部分）

- 状态：当前表与 `task-068`：“当前五项覆盖草稿保留、升级后重开、信任下限先推进、SQLite 提交前退出、并发一次启用；真实模型与构建中断分别见 7acb/f177/3e58；受保护实验链见 806/a0b/e96/0b7；离线旧项与独立批准见 52b；混合队列真实入口见 70e；隔离普通预览宿主 94b 已按选择与独立构建记录拒绝旧 ID 串包”；缺口“正式宿主和自动调度入口未验；真实手机断网重连、手机独立生成、正式受保护批准/Head/回执、平台防回滚和真实构建端未验”。
- 提交/任务：`task-143a74a0d736`（base `55955b7`；真实 Headless + `Service::rename_draft` 本地标题在输入更新后保留；离线排队、模拟 builder 可用、一次启用、重开取回）；`task-7acb4500b313`（真实本地模型一次有效改版：20.65 s、370 输入/167 输出 token、缓存 0；输出受约束 `equal_weight_slider` 结构，人工 `compile_revision.py` 转译 TSX，离线 NSH 构建/新根签名/验签/Headless 手势保留标题与输入）；`task-f17736b8fd57`（真实隔离子 builder 子进程 PID 51779 退出→Unix socket `ECONNREFUSED`；期间旧页可开、改标题、排队；重启 PID 51817 后同 ID 领取一次、构建一次、启用一次）；`task-3e584a018c3b`（base `d27190c`；builder PID 75773 写出 `bundle.js`+记录后退出 73 无成功回执；同 ID 不重投、旧页可用；显式测试核对与模拟批准后才签名/启用；重复候选不二次激活）；`task-80615a95d31b`、`task-a0b854a2883a`、`task-e96c89e9d370`、`task-0b7ffcbd7bd7`（实验激活事务/前向恢复/确认后继/批准回执矩阵）；`task-52b471f4a7ed`、`task-70ef976bdaa5`、`task-94be3b354c1f`（旧 pending 保留、同 ID 重试、旧 ID 混配拒/原失败对照、独立构建证明绑定）；`task-068da8869f93`（现签根五夹具复测通过）；`task-914e5052f3d6`（当前 HEAD `80b25f6`；默认/实验各 6/6 含 `version_fence::old_view_after_upgrade`，30 次隔离 Rust 进程+3 次历史回放，普通草稿选择调用点核对，正式宿主/外部构建/跨端未验）；`task-4fa6a0097dd9`（版本栅栏/成功回执后不可重放）；`task-2cc404c`/`task-ba4045bb649e`（在途调用跨升级）；`task-c4b3525afe61`/`task-5140414d4b9e`/`task-dca78a431cf3`（跨进程 authority/停写标记/独占锁接管，合成进程）。
- 构建/Rust：离线锁定 Cargo、独立 target、禁 IP/Java；真实 NSH 0.11.1 check/build 在 `--network none` 只读容器；真实 Headless 页面 + HostChannel + 共享 Rust；真实本地模型一次；子进程退出/触发器/SQLite/文件锁/Unix socket 均本机合成。
- 真实模型 vs 模拟：**有真实本地模型改版**（受约束结构，人工转译 TSX，非模型直接写完整 TSX）；其余多为复用签好的固定人工页面；审批、构建证明、Head/回执/信任根/身份均隔离模拟；无生产构建端。
- 真机/双端：无真实手机断网/重连、无手机独立构建、无真机；Mac 7264055 / Android bed84ef 仅只读引用各自隔离安装同包记录；无跨端。
- 缺口：真实手机断网重连、手机独立生成、正式主对话自动调度、受保护平台批准/Head/回执与防回滚、生产构建端、物理断电与真机；正式加载与跨端输入关闭。

## 4. 其他原始条目（D/A/V/M/N/B）

| 条目 | 本分支状态（照录） | 提交/证据 | 环境/边界 | 缺口与文档 |
| --- | --- | --- | --- | --- |
| D01–D08 | 通过 8/8（仅第 13 章可复位模拟回归） | `docs/ACCEPTANCE.md` 第 13 章；`task-e2583f44172a/RESULTS.md` 亦重建 JVM 内存 D01–D08 全 8 通过（合成 Vault/身份） | JVM 两端 + 甲乙临时档案 + 编号测试图与旅行清单；脚本指令/音频，状态机/加密落盘/回读/HTML 走正式代码；不涉及真机、真实模型/录音、平台设备 | 非真机/非 v0.9；仅隔离模拟；`docs/ACCEPTANCE.md`、`docs/evidence/regression.txt` |
| A01–A13 | v0.3 双真机列：A01 通过、A02 通过、A03 部分、A04 部分、A05 通过、A06 部分、A07 通过、A08 通过、A09 部分、A10 未测、A11 部分、A12 部分、A13 通过；另有 JVM/AVD 列 | `docs/ACCEPTANCE.md` 第 14 章、`docs/FIELD.md`（A01–A13 执行单）、`docs/evidence/{lan,lan-voice,field,clients,clients-voice,voice-live,window-field,android-avd,journey,model,scoped,network,mac-ui,window,voice-history}*.txt` | 首版代码 `2469a36`、基线 `4e42447`；Redmi K30 5G Android 15；Mac M3 Max；真实 Wi-Fi 直连、合成/真人音频混合、本地 MiniCPM-o；非 v0.9 个人分支结果，未重跑 | 真实麦克风/扬声器完整播报与插话、断外网/蜂窝/真实托管、A10 未测；见 `docs/RELEASE.md` “当前记录不足” |
| V01–V08 | 本分支未记录 | 无 | 无 | 个人分支 docs/personal 证据均无 V01–V08 记录 |
| M01–M06 | 部分/未测（文档标题“未完成”） | `docs/MACOS_V07_ACCEPTANCE.md`（基线 `2060c2df136ff5cb6af89847ebbd428ebe428b56`）；`DesktopTrayTest`/`DesktopReviewTest`/`DesktopNativeTest`/`Regression`/`Acceptance` | M01–M06 构建/AppKit 隔离夹具；真实录放未测、双端未测；D/F 系列模拟；未启动打包应用、禁用模型、未连 42616 | 首页组织/无障碍、真实主对话拆分、跨任务、真实录放/语音/系统选窗人工验收、持久化与真机 |
| N01–N08 | 均部分（见第 3 节） | 见第 3 节各任务 | 隔离 Rust + 真实 NSH 0.11.1 Headless + 合成身份/包/权限；Mac/Android 平台记录仅只读引用 | 真机、正式身份/系统权限、平台防回滚/可信时钟、真机卸载重装、手机独立生成、真实断网重连 |
| B01–B07 | 本分支未记录（`docs/BUILTINS.md` 仅说明首版内置插件示例、第二期未做） | `docs/BUILTINS.md` | 现有均为随客户端编译的受信代码，无隔离任意第三方代码能力；无 GitHub 安装/任意命令执行器/可安装包 | 第二期插件安装/自主开发/分享/崩溃错误验收均未按项记录 |

注：V01–V08、B01–B07 的题目定义存在于核心分支 `docs/PLUGIN_V09_ACCEPTANCE.md`；个人分支 `docs/ACCEPTANCE.md` 的 A 表是 v0.3（12 月 27–28 日）历史记录，不能当作 v0.9 验收。

## 5. 已核对文档清单（路径相对个人分支 HEAD）

- `docs/NSH_V08_EVIDENCE.md`（1380 行）：个人侧全部轮次独立证据主日志，覆盖 N01–N08/P05/P07/P09、模型失败/受限成功、Headless 包与启动/撤权/恢复/实验链。
- `docs/ACCEPTANCE.md`（167 行）：v0.3 验收记录，D01–D08、A01–A13、双真机/AVD/JVM 分账、证据摘要与环境。
- `docs/MACOS_V07_ACCEPTANCE.md`（49 行）：macOS 第 20 章 M01–M06 独立验收（未完成）与复现命令。
- `docs/FIELD.md`（155 行）：A01–A13 现场执行单、独立检查与安装步骤（部分读取标题/执行单）。
- `docs/RELEASE.md`（24 行）：0.3.0 本地交接与发布前检查、未决项/不得发布边界。
- `docs/BUILTINS.md`（13 行）：内置插件示例、第二期插件未做。
- `docs/NETWORK.md`（23 行）：本地直连与可选中转边界及回环测试。
- `personal/evidence/task-dbc0aa779ab8/ACCEPTANCE.md`（145 行）：事项 100 逐项证据索引（N01–N08、P05/P07/P09），固定 `9e709d9` 基线、Mac `7264055`/Android `bed84ef` 只读记录、`9cc459b` 当前更新、P09 停用/联网/草稿复测。
- `personal/evidence/task-068da8869f93/RESULTS.md`：默认/实验五项 `#[ignore]` 审计、现签根/两包、44 顶层通过、PRD v0.9 当前状态表与具体阻塞。
- `personal/evidence/task-51a2f6b7c8dd/RESULTS.md`：P05 合成记忆替换/恢复。
- `personal/evidence/task-0d0add6e195d/RESULTS.md`、`task-e5a64a8617dd/RESULTS.md`、`task-bbd8f586b029/RESULTS.md`：P07 模拟鉴权、持久请求号、锚点迁移。
- `personal/evidence/task-baf4e3c74ea9/RESULTS.md`、`task-906cc6bff436/RESULTS.md`、`task-457b0be6c011/RESULTS.md`、`task-62573da8a674/RESULTS.md`、`task-aeb165eb6b57/RESULTS.md`、`task-169cef785a94/RESULTS.md`、`task-85badbc87ee3/RESULTS.md`、`task-52b471f4a7ed/RESULTS.md`、`task-94be3b354c1f/RESULTS.md`、`task-70ef976bdaa5/RESULTS.md`、`task-0dc76956a827/RESULTS.md`、`task-4fa6a0097dd9/RESULTS.md`、`task-ba4045bb649e/RESULTS.md`：P09/N06/N04/N07 相邻轮次。
- `personal/evidence/task-0133fcc15a66/RESULTS.md`、`task-1950819a40f7/RESULTS.md`、`task-e90e46a5eeee/RESULTS.md`：N07 节点/内存/调用限额与主动退出/接管。
- `personal/evidence/task-143a74a0d736/RESULTS.md`、`task-7acb4500b313/RESULTS.md`、`task-f17736b8fd57/RESULTS.md`、`task-3e584a018c3b/RESULTS.md`：N08 本地标题/离线改版/构建中断。
- `personal/evidence/task-80615a95d31b/RESULTS.md`、`task-a0b854a2883a/RESULTS.md`、`task-e96c89e9d370/RESULTS.md`、`task-0b7ffcbd7bd7/RESULTS.md`：N08 实验受保护激活事务/前向恢复/确认后继/回执丢失矩阵（均只读前部与关键节）。
- `personal/evidence/task-914e5052f3d6/RESULTS.md`（当前 HEAD `80b25f6` 新增）：六项离线跳过/version_fence 两配置 6/6、普通草稿选择调用点核对与 30 次 Rust 进程回放；生产接线/真机/跨端未验。
- `personal/evidence/task-4fa6a0097dd9/RESULTS.md` 等引用的 `personal/evidence/task-d4c94dd59161/native/tests/offline_model*` 源码、`personal/shared/README.md`、`personal/LINK_CONSENT_BOUNDARY.md` 通过文档引用核对，未逐文件通读。
- `docs/evidence/*.txt`、`personal/evidence/*/observed/*` 原始日志未逐份重读；本文件依据 RESULTS/ACCEPTANCE 中的汇总与原文引用。
- 只读参考（核心分支，用于 P 项定义与对照，非个人分支证据）：`/Users/gouzi/orca/workspaces/pawko/pawko-core-v09/docs/PLUGIN_V09_ACCEPTANCE.md`、`docs/P10_HOST_HANDOFF.md`。

## 6. 十行要点总结

1. 个人分支采集结束实测 HEAD `80b25f6`（2026-12-30 22:57；采集初读为父提交 `10cb333` 21:16，期间分支前进），分支内无 `shared/` 目录；共用核心通过 `37cb290`/`408a834`/`950cd0b`/`f2d4396`/`b7475404`/`11ae7d7` 等固定快照只读消费，个人侧共享 Rust 在 `personal/shared/`。
2. 个人分支只记录了 P05、P07、P09（均“部分”），P01–P04、P06、P08、P10 全为“本分支未记录/未验”，无任何 P 项可判整项通过。
3. P05：共享 `950cd0b` + 个人 `ExclusiveHost` 合成记忆实验，1/1 + 4/4；仅合成锚点/身份/权限，平台受保护锚点与生产记忆未验。
4. P07：共享 `f2d4396` 测试鉴权 + 请求号持久化 + `FileAnchor` 模拟迁移；四类拒绝零写、旧请求不重放已测；无真实鉴权/声纹/系统目录/抗回滚存储。
5. P09：隔离宿主 + 真实 NSH 0.11.1 Headless 覆盖联网增权策略拒绝、停用与迟到回调零写、处理器 2→0、真实在途调用、启动失败、批准更高版恢复/跨进程接管、保留回读，当前 HEAD `80b25f6` 又补六项离线跳过 6/6 与普通草稿选择调用点核对；但真实卸载重装、系统外发、事件订阅、OS 监听与平台身份/存储未验。
6. N01/N02：真实模型只产出受约束结构，TSX 与计算均人工；完整页面生成多次失败；固定三人手写/人工转译页在 Headless 与 Mac/Android 各自隔离安装有 300 元守恒证据，但非模型自主、非双端。
7. N03：页面规则有独立临时安装本地证据；个人输入仅两个本地合成内存包测试；两个独立 JVM 不同 Vault 用户可完成 Link 配对，反证无跨设备同人身份/授权，跨端个人输入关闭。
8. N04/N05：策略拒绝新增联网权（`capability approval mismatch`）与沙箱禁 IP 有证据；`c41c279` 探针发现 4 个适配器反例、`71bfd0b` 回归通过；均为合成权限/目录与真实 Engine 合成文件，无真实 OS/相册/真机。
9. N06/N07/N08：真实签名/验签/当前时间证书/Headless 单节点、16 MiB、50 ms 限额/启动失败/手写与测试模拟的恢复链有隔离证据；但信任根/身份/权限/审批/Head/回执为模拟，OS 配额、真机、真机断网重连、手机独立生成、平台防回滚均未验。
10. D01–D08 通过 8/8（JVM 模拟）；A01–A13 为 v0.3 历史双真机/AVD 记录（部分/未测）；M01–M06 为 macOS v0.7“未完成”部分记录；V01–V08、B01–B07 本分支未记录；真实 Mac/Android 隔离实窗与模拟器报告仅只读引用、未由个人侧复跑，且无 Mac+Android 联测。
