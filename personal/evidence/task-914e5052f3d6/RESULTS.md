# 离线补测与普通草稿宿主调用核对

基线 `10cb333`，只在个人应用原目录操作。与 `f415d32` 的 `personal/shared` 无差异。两种配置下逐名补跑均为 **6/6**。当前接入的普通草稿选择流程均使用已有的宿主核对，本轮仅补证据。

## 忽略项的统计口径

[旧脚本](../task-068da8869f93/run.sh) 使用 `--lib`。本轮[两组日志](observed/cases.txt)按配置逐名对照[旧默认](../task-068da8869f93/observed/shared-default.log)和[旧实验](../task-068da8869f93/observed/shared-experimental.log)，各 17 通过、0 失败、5 忽略。[上轮全目标日志](../task-94be3b354c1f/observed/shared.txt) 还列出 [version_fence](../../shared/tests/version_fence.rs#L54)，此集成测试在两个提交中都存在。另有需显式启用 offline-model-test 和 startup-test 的目标，均在本次两种配置之外。各列为一次顶层精确匹配，子进程另起测试不重复计数。

| 测试 | 默认 | experimental-build-activation |
|---|---|---|
| `exclusive::tests::failed_marker_owner_crash_and_takeover` | 通过 | 通过 |
| `handoff::tests::host_dispatch_saved_revision_and_denial` | 通过 | 通过 |
| `handoff::tests::selected_inputs_between_independent_installations` | 通过 | 通过 |
| `handoff::tests::target_version_and_local_rule_without_input_transfer` | 通过 | 通过 |
| `recovery::tests::host_plan_restart_and_concurrent_recovery` | 通过 | 通过 |
| `version_fence::old_view_after_upgrade` | 通过 | 通过 |

- 前五项沿用 [离线计划签名](../task-068da8869f93/run.sh) 的两个合成目录，生成临时根及发布证书。签名后核对解包源码和 [NSH 验签结果](observed/official-verify.txt)，预编译字节码面向另一运行时。缺计划、证书过期两个负对照各按预期退出 101。[有效期及摘要](observed/receipts.json)
- 第六项在新目录复用两版固定源码及 [能力声明](observed/fixed.txt)，每次用例内部重新签名，两个安装目录独立。旧票、混票、待处理写入与新增网络能力被拒，新页面保留输入，重复启用返回 false。[默认](observed/fence-default.txt) · [实验](observed/fence-experimental.txt)

## 从选择到预览

| 边界 | 实际调用 |
|---|---|
| 正式 | [共享预览](../../shared/src/recovery.rs#L176) 按票据、包摘要、普通请求、验签与已有候选检查。页面公开动作是分账读写。没有找到正式端从普通队列选择请求再接收构建回调的调用。请求与独立构建证明的绑定仍由宿主负责。 |
| 隔离普通草稿 | [拒绝](../task-d4c94dd59161/native/tests/offline_model/retention.rs#L345)、[重试、撤回与恢复](../task-d4c94dd59161/native/tests/offline_model/queue_review.rs#L49)、[离线列表](../task-d4c94dd59161/native/tests/offline_model/offline_list.rs#L172) 均经过 [dispatch、select、deliver](../task-d4c94dd59161/native/tests/offline_model/draft_preview.rs)。恢复按选中 ID 取回执，预览使用回执摘要。未找到第二个仍自行配对的已接入普通选择宿主。 |
| 直接调用及历史用例 | [初装与固定包循环](../task-d4c94dd59161/native/tests/offline_model.rs#L921)、[旧页面升级和故障恢复](../task-d4c94dd59161/native/tests/offline_model/view.rs#L374)、共享库单测、集成测试及历史事务探针直接指定请求、包和摘要。资源上限探针列出 GOOD 的任务，预览使用独立 ACT_APP。它们没有从普通草稿列表接收交付。旧版 [Versions](../../versions.py#L55) 由独立验据回调核对请求和包，[历史重放](../task-70ef976bdaa5/legacy.py#L15) 预先指定对应表。 |
| 会话 | [独立认领](../../shared/src/conversation.rs#L247) 和 [列表负对照](../task-d4c94dd59161/native/tests/offline_model/offline_list.rs#L127) 使用请求范围。普通项回调 0，会话首次 1、重开重复 0，普通预览拒绝会话请求。 |

[本轮回放](observed/replay.txt) 包含 30 次隔离 Rust 测试进程与 3 次独立历史存储回放。[混配与正常恢复](observed/mix.txt)中两份普通请求共享任务和来源，且任务与请求号不同。旧 ID 配新包、新 ID 配旧包、旧会话票均被拒。缺记录及请求、范围、来源、基版、目标、版本、包摘要八种故障均保持请求、草稿、候选、恢复意图、启用、当前版本、启动记录快照一致。旧 build 3 候选保留，错配无新增候选或启用。独立正常安装预览后启用增量 0，模拟批准后 build 4 启用一次，重复恢复为 false。两个旧项仍待办，标题保留，草稿额外写入 0。[数据库回读](observed/readback.json)

## 复跑与边界

在原工作区根目录执行 `bash personal/evidence/task-914e5052f3d6/run.sh`。依赖既有离线 Cargo 缓存、固定构建目录、旧过期负对照、原 NSH 工具和 macOS 沙箱。脚本按次新建私有目录并在退出时清除。首次分段执行保留以下日志，随后[完整脚本复跑](observed/rerun.txt)退出 0。两次执行的签名、进程号和临时路径各自独立。

[环境](observed/environment.txt) · [依赖和进程摘录](observed/runtime.txt) · [共享库](observed/binary.txt) · [签名器](observed/signer-binary.txt) · [版本围栏](observed/fence-images.txt) · [隔离宿主](observed/artifacts.txt) · [映射抽样](observed/process.txt) · [验签器](observed/verifier-artifacts.txt)。Rust 与 NSH Headless 使用固定合成页面，Cargo 离线锁定、沙箱拒绝远程 IP，抽样、依赖和产物未见 Java/JNI/JVM。进程采样可能漏掉短进程。rust-objcopy 因缺 libLLVM 剥除调试信息时报警，测试二进制均正常运行。

批准、构建分配和请求选择由隔离夹具模拟。正式加载、联网、跨端个人输入与账号接入保持关闭。未验正式宿主、真机、真人批准、外部构建服务、受保护回执存储、在线模型与跨端调度。
