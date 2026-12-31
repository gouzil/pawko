# P09 · 分账页调用处理器与事件订阅边界

基线 `299549fa326c05e486f74fe01ab9c7a25e488a1c`。依据归档 [PRD v0.9 第 22 章清理要求及 P09](</Users/gouzi/Library/Application Support/orca/agent-session-attachments/33f1ad78-a054-4cc8-b2cb-642896088551/Pawko-PRD-v0.9.md:773>)。本轮复查固定签名输入、管理页和原 Rust 接线，并只补已经停用或卸载、为观测而仍挂载的旧页实际拖动。历史重装及重复清理直接引用，不重跑矩阵。

## 注册与清理

| 对象 | 当前实际路径 |
| --- | --- |
| 绑定在界面上的操作 | 固定分账页的 Slider 和 NumberInput 通过 `onChange` 处理输入，管理页按钮通过 `onPress` 调用当前管理通道。分账页拒绝更新后恢复确认值并将 `ready` 设为 false。 [固定输入与引用](observed/wiring.txt) · [管理页](../../nsh_split_fixture/management_view.js#L50) |
| NSH 宿主调用处理器 | `open_page` 验签并逐字节核对固定 bundle，为每个新视图创建自己的通道。业务通道登记 `pawko.split.open` 和 `pawko.split.update` 两项，转交 Rust 后通过同一个调用的 `resolve` 或 `reject` 答复。管理通道另外登记七个管理方法。停用和保留数据卸载生效后，`retire_views` 只从目标应用的通道删除两个分账处理器。 [开页](../task-d4c94dd59161/native/tests/offline_model/retention.rs#L159) · [分账通道](../task-d4c94dd59161/native/tests/offline_model/view.rs#L26) · [管理通道](../../nsh_split_fixture/app_management.rs#L68) · [清理](../../nsh_split_fixture/app_management.rs#L212) |
| NSH 宿主到页面的业务事件 | 两份固定 bundle 都只有 `host.call` 的 open 和 update。管理脚本的 host 引用也只有 `host.call(action, null)`。沿实际宿主路径没有接入 `host.on` 或对应事件生产者。NSH 0.11.1 的通用 `HostChannel::send` 可以把事件暂存到下一次挂载；原调用的 `HostSender` 关闭只约束该发送端。没有为测试增加订阅或生产者。 [SDK 边界实测旧记录](../task-906cc6bff436/RESULTS.md) |

两份固定源码 SHA-256 与 `f0ff842` 保存的签包源码摘要逐项一致。build 1 是本轮运行的旧版，build 2 是联网预览候选。实际启动仍由原签名和当前时效检查把关。

## 现有运行证据

- `f0ff842` 的两个真实迟到调用均被拒，写入为 0。五个视图实际观察到处理器数 `2 → 0 → 0`，三轮新页各一次 open、一次成功 update、一次写入。另一真实页面在该轮的独立授权条件下也可拖动。关闭旧页以后，通用探针发往旧调用的发送端返回 false。 [重复清理原始记录](../task-169cef785a94/observed/result.txt)
- `72d33a0` 在受限候选被拒后释放旧视图，发起页当前授权撤销，原调用被拒且在途数 `1 → 0`。后续重新授权的实际手势只写一次，末次重开零补写。 [视图关闭核对](../task-89cd05d7dc63/RESULTS.md)
- `299549fa326c` 在同一安装先停用再卸载，目标的两个处理器被移除，一条真实在途更新及旧票都被拒。另一个通道保留 1 个处理器，另一个应用原有的 Rust 写票仍可成功写 1 次。原包重装后另行授权，实际开页一次、拖动更新一次、草稿新增 1 写。独立进程重开只有 1 个 open、0 update、0 补写。该链仍只有旧版 1 条启用记录。 [连续安装原始记录](../task-445a5916e7b0/observed/run.txt)

## 复跑

本轮仅使用既有升级预览拒绝和分账旧页启动路径，保持三个观测阶段在同一个已加载页面上。没有重跑原包重装和旧矩阵。命令使用既有离线缓存、固定 NSH 源及测试签名材料。

```sh
proof=$(mktemp -d /private/tmp/pawko-p09-old-gesture.XXXXXXXX)
bash personal/evidence/task-3af5e79c0825/run.sh "$proof/check"
```

## 闭合旧页手势观测

同一 PID `59714` 中，旧版获准开页有 1 个 open 回执，处于 Ready。普通有效拖动已由前置正对照保存 300 元非默认草稿，累计 1 写。停用后旧页特意保留挂载，通道已无分账处理器，实际拖动把旧页切换到 `Update denied`，已确认金额保持原值。保留数据卸载后同一旧页仍挂载，回执编号 2，注册数为 0。再次实际递送拖动，页面保持拒绝状态。两次退役后的拖动均无新增 Rust 回调、应用启动或草稿写入，累计仍为 1 写。旧页只在隔离夹具内保留挂载供这两次观测。 [定向实测](observed/run.txt)

定向用例 1 项通过。以 Darwin arm64 和 NSH 0.11.1 固定源 `9b9260cd8ce04e797729e424c6188f79715bce85` 按原锁离线复跑。两份合成包证书窗口为 `2026-12-31T00:20:11Z` 至 `2026-12-31T01:21:11Z`，签包及验证使用本机当前时间。禁网沙箱内的 24 次套接字取样无端点，进程、依赖、原生链接、符号、字符串及产物扫描均无 Java、JVM 或 JNI 命中。测试进程已退出，本轮自建目录已清。 [核查记录](observed/environment.txt)

## 未验

此路径没有可供验收的业务事件订阅，所以没有对应的实测退订、事件队列隔离或订阅去重计数。系统监听、正式宿主的视图释放、真实平台事件投递、真机和联网行为未验。沿用原信任、批准、故障和吊销规则。
