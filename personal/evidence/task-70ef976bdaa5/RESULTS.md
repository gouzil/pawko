# N08 / P09　两条历史待办与一次新修订

> 本页保留修复前的结果和错配证据。后续普通草稿宿主的修复和回归见 [PR 1 复验](../task-6b1e4c0a9d27/PR1_RESULTS.md)。

基线 `76730a8`。**两条历史待办连续重开仍可见。按宿主已选定且正确绑定的请求办理时，两条旧记录仍在，新修订启用一次。普通草稿的底层预览接口本身无法保证新请求的候选不会保存到旧 ID。** 故意将新任务的票、合规包和该包匹配的摘要一起送到旧 ID，Rust 返回成功，旧 ID 多了一个候选。错配阶段未发启用票，新增启用、启动、恢复意图均为零。会话领取入口明确拒绝错号。这个差异决定了本轮无法确认“旧请求绝不会复用新授权”。[错配对照](observed/boundary-list_mix.txt) · [三套数据库只读摘要](observed/readback.json)

## 原稿只读核对

第 21 章原文第 680 行、第 22 章第 773 行取自只读附件 `Pawko-PRD-v0.9.md`，条目标注原稿行号，SHA-256 为 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。第 21 章第 680 行、第 22 章第 773 行原文如下。

> N08  断开构建端，在手机改标题、请求新增交互，再恢复连接并重试  本地改名可用。需构建时保留草稿，恢复后只启用一次。手机独立生成另列证据
>
> P09  升级要求新增联网权限，拒绝后停用、卸载并重装  旧版可用或明确停用。无额外外发，无残留监听或重复触发。用户能核对数据保留情况

- 第 21 章续页 648、650、657–658 行要求加载前验证、增权需授权、失败保留可信版本和数据，构建端不可用时保留草稿并说明原因，调用时按任务和资源校验，撤权后核查已发动作。第 22 章 724 行说明停用与卸载对在途动作和数据选择的要求。
- 第 5 章 TASK-01 第 149–154 行允许待授权等任务拒绝或取消，也规定了已取消状态。第 21 章 N08 和第 22 章 P09 **未明确规定普通草稿列表须提供逐条取消操作**。通用任务可取消不能推导出本地列表可以代用户取消任一待办，未确认用户意图时保留原状态。
- 第 5 章 TASK-04 第 164 行和第 14 章 NET-02 第 402 行约束恢复动作。重开先查已有状态，未知结果不派发。第 22 章第 751 行的导出场景要求重连先查既有回执；它没有定义个人应用列表的消费顺序。

> **TASK-04　恢复与去重。** 断网可暂停依赖网络的步骤。重启、重复指令或切换执行方式时，先查已有结果。无法确认提交失败时提示“结果待核实，暂未重发”。
>
> **NET-02　换网保留进度。** 手机切换 Wi-Fi 和蜂窝网络时继续使用同一任务。重连先对齐状态，未收到确认的操作显示“待核实”。已接手且可独立完成的本地工作继续，依赖另一端的步骤等待。关闭中转时不得自动改走其他外部服务。

联网包签名通过，能力预览触发策略硬拒绝，未走到人工选择。第二条合法候选由测试宿主在准备前撤回启用票，预览记录仍在。两者都缺少用户本人明确拒绝和终态取消的证据。没有据此删除记录、标记已取消或推断用户偏好。会话状态需凭当前请求的读取票单独打开。普通草稿的可见性以宿主返回值为准，旧页实际保留说明见[签名拒增权与重开](../task-85badbc87ee3/RESULTS.md)及[此次拒绝现场](observed/deny.txt)。

## 追到实际入口

| 路径 | 已有调用契约 | 不能据此认定的行为 |
| --- | --- | --- |
| [普通 Rust 队列](../../shared/src/lib.rs#L604) | `enqueue` 持久化来源和摘要，冲突拒绝；[pending](../../shared/src/lib.rs#L643) 按当前用户与应用查询 `status='pending'` 并按 rowid 排序。返回 ID、来源和摘要，没有策略、撤票或用户选择字段。 | 未找到普通草稿原子领取、逐条取消和自动出队接口。列表返回值只代表宿主可读。读到多次不等于领取了多次。 |
| [会话队列](../../shared/src/conversation.rs#L160) | 会话与草稿共用请求表。`conversation::open` 需要保存好的请求号和当前票；[claim](../../shared/src/conversation.rs#L247) 在提交 claimed 后才交给闭包，按 ID 比对任务。会话正文不进入普通列表。 | 未见按 app 列出所有会话 ID 的接口。真实制品生成、确认与受保护激活另有契约，领取回调成功不等于已启用。 |
| [重开宿主](../../shared/src/exclusive.rs#L87)与[恢复版本](../../shared/src/recovery.rs#L698) | 主动恢复身份后旧世代票失效。`resume_recovery` 需要独立授权、请求、摘要、可信上下文及已准备意图或已有回执。默认分支的[会话保护条件](../../shared/src/recovery.rs#L117)也会阻止同应用存在未决会话时走普通启用路径。 | 宿主恢复权限状态本身没有选取待办的动作。旧普通请求不妨碍本次有效改版；未决会话的保护条件不能通过换普通 ID 覆盖。 |
| [独立 Python 草稿](../../drafts.py#L68)和[Versions.resume](../../versions.py#L101) | 旧版入口接收显式 request 与 connected。断开时返回 waiting，恢复需调用方传入签名包及权限，旧回执返回 already_enabled。旧库拒绝共享 Rust 受保护安装。 | 仓库内调用来自[定向测试](../../test_offline_resume.py)。它没有领取回调，授权回调只有用户、应用和操作，仍须宿主按请求核对证明。此次单独建库。 |

检索共享模块、实验宿主、原生端和 Python 调用点，未找到将普通列表自动转换为逐项领取的已接通消费者。Mac 与 Android 的会话接线限制见[会话边界](../../shared/CHAT_REQUEST_CONTRACT.md)。没有用测试循环模拟队首消费者，也没有实现联网调度或基于 pending 的重试。测试显式指定离线、查看、提交和重复回读时点。普通处理取真实列表返回的 ID，与前轮已有 build 4 模拟授权夹具匹配后才执行。会话的 ID 来自该安装的显式请求上下文。任何模型、推理或真实构建请求均未发出。

以下命令可从仓库根核对调用点。

```sh
rg -n '\.pending\(|conversation::claim\(|\.resume_recovery\(' personal -g '*.rs' -g '!**/evidence/**'
rg -n 'pending\(|\.resume\(|conversation::claim|personal_shared' mac android core tools -g '*.{rs,swift,kt,py}'
rg -n '\.pending\(|\.resume\(' personal -g '*.py' -g '!**/evidence/**'
```

本次直接引用 [历史独立 N08 改名、真手势与断开后回读](../task-143a74a0d736/RESULTS.md)，不把前次手工修改过的交互页、现场模型与本轮复用的签名固定页混为同一来源。旧应用启用前的映射、撤权重开与独立升级见 [基线完整报告](../task-52b471f4a7ed/RESULTS.md)。

## 两条历史记录加一个新请求

三套 Rust 安装分别现场签名、独立数据库与信任目录，复用冻结测试页。各安装均重放[4daa1f6 的初始拒绝](../task-85badbc87ee3/RESULTS.md)和 [76730a8 的撤权流程](../task-52b471f4a7ed/RESULTS.md)。旧记录为 `network-preview`（build 2 要求联网，策略拒绝）和 `preview-withdrawn`（build 3 合规，测试宿主在准备前撤票）。三套安装中的新 ID 同名以对照不同入口，彼此没有共享持久状态。构建号 2、3、4 同源但包摘要不同，build 3、4 与旧版能力一致。三个进程组都先重开拒绝现场，读原草稿，核查待处理及撤权记录。历史标题与输入保持合成值，日志省略源文、输入和提示词。

| 安装和阶段 | 已观察结果 |
| --- | --- |
| 普通草稿，9 个进程 | 两条旧项在前，新修订排第三。[离线入队](observed/install-list_offline.txt)后[重开只读](observed/install-list_read.txt)，列表保持三条。逐项尝试会话领取全部返回非法队列请求，各回调 0 次。旧 build 2、3 字节配新的受信摘要均失败。[显式选择列表返回的新 ID](observed/install-list_preview.txt)预览成功，仍为 pending，启用 0。 |
| 普通草稿，接续同一安装 | [恢复](observed/install-restore.txt)后旧版本可打开，沿用上轮合成 build 4 的独立模拟授权对照，仅匹配已选新项。原授权被撤的任务没有本任务许可。旧摘要拒绝；正确回执返回 true，立即重放返回 false。后两次新进程[重新核对](observed/install-check.txt)和[重复重开](observed/install-repeat.txt)均见两条旧 pending，无可继承启用票。build 4 激活一次、健康打开三次，build 2/3 激活和启动都是 0。标题与输入保留，新增草稿写入 0。 |
| 会话对照，7 个进程 | [断开入队](observed/chat-list_chat_offline.txt)后[重开只读](observed/chat-list_chat_read.txt)普通列表仍只显示两旧项，单独打开第三项才可见 chat_pending。每项普通草稿用自己的生成票均无回调。新会话票配两旧 ID 均报 request scope mismatch，原世代会话票重授权后也失效。[首次显式领取](observed/chat-list_chat_claim.txt)收到一条合成回调，重开后[再次显式核对同一领取](observed/chat-list_chat_repeat.txt)返回 false、发送 0。新项维持 chat_claimed。普通预览接口拒绝处理该会话，启用 0。未向用户宣称已完成。 |
| 混配负对照，5 个进程 | 在全新安装中先从真实列表读到三个 ID。新任务票、原两个包和新摘要不相符时均拒绝。再由测试调用方故意将新包与其正确摘要一起错配到第一条旧请求，出现旧 ID 的合规 build 4 候选。联网 build 2 本身未写入候选，启用票、恢复意图和新增启用全部为 0。[原失败](observed/red-first-list_mix.txt) · [现场复现](observed/boundary-list_mix.txt) |
| 传统 Python，三个独立进程 | [离线列表](observed/legacy-offline.txt)三条 waiting，预览 0。重开后按预置对照分别核验联网能力不符、旧候选缺启用许可、旧回调不匹配新请求的构建证明。新 ID 单独使用与上轮同范围的合成宿主许可并启用一次。[恢复](observed/legacy-restore.txt)后两旧 ID 仍在，重复回读先核实版本，重复请求返回[already_enabled](observed/legacy-repeat.txt)，草稿相同。仅传入 connected 布尔值，未接触网络。 |

### 能否保证旧请求用不到新授权

会话接口在 [check_context](../../shared/src/conversation.rs#L38) 强制任务号等于请求号。普通 [preview_candidate](../../shared/src/recovery.rs#L176) 校验票据当前范围、动作、应用、包摘要、信任与能力；[普通队列校验](../../shared/src/recovery.rs#L117)再查传入的请求以及保存来源的摘要。两段校验没有独立证明“这个包是为此请求构建的”。本夹具的普通记录来源完全相同。在隔离错配试验中，测试宿主故意违反了[既有宿主证明责任](../../shared/README.md#L31)，改了请求 ID 却继续提供另一请求的有效包和摘要。原始接口没有第二次拒绝这一组合。新票的授权动作仅为预览。未对混配记录调用准备或启用，也无法凭此断言真实启用会成功或必然被拦截。

现有普通调用可让同一任务名覆盖多个请求，例见 [version_fence 测试](../../shared/tests/version_fence.rs#L25)使用固定视图任务，以及 [ExclusiveHost 夹具](../../shared/src/exclusive.rs#L307)使用固定 task。普通接口只收到宿主提供的 SHA-256，缺少可对请求号独立核验的构建证明，也未给出普通草稿 task 必须等于请求号的统一契约。强制所有入口采用会话的等值规则会改动现有调用条件。本轮保留失败，未改策略、队列数据和生产接口。**正式加载前仍需在可信宿主验证实际请求、批准范围、来源和包摘要的绑定**。旧项能被列表反复读出，本轮显示它们未阻挡显式办理新请求；缺少真正的自动领取器，无法验证只取首项的实现、长期饥饿或平台调度公平性。

## 原始失败和边界

1. [错配原断言](observed/red-first-list_mix.txt)尝试要求普通接口自行拒绝，结果 1 失败。复测保留独立安装，打印原始返回和候选实际归属；该观测计入复测进程数，跨任务拒绝这一更强断言依旧未通过。
2. [重复启动负对照](observed/red-batch01-check.txt)把同一启动尝试号 `check` 再次交给启动接口，唯一键冲突。修正测试编排后第二次重开使用独立尝试号 `repeat`，同一修订的重复恢复仍使用原请求和摘要。同一构建启动三次与启用一次分别统计。
3. 配置 Python 独立对照时，首次沙箱规则参数错误，第二次解释器未能启动。最终保留远端 IP 禁令、Java 工具禁令与临时目录写入范围。另有日志路径与检索正则书写错误，以 readback.json 和原始记录复核。

## 离线重放与证据

基线、完整复测在工作区根分别执行。父目录已清理，重跑可先 `mktemp -d /private/tmp/n08-p09-local.XXXXXXXX` 并替换下方父目录。本次构建由上一轮锁定入口完成，测试签名按当前时刻验证。

```sh
personal/evidence/task-52b471f4a7ed/run.sh /private/tmp/n08-p09-local.QSjvbUSF/base
personal/evidence/task-70ef976bdaa5/run.sh /private/tmp/n08-p09-local.QSjvbUSF/verified
```

- [入口](run.sh)与[普通队列夹具](../task-d4c94dd59161/native/tests/offline_model/queue_review.rs)、[会话和列表对照](../task-d4c94dd59161/native/tests/offline_model/offline_list.rs)、[独立 Python 入口](legacy.py)。Cargo 使用 `--offline --locked`，Rust 按 `--ignored --exact signed_pages_without_model --nocapture` 精确选择。原始[基线 8 个进程](observed/base-summary.txt)通过。本轮[复测 21 个 Rust 进程及 3 次 Python 调用](observed/verified-summary.txt)完成，每个 Rust 测试进程 1 通过、0 失败、0 忽略，按名称过滤另一个模型测试。混配反例见上，未跑全量测试。上述分母包含复用的前置场景。
- [依赖](observed/dependencies.txt)、[可执行文件及锁文件与动态库](observed/artifacts.txt)、[文本映射抽样](observed/process.txt)、[测试沙箱](observed/install-sandbox.txt)、[签名核验器依赖](observed/verifier-tree.txt)与[核验器产物](observed/verifier-artifacts.txt)。Rust 及 NSH Headless 在本机真实运行，Python 独立安装用 Rust 签名核验器。三套 Rust 安装复用同一原生二进制，沙箱禁远端 IP，执行限制到测试二进制，构建离线锁定。依赖、产物与首进程抽样未见 Java、JVM 或 JNI。进程抽样不构成全系统审计。日志仅保留测试段，未归档包、密钥、草稿正文或安装数据库。
- N08 只验证本机合成数据、旧版输入与宿主标题保留、回执重复和已有模拟审批夹具。手机改名、真机构建独立生成、真实换网与平台等待提示未验。P09 只覆盖策略拒增权、模拟撤票、旧版及保留回读。真人拒绝、逐项取消、系统级外发、停用卸载重装和资源释放仍待验证。未触发真实模型或常规加载，跨端个人输入、同步和外发保持关闭。

清理前用只读连接核对三套安装的草稿输入摘要与撤权前一致。归档中的主机程序、包、固定源码与锁文件摘要已逐项重算。编译未优化测试时链接器报告 `__eh_frame` 过大，可能影响异常展开性能；本轮没有计量性能。

清理前核对原始日志、启用记录和包摘要后，已删除本轮唯一临时父目录及其子安装、临时签名包、构建目标和试跑，共 18,615,612 KiB（约 17.75 GiB，按 du -sk）。保留原工作区未跟踪的 Python 缓存目录、固定输入、离线工具链和证据。
