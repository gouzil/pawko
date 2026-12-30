# N08 连续业务验收：一次从创建、离线改标题、真实模型改版到受保护启用的隔离链路

基线 `40aca4b`，独立工作树 `gouzil/pawko-n08-acceptance`。本任务只新增测试、固定输入副本与观测证据，**未修改任何产品源码**，未改动原工作区、其他工作区或其未提交改动。所有安装、密钥、草稿、输入与批准记录均为合成数据；未使用真实账号、真实用户数据或真实系统授权。

## 可复跑命令与结果

```sh
personal/evidence/task-6b1e4c0a9d27/run.sh "$PWD/build/task-6b1e4c0a9d27-out"
```

输出目录必须是仓库 `build/` 下不存在的新目录。脚本先核对固定模型、`llama-server` 的 SHA-256、NSH 源码 HEAD `9b9260cd8ce04e797729e424c6188f79715bce85`、`nsh`/TypeScript 工具和内存余量（≥30%）。离线 Cargo 缓存优先用 `PAWKO_CARGO_HOME`；默认 `$PWD/build/task-f77315418bd4-cargo` 不存在时，脚本从原工作区 `build/task-f77315418bd4-cargo` **只读复制**一份到本工作树 `build/`（本轮清理后已用该回退路径从零验证成功），再用独立 target 编译；编译阶段在禁 IP、禁 Java/JDK 工具链的 `sandbox-exec` 下运行。测试父进程负责真实模型调用、Docker 离线构建、签名/验签与文件 Head；页面阶段由子进程以 `sandbox-exec` 拒绝 IP、仅允许执行当前测试二进制、读写仅限合成输出目录后运行真实 NSH Headless。测试不启动或使用 42615/42616 端口，模型 worker 只开临时回环端口并只接收两条固定合成提示和首版模型结构。

本轮复跑结果：`N08_FLOW_OK .../build/task-6b1e4c0a9d27-out`，集成测试 1 passed（70.67 秒）。首次运行因外层 `sandbox-exec` 阻断 Python→llama-server 回环、误把首次创建放进会话队列、以及测试夹具缺 `view-revision.json` 而失败；这些是本轮测试脚本问题，已修正后重跑，未据此改动产品代码。

## 实际完成的连续业务流程

| 步骤 | 实际行为 | 观测证据 |
| --- | --- | --- |
| 1 创建 | 本地真实 MiniCPM-o 4.5 Q4_0 + llama-server 生成首版结构化计划（第 1 次输出成员 ID 不合规被 worker 拒绝，第 2 次接受），人工 `plan_host_compile.py` 转译为受审 TSX；NSH 0.11.1 在无网络、只读根、非 root、1g/2cpu 的 Docker 容器中 `nsh check` + `nsh build`，父进程独立签名/验签。首版走**普通草稿队列**：`save_draft` → 普通 `enqueue("create")` → 错摘要预览拒绝 → `preview_candidate` → `prepare_recovery` → `resume_recovery` → `reopen_version`。真实 Headless 完成 13 次宿主回调，三次拖动将 `[10,10,10]` 调为 `[5,6,7]`，金额合计 30000 分，图形宽度随拖动变化。 | [model-create.json](observed/model-create.json)、[build-1.log](observed/build-1.log)、[view-create.json](observed/view-create.json)、[flow.log](observed/flow.log) |
| 2 调整比例、保存重开 | 创建页第三次拖动后的输入 `[5,6,7]` 与金额由 Rust 计算并写入草稿；随后真实 Headless 重新打开 build 1，首次回调恢复相同输入，再拖动第一位到 `[4,6,7]`，金额 `7059/10588/12353`，合计 30000 分。 | [view-offline.json](observed/view-offline.json)、[readback.json](observed/readback.json) |
| 3 模拟构建端离线、改标题、提交需重建需求 | 不调用模型或构建器。普通 `rename_draft` 改标题为 `旅行分账（离线草稿）`（空标题与无写票均拒绝）；草稿源仍是 build 1 TSX，输入保留。`conversation::enqueue("revision", REVISE, base={build:1, sha256:v1})` 首次 true、重复 false，`conversation::open` 为 `chat_pending`。另造两条普通旧待办 `legacy-network-preview`、`legacy-preview-withdrawn` 并确认幂等。 | [flow.log](observed/flow.log)、[readback.json](observed/readback.json) |
| 4 离线旧页可用、数据与待办保留 | 丢弃宿主后重新取得排他宿主：旧 build 1 仍能 `reopen_version` 并运行真实 Headless 离线页（2 次回调，`[4,6,7]`），无需网络/构建端；草稿标题、build 1 源、输入、`chat_pending` 与两条普通 `pending` 均在。普通 `pending()` 只返回两条旧项，**不包含会话请求**。 | [flow.log](observed/flow.log)、[view-offline.json](observed/view-offline.json) |
| 5 退出重开、恢复构建端、处理待办 | 新进程重新授权：撤 `conversation.generate` 时领取被拒且不回调；恢复并重新发同任务票后，`conversation::claim` 只触发一次模型调用；重复 claim 返回 false、不回调。worker 以首版已接受原始结构为前文生成改版（1 次接受，标题 `旅行费用分摊`，儿童默认半份 `[10,10,5]`），父进程编译/离线构建/签名 build 2 并验签。 | [model-revision.json](observed/model-revision.json)、[build-2.log](observed/build-2.log)、[plan-link.json](observed/plan-link.json) |
| 6 构建、验签、预览、独立模拟批准 | 坏摘要预览被拒、篡改签名的包报 `the signature does not verify`，均不产生候选、不改 Head/当前版本/信任下限。独立子进程读取只读数据库后生成文件式模拟批准记录（版本 1，绑定安装、请求摘要、基包 build 1、候选 build 2、输出摘要、能力摘要与操作摘要），写入独立 Head 目录并记接受历史。`preview_experimental`（重复幂等）、`prepare_experimental` 后当前版本仍为 build 1。 | [approve-report.json](observed/approve-report.json)、[head/decision.json](observed/head/decision.json)、[flow.log](observed/flow.log) |
| 7 新版只生效一次、原数据保留 | 准备后撤 `version.enable` 时激活被拒（`stale or denied`），Head、发布记录、信任下限、当前版本、激活行均不变。恢复并重发票后 `activate_experimental` 返回 true；`inspect_readonly` 为 `Confirmed{version:3,build:2}`；重复激活返回 false、`recover_experimental` 为 `Confirmed{fence_changed:false}`、无新发布。新 Headless 以受保护 `begin_start_experimental` 打开 build 2：首次回调恢复 `[4,6,7]`，运行中撤销 `draft.write` 的在途拖动得到 `Update denied` 且被拒；再次退出重开仍恢复 `[4,6,7]`、1 次回调。标题仍为离线草稿标题，输入/金额未丢。 | [view-revision.json](observed/view-revision.json)、[view-reopen.json](observed/view-reopen.json)、[head/publishes.log](observed/head/publishes.log) |
| 8 构建失败旧版仍可用 | 用改版计划生成 build 3 TSX，向 `source-fail/App.tsx` 追加真实语法错误，NSH `nsh check` 真实失败（exit 1，`TS1109 Expression expected`），不产出 `v3.nshpkg`，Head 指针仍为 3、信任下限 2、当前版本 2、改版激活行仍 1。真实 Headless 重新打开 build 2，拖动第二位 `[4,6,7]→[4,7,7]`，金额 `6667/11667/11666`，标题/最新输入保留。 | [build-failure.log](observed/build-failure.log)、[view-after-failure.json](observed/view-after-failure.json) |
| 9 后续后继的失败边界 | 另行构建/签名 build 3 并由模拟批准记录版本 4；`handoff_experimental` 发布批准并落 `chat_handoff→chat_claimed`（候选 1、当前仍 build 2、信任下限 2）。`preview_experimental`/`prepare_experimental` 后撤 `version.enable`，激活被拒；Head 保持版本 4，无 pending/confirmed 发布，build 3 激活 0，标题/输入保留。**但一旦批准记录已发布，旧 build 2 的受保护与默认重开都被拒（fail-closed）**：受保护重开报 `activation outcome unconfirmed`，默认重开报 `confirmed experimental activation requires protected reopen`；旧页在该状态下不可启动。 | [flow.log](observed/flow.log)、[readback.json](observed/readback.json)、[head/accepted.log](observed/head/accepted.log) |
| 10 首次会话创建的接线缺口 | 在独立干净安装中先 `conversation::enqueue("gap-create")` 并 `claim`：状态停在 `chat_claimed`；同 app 普通 `preview_candidate`/`prepare_recovery` 均报 `conversation build authority unavailable`；受保护预览报 `protected head unavailable`；信任下限为空。40aca4b 没有受保护首次创建入口，故主流程首版只能走普通队列。 | [summary.json](observed/summary.json) `first_create_gap`、[flow.log](observed/flow.log) |

## 普通草稿队列与会话请求的实际接线

- 两套入口共用 `requests` 表，但状态机不同：普通队列 `Service::enqueue/pending` 只使用 `pending`（成功启用后变 `enabled`）；会话队列 `conversation::enqueue/open/claim` 使用 `chat_pending → chat_claimed → enabled`，会话正文是 canonical JSON（`kind: personal.conversation.v1`）。
- `Service::pending` **只返回 `status='pending'` 的行**；会话请求不在普通列表中，必须知道请求号并用带 `conversation.read` 的票调用 `conversation::open` 才能看到 `chat_pending`/`chat_claimed`。本轮实测两条普通旧待办始终留在列表前两位，离线、恢复、改版、后续交接期间均未删除或改变；普通待办不阻塞显式办理会话请求。
- 普通 `preview_candidate`/`prepare_recovery`/`resume_recovery` 通过 `require_nonconversation_request` 拒绝会话请求，且同 app 只要存在未决 `chat_*` 行也会拒绝普通预览/准备（`conversation build authority unavailable`）。因此首次创建一旦进入会话队列就无法由现有入口启用，还会堵住该 app 的普通路径（见步骤 10）。
- 未发现把普通待办列表自动转换为逐项领取/调度的消费者；`resume_recovery` 只恢复已选定的候选/请求，不挑选待办；也没有逐条取消接口。用户可见性方面：普通待办由 `pending()` 返回，会话待办只有显式 `conversation::open` 返回，宿主必须自行呈现；本轮没有新增产品策略或删除任何旧待办。
- 旧的普通预览接口仍不校验请求 source 与构建包/摘要的对应（`task-70ef976bdaa5` 的错配对照已记录，开发人员未提交修复负责）。本轮首装传入真实 build 1 包及其真实摘要，未重做错配利用；受保护路径由独立 Head 批准记录绑定请求摘要、基包、候选包、输出与能力。

## 计数（本轮最终复跑）

| 项目 | 次数/值 | 说明 |
| --- | --- | --- |
| 真实模型调用 | 创建 2 次（1 次校验拒绝 + 1 次接受，17.40s + 24.91s）；改版 1 次（18.71s，接受） | 模型只输出受限 JSON；TSX 由人工模板转译，不是模型写 TSX。`create_model_invocation_marker=1`、`revision_model_callbacks=1`。 |
| 真实 NSH 构建 | 成功 3 次（build 1、build 2、build 3）；失败 1 次（`source-fail` 的 `nsh check`，exit 1） | 均在无网络、只读根、非 root Docker 容器中；build 3 只用于后续交接失败边界，未激活。 |
| 预览/候选 | create 候选 1；revision 候选 1；revision-three 候选 1 | 坏摘要与坏签名均 0 候选。 |
| 模拟批准记录 | 2 条（版本 1 绑定 build 1→2；版本 4 绑定 build 2→3） | 文件式测试 Head，不是真实系统/平台批准。 |
| 启用（激活） | create 1；revision 1；revision-three 0 | 重复激活 false；`recover_experimental` 未产生新发布；改版后撤权/撤票激活 0。 |
| Head 发布 | provision 1（v1 approved）、pending 1（v2 activation_pending）、confirmed 1（v3 confirmed）、handoff 1（v4 approved） | 最终 Head 指针版本 4；信任下限 2；当前 build 2。 |
| 失败/负例 | 真实构建失败 1；错误摘要预览 2 次（普通首装、受保护改版）；坏签名包 1；空标题/无写票改名各 1；撤 `conversation.generate` 1；准备后撤 `version.enable` 2（build 2 与 build 3） | 均未推进信任下限或产生未授权激活。 |
| 历史普通待办 | 2 条保留（`legacy-network-preview`、`legacy-preview-withdrawn`） | 全程 `pending()` 可见、顺序不变；未删除、未标记取消、未自动处理。 |

## 发现的问题、已做与未做的修复

1. **首次会话创建无受保护入口（产品接线缺口，未修）**：40aca4b 的受保护实验路径要求已有确认版本、Head 前驱与相邻版本，普通恢复路径又拒绝会话/`chat_*` 请求。`conversation::enqueue("create")` 会留下无法领取完成、无法取消的 `chat_claimed`，并阻断同 app 普通启用。本轮没有自行增加产品策略或修改源码，主流程首版走普通草稿队列；建议后续补“首次会话创建”的受保护入口，或明确产品首版创建路径与恢复/取消语义。
2. **两条历史普通待办不阻塞新会话请求，但用户可见性取决于宿主**：`pending()` 只列普通待办；会话待办需 `conversation::open`。建议后续在宿主统一呈现两类待办并明确“结果待核实/待处理”文案；是否允许逐条取消需产品定义，本轮未新增。
3. **普通预览不绑定请求与构建结果（旧缺口，未修）**：本轮未利用错配，沿用真实包与真实摘要；受保护路径已绑定。建议继续由开发人员完成已记录的修复。
4. **改版后草稿 `source` 随当前页回调更新为 build 2 源**：标题与个人输入保留；升级前离线阶段 `source` 保持 build 1 源。该行为来自 `page::handle` 用当前可信页面源保存，不是数据丢失，但“草稿源固定为旧版”不应作为验收假设。
5. **页面渲染标题不等于宿主本地标题**：离线改名只改 `drafts.title`；页面内标题来自模块 TSX 文本（build 1 `旅行分账`、build 2 `旅行费用分摊`）。真实页面截图/文本显示模块标题，宿主标题需由宿主 UI 呈现；本轮未实现原生标题栏，仅验证数据库与回调保留。
6. **后续批准已发布但激活失败时旧版不可用（fail-closed，未改）**：build 3 的 `handoff_experimental` 已把 Head 推进到批准版本 4 后撤权，旧 build 2 两种重开均被拒，虽然当前版本/数据/输入仍在且 build 3 未激活。这与既有“批准发布丢回执即持久阻断”的设计一致，但会使用户暂时失去旧页入口；建议产品定义此状态的明确停用/恢复提示与人工处置流程。真实构建失败（未进入交接）时旧版完全可用，已单独验证。
7. **本轮测试脚本自身问题已修**：外层沙箱阻断回环、首次创建误入会话队列、缺失中间视图 JSON、build 3 转译脚本限制等；均为测试夹具问题，不是产品修复。

## 未验证项与边界

- **真实手机/真机断网重连**：只在 macOS 上用 `sandbox-exec` 拒绝 IP 模拟构建端不可用；未验证手机 Wi-Fi/蜂窝切换、系统网络等待提示或平台自动重连。
- **手机独立生成/构建**：模型与 NSH 构建都在 Mac 上；build 3 由本机任务脚本生成，未在手机生成或构建。
- **真实系统授权/批准/平台信任锚/防回滚**：批准记录、文件式 Head、接受历史、撤权与回执均为合成测试夹具；没有真实用户批准 UI、系统权限弹窗、真实凭据、硬件密钥、平台防回滚或断电/磁盘重排。
- **正式动态加载与原生 AppView**：测试通过验证后的源码 `Bundle::source` 启动真实 Headless，并经 `HostChannel` 回调 `page::dispatch_json`；未直接加载原始 `.nshpkg`，未开放正式动态加载。
- **页面规则复用 vs 个人输入跨设备**：N03 的页面规则复用已有历史证据；本轮未做跨设备个人输入传输/同步（保持关闭），未验证换人隔离的真机表现。
- **P09 真实卸载/重装/资源清理/真人拒绝**：本轮不涉及；已有证据见 `task-70ef976bdaa5` 与 `task-85badbc87ee3`，仍缺真人拒绝、逐条取消、真机外发审计和系统资源释放。
- **普通预览绑定修复**：由开发人员未提交改动负责，本轮未合并、未验证其修复。
- 模型只生成固定 schema 的受限计划；布局/交互由人工模板决定，不能证明模型可自由生成任意 TSX/手势/计算规则。NSH 0.11.1 在 Docker 中运行，非 Android 真机运行时。

## N01–N08 与 P05/P07/P09 核对摘要

| 项 | 当前证据与状态 | 边界/未验证 |
| --- | --- | --- |
| N01 | 本轮合成主对话请求 + 真实本地模型 + 真实 Headless 创建/改版/重开；历史 `7acb`。**部分通过（隔离）**。 | 非生产主对话/两端真实 Pawko 安装；未测两端版本记录与真机打开。 |
| N02 | 本轮 300 元整数分账、拖动金额/图形变化、总额守恒；历史 `d4c94` 的 30001 分与余数规则。**部分通过（隔离）**。 | 非真实账本、任意布局/规则或真实设备性能。 |
| N03 | 页面规则复用：历史 `d4c94` 独立空安装得到儿童半份规则；本轮改版保留本机输入。**页面规则复用部分通过；个人输入跨设备未验且保持关闭**。 | 未配对真机、未传输个人输入/账目、未验证真实换人隔离。 |
| N04 | 本轮页面阶段禁 IP、宿主策略/无联网能力；历史 `85bad` 拒绝新增联网 hosts。**部分通过（隔离）**。 | 无真实 OS 权限弹窗、原生能力拒绝或真机网络审计。 |
| N05 | 本轮运行中撤 `draft.write` 在途回调拒绝；历史 `906` 撤权/恢复。**部分通过（隔离）**。 | 未覆盖相册导出/目录/系统权限撤销真机场景。 |
| N06 | 本轮坏摘要、坏签名、准备后撤权、旧版回退保护；历史 `a0b`/`e96c`/`0b7`/`806`。**部分通过（隔离）**。 | 真实构建端、受保护生产 Head/批准、平台防回滚、断电未验；后续批准后旧版 fail-closed 见发现 6。 |
| N07 | 本轮真实 Headless 运行与回调，但未测限额耗尽/并发/语音打断；历史 `195`/`e90`。**未充分验证**。 | 真机性能、语音、并发任务、平台资源限制。 |
| N08 | 本轮连续完成：创建→拖动保存→离线改名/排队/旧页可用→恢复真实模型改版→构建验签→独立模拟批准→受保护一次启用→重开保留→真实构建失败旧版可用→后续交接失败边界；`7acb`/`f177`/`3e58`/`a0b`/`e96c`/`0b7`/`70ef` 提供历史补充。**核心隔离流程通过；生产/真机未通过验收**。 | 无真实手机断网重连、手机独立生成、真实系统批准/平台信任锚、正式受保护首装；首次会话创建缺口与宿主可见性待产品处理。 |
| P05 | 历史 `51a` 等；本轮未新增真实系统授权证据。**模拟/隔离**。 | 真实用户授权与平台策略未验。 |
| P07 | 历史 `0d0a`/`e5a6`/`bbd8`；本轮未新增。**模拟/隔离**。 | 真实设备/权限撤销/外发场景未验。 |
| P09 | 历史 `85bad`/`169`/`52b4`/`70ef` 覆盖策略拒增权、模拟撤票、旧版/数据保留；本轮补充两条旧待办不阻塞与旧版失败保留。**部分通过（隔离）**。 | 真人拒绝、逐条取消、真机外发审计、卸载重装、系统资源清理、数据保留选择未验。 |

## 证据文件

所有证据均在本任务目录内，供只读核对：

- [observed/flow.log](observed/flow.log)：完整运行日志、阶段标记、模型/构建/负例输出与最终摘要。
- [observed/summary.json](observed/summary.json)：计数、哈希、最终标题/输入、首次创建缺口结果。
- [observed/readback.json](observed/readback.json)：最终安装数据库与 Head 的只读回读（草稿、请求状态、候选、激活、尝试、交接、意图、发布/接受历史）。
- [observed/model-create.json](observed/model-create.json)、[observed/model-revision.json](observed/model-revision.json)：两次真实模型调用的原始尝试、校验错误、耗时、token 用量与计划。
- [observed/v1.nshpkg](observed/v1.nshpkg)、[observed/v2.nshpkg](observed/v2.nshpkg)、[observed/v3.nshpkg](observed/v3.nshpkg)、[observed/root.pub](observed/root.pub)、[observed/build-1.log](observed/build-1.log)、[observed/build-2.log](observed/build-2.log)、[observed/build-3.log](observed/build-3.log)、[observed/build-failure.log](observed/build-failure.log)：构建产物、公开根与真实失败日志。
- [observed/head/](observed/head/)：模拟独立 Head 的指针、批准决定、四条不可变记录、发布日志与接受历史。
- [observed/view-create.json](observed/view-create.json)、[observed/view-offline.json](observed/view-offline.json)、[observed/view-revision.json](observed/view-revision.json)、[observed/view-reopen.json](observed/view-reopen.json)、[observed/view-after-failure.json](observed/view-after-failure.json)：真实 Headless 各阶段回调输入、金额、渲染文本与撤销拒绝结果。
- [observed/install/state.sqlite](observed/install/state.sqlite)：最终合成安装数据库副本。
- [observed/approve-report.json](observed/approve-report.json)、[observed/plan-link.json](observed/plan-link.json)、[observed/compile.log](observed/compile.log)：模拟批准摘要、模型原始计划与构建计划绑定、编译日志。
- [native/tests/n08_flow.rs](native/tests/n08_flow.rs)、[native/tests/n08_flow/flow_view.rs](native/tests/n08_flow/flow_view.rs)、[native/tests/n08_flow/head_files.rs](native/tests/n08_flow/head_files.rs)、[compile_plan.py](compile_plan.py)、[run.sh](run.sh)：可复跑测试与任务专用转译/脚本。

本轮自建 `build/task-6b1e4c0a9d27-target`、`build/task-6b1e4c0a9d27-out` 与复制的离线 Cargo 缓存已在提交前清理（观测证据已先复制到本任务 `observed/`）；历史任务证据、原工作区未提交改动、固定模型/工具链与历史缓存未动。
