# N08 / P09 普通草稿预览的宿主核对

基线 `40aca4b`。[现有契约](../../shared/README.md#L31)要求宿主独立提供绑定请求和来源的构建证明。本次仅接入[隔离普通草稿宿主](../task-d4c94dd59161/native/tests/offline_model/draft_preview.rs)。共享 API、其他直接调用和正式端仍由各自宿主负责。

## 失败与修正

- 旧版用新任务、新包和正确摘要配旧 ID，返回成功，联网策略拒绝的旧项下多出 build 4 候选，新增启用 0。旧测试将复现记为通过。[历史记录](../task-70ef976bdaa5/RESULTS.md) · [本轮原版复现](observed/red-list_mix.txt) · [旧库](observed/before.json)
- [签包夹具](../task-d4c94dd59161/native/tests/offline_model.rs)预先核对固定页面并在签包时记录应用、版本、构建号、源码摘要和整包摘要。[入队和选择](../task-d4c94dd59161/native/tests/offline_model/offline_list.rs)使用独立保存的入队来源摘要、请求 ID、范围、许可、基版与构建分配。重开按 ID 和构建号回读，对照[构建回执](observed/builder.json)，宿主持有选择句柄和会话票。交付回调只提供 ID 和包，宿主在写入前比较实包摘要、所选请求、身份和当前许可，在独占执行中按 ID 重读 pending 来源并复算摘要，回读当前基包，核验两份签名、应用、版本、构建号与页面摘要，沿用原预览、审批和恢复接口。共享库和启用规则沿用原实现。
- [合法旧项](observed/job-build3.json)与[新项](observed/job-build4.json)共用 offline-preview 任务、许可、草稿摘要和页面源码，各有独立包和候选。两旧 ID 配新包、旧包配新选择、错误任务、授权变化、失效会话均拒绝。另在独立安装中测试删除交付记录和逐项更改请求、授权范围中的应用、来源、基版、目标构建、版本、包摘要，8 项均拒绝。请求、草稿、候选、恢复意图、启用、当前版本、启动记录逐行快照相同。无新增候选或启用，恢复夹具后再次拒绝错配。[首次](observed/boundary-list_mix.txt) · [缺记录](observed/boundary-missing.txt) · [来源](observed/boundary-source.txt) · [重复](observed/boundary-repeated.txt) · [汇总](observed/summary.txt)
- [策略拒绝](observed/deny.txt)仍无联网授权，[模拟撤票](observed/install-review.txt)保留 build 3 候选、迟到批准失败。两个旧请求均 pending，无真人取消记录。[选择新项](observed/install-list_preview.txt)只预览，另行[模拟批准](observed/install-restore.txt)旧摘要拒绝、首次恢复生效、重复返回 false。[再次重开](observed/install-repeat.txt)仍仅一次新启用，2、3 均未启动。三套新安装及原版负对照分别核对草稿输入摘要和撤票前一致，累计两次原有编辑。[独立只读回查](observed/audit.txt) · [逐库回读](observed/readback.json)
- [会话首次](observed/chat-list_chat_claim.txt)按号发送一次，[重复领取](observed/chat-list_chat_repeat.txt)零次，旧号错领拒绝。会话构建权限未开放。旧 Python 接口单列[恢复](observed/legacy-restore.txt)与[重开](observed/legacy-repeat.txt)对照。

## 离线复跑

在仓库根使用固定 bundle、既有 Cargo 缓存与全新临时路径。原版在 40aca4b 按上一轮 run.sh 的 boundary 段执行 deny、reopen、review、list_offline、list_mix，完整旧脚本同样覆盖该样本。下列命令为修正后复跑，父目录可用 mktemp -d /private/tmp/draft-bind.XXXXXXXX 创建。

```sh
personal/evidence/task-94be3b354c1f/run.sh /private/tmp/draft-bind.CFUIY5mS/green
CARGO_NET_OFFLINE=true CARGO_HOME="$PWD/build/task-f77315418bd4-cargo" cargo test --offline --locked --manifest-path personal/shared/Cargo.toml --target-dir /private/tmp/draft-host-shared-fresh
```

[复跑入口](run.sh)沿用前置 21 进程，增加 8 次记录故障和一次重开。30 次 Rust 进程每次 1 通过、0 失败、0 忽略、过滤 1 个模型测试。3 次 Python 对照完成。首次汇总[误读 packages 字段](observed/first-summary.txt)，改为逐包计算实际文件摘要后完整重跑通过。[共享库](observed/shared.txt)主套件 17 通过，回放 6 通过，0 失败，5 项需签名计划、1 项需隔离预构建输入按保护忽略，子进程未重复计数。

[测试进程文本映射抽样](observed/process.txt) · [依赖](observed/dependencies.txt) · [Mach-O 与动态库](observed/artifacts.txt) · [核验器依赖](observed/verifier-tree.txt) · [核验器产物](observed/verifier-artifacts.txt) · [沙箱](observed/sandbox.txt) · [摘要检查](observed/authority-summary.txt)。Rust、SQLite、NSH Headless、本地临时签名和验签实际运行。离线锁定构建，页面沙箱禁远程 IP，测试依赖、产物及首进程抽样未见 Java、JVM、JNI。进程抽样仅覆盖一个时点。归档保留测试段和合成记录，临时签名材料、安装库与包在核对后清理。

可信写入依赖本次私有目录和宿主独占，固定输出与请求的分配、授权和批准均为模拟。外部构建服务、受保护存储、跨进程防回滚、正式选择界面、真机、真人批准、真实模型与自动调度未验。正式加载、联网、跨端输入、同步及外发关闭。
