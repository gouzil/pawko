# 事项 100 · N01 首次对话启用的双进程恢复

个人基线 `62472a113b832f3505740f452db23b872e1b4e2e`。同一隔离安装、同一首次对话请求 `base`，三个场景各有两进程实际重叠。缺批准回执时两进程均拒绝，取得回执后两次只读核对均成功。启用已落盘而确认未落盘时，一个进程恢复确认，另一个被原独占锁拒绝。累计独立模拟批准 1、启用 1、接受确认 1，重开草稿写入增量 0、重建 0。个人实验代码无需修改。 [进程与页面轨迹](observed/race-run.txt)

[PRD v0.9 第 21 章 N01](</Users/gouzi/Library/Application Support/orca/agent-session-attachments/33f1ad78-a054-4cc8-b2cb-642896088551/Pawko-PRD-v0.9.md:673>)还要求正式主对话、两端开页及安装包对照。[`ca6ab0f` 首发证据](../task-824e719fbdc2/RESULTS.md)已覆盖顺序回执核对、重开、重复启用和后续改版。旧共享库有并发恢复夹具，使用另一状态路径。本轮走原受保护首发的真实对话队列、验签、批准记录、启用与恢复。只在归档后的临时宿主副本增加双进程起跑信号及原文件适配器内的同步点。

## 同一安装的两进程返回

表中时刻相对各组释放信号，单位为毫秒。两进程均先就绪再由父进程释放。前两组在真实只读调用取得共享安装锁后进入回执适配器，等待两边都到达。第三组同时进入独占恢复入口，适配器等待另一进程确实被拒后才允许持锁进程完成确认。完整纳秒记录和返回值见轨迹。

| 安装状态 | PID 与时序 | 两个进程的结果 | 写入边界 |
| --- | --- | --- | --- |
| 已发批准，回执不可读 | `75771/75772` 在 `0.890/0.887` 进入、`6.243/6.208` 抵达适配器，`6.461/6.459` 返回 | 两边均为 `Err(approval receipt unavailable)` | 安装与 Head 文件快照不变，批准发布累计 1，启用 0。 |
| 同一批准回执恢复可读，未显式确认 | `75774/75775` 在 `0.393/0.391` 进入、`5.387/5.377` 抵达适配器，`6.586/6.553` 返回 | 两边均为同一 build 1 的 `Ok(ApprovalInspection { publication: Accepted, version: 1, … })` | 两处快照仍不变，批准发布累计 1，启用 0。随后独立进程显式确认一次，重复确认被拒。 |
| 启用 SQLite 已落盘，Head 仍为 `activation_pending` v2 | `75789/75790` 均在 `3.003` 进入。`75789` 于 `3.160` 记录锁拒绝，`3.237` 返回。`75790` 于 `4.507` 记录已持锁，`14.684` 抵达确认适配器，`42.641` 返回 | `75789` 得 `Err(installation already owned)`。`75790` 得 `Ok(PendingConfirmed { version: 3, build: 1, changed: true, … })` | 首次确认尝试模拟未知且未写入。恢复后只有一条已接受确认，确认尝试累计 2，接受历史 `0,1,2,3`，启用表保持 1。 |

重复启用进程返回 `changed=false`。Headless PID `75794` 打开签名首版，实际键入总额 300 元、车费 0 并拖动成人 A，页面与 Rust 回读 93.10／103.45／103.45 元。PID `75845` 在同一 SQLite inode `349963032` 重开，只发出一次 `pawko.split.open`，回读非默认比例 `9/10/10`，累计草稿写入仍为 8。退出后独立只读核对请求 1、候选 1、启用 1、启动 2、草稿写入 8。终局没有新增批准、启用或构建。页面操作 1,356 ms，重开 49 ms。

首版用 `ca6ab0f` 已校验响应回放。记录中的两答一纠错属于原模型调用，本轮模型进程及请求均为零。复用原生成器重建一次，构建 JS 摘要 `d0246f57d71a856ad3e276396780037c0e1abf8f63e6e08cd6d9ee2f200b7c06` 与原记录对应。回放、转译及离线构建 358 ms，原生签名加宿主验签 10 ms。现签整包摘要 `2caf7b2875d540cbaece26fc634c73eeccf4c22c13284f69e05479f315b11e99`。测试证书 UTC 2026-12-30 21:46:34 至 22:47:34，宿主与独立 NSH CLI 当时验签通过。

## 本版现签复测

按 [`9cc459b` 五项入口](../task-068da8869f93/RESULTS.md)和 [`80b25f6` 固定源码](../task-914e5052f3d6/RESULTS.md)复跑。两配置的普通库测中，依赖夹具的五项仍标记忽略。另按名执行后全部通过。`version_fence` 是单独的集成测试，使用固定的两份 bundle，走其原签名路径。两组固定输入和本轮签名摘要见[库测及签包记录](observed/signed-matrix.txt)。

| 用例 | 默认 | `experimental-build-activation` |
| --- | --- | --- |
| 常规 `--lib` | 17 通过，0 失败，5 忽略 | 17 通过，0 失败，5 忽略 |
| `exclusive::tests::failed_marker_owner_crash_and_takeover` | 通过 | 通过 |
| `handoff::tests::host_dispatch_saved_revision_and_denial` | 通过 | 通过 |
| `handoff::tests::selected_inputs_between_independent_installations` | 通过 | 通过 |
| `handoff::tests::target_version_and_local_rule_without_input_transfer` | 通过 | 通过 |
| `recovery::tests::host_plan_restart_and_concurrent_recovery` | 通过 | 通过 |
| `version_fence::old_view_after_upgrade` | 通过 | 通过 |

定向总计 12 通过、0 失败、0 忽略。缺失和过期夹具两个负对照均按预期退出 101，分别报告缺夹具和证书当前无效。原人工转译夹具的 build 1/2 使用同一轮新根签名、独立 CLI 验签和源码字节核对，证书 UTC 2026-12-30 21:40:23 至 22:41:23。

[保留的首败](observed/first-failures.txt)有三处。库测的第一次默认恢复因临时目录过长触发 `SUN_LEN`，改用短目录。并发脚本首启因续行符导致 Docker 参数无效，在构建前终止。首次进入实际并发恢复时，锁拒绝事件先于持锁方的日志事件，原断言错误地要求日志也按锁的取得顺序落盘。保留两返回值，改为核对真实调用区间、互斥结果及确认前的拒绝事件。代码、测试预算和恢复策略均按原边界运行。

## 复跑

从含本证据的个人工作区执行。并发脚本从固定 `62472a1` 提取宿主代码，库测脚本编译此工作区的个人共享库。两者使用原离线 Cargo 缓存和固定测试资产，相对输出路径保持短，避免 Unix 套接字地址超限。

```sh
proof=$(mktemp -d /private/tmp/n01.XXXXXXXX)
bash personal/evidence/task-33735c8c0a77/run.sh "$proof/r"
bash personal/evidence/task-33735c8c0a77/suites.sh "$proof/s"
```

Darwin arm64、Rust／Cargo 1.99.1、NSH 0.11.1 源 `9b9260c`。Cargo 使用 `--locked --offline`，原 NSH 容器使用本地镜像且关闭拉取和网络。宿主与构建环境禁止常用 Java 工具执行。抽查进程及可执行映射，检查 Cargo 依赖、Mach-O 链接、并发探针符号和字符串、测试目标及容器输出，Java／JVM／JNI 无命中。产物、签包和安装均在本轮自建临时目录，已清理。既有工作区修改、两个固定夹具来源及缓存保留。

## 同批 Android 原包索引与边界

另按交接从本仓只读核对 `9ff2bad2342c1b25d38ce1b2fb08fecbc2e7a3ee` 的 `docs/ANDROID_N01_PROTECTED_FIRST.md` 及 `docs/ANDROID_N01_PROTECTED_FIRST.trace.txt`。该批由 `62472a1` 的现场流程复跑生成两份原包，Android AVD 实际加载的整包摘要为 `76c3e86a573292ae6b860b949104ad76fbab1f6ac3219a90995c143f8e3db1ef`、`6c6f067210bff723e44951a42be955afeff4aa2a6f26bf1806fcb0e36521d609`，逐版对应发端实际启用。Android 同一隔离 APK 经自己的模拟批准及确认后两版各启用 1 次，最终重开保持 11 写。同批的预建候选对照使用另一个安装，最终保持 12 写。该批独立于上文回放现签批次，范围是本机 Headless 与 AVD 同批原包。 [验收索引](../task-dbc0aa779ab8/ACCEPTANCE.md#current-acceptance)

真实平台的可信 Head、独立批准、物理断电、永久缺失回执的处理和正式主对话均未验。Mac 桌面联测、Android 真机、手机独立生成和正式跨端仍未验。本轮未运行 Android、设备或额外模型。正式加载与个人跨端输入保持关闭。
