# P08 合成角色间的明确拒绝与只读核对

固定实现 `fef753bf31a8c7f1991a2ff43215d4f4de7d36e2`，前版 `543df7ddbb01296269c3633531d3f2144cdd582b`，P03、P04 控制帧基线 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`。[旧接口对照](../p09-host-recheck/decision.txt)、[变更](../../../shared/album/src/vault/p08/isolated/refusal.rs) 和 [独立进程断言](../../../shared/album/tests/p08_refusal.py)。新入口仅在实验调试示例内执行。正式宿主无新增写入或凭据接口。

## 给平台的最少调用

沿用 `p08-isolated phone RUN` 与 `p08-isolated mac RUN`，每个角色使用独立私有 0700 TMPDIR，同一安装每次复用本端目录和相同 RUN。每次只传一条紧凑 JSON 加 LF，含 LF 控制在 4096 B 内，flush 后等结果。按角色串行，stdout 按单行校验，stderr 单独处理。任何安装号、授权票、帧、证明及原图都只走私有通道，严禁写入日志。

1. 手机 send 一次，Mac receive 后仍须人工复核。原 reject 接受当前 review，仅本端使用，返回原样 `denied` 和 `write_calls=0`。丢了本地返回也可进入下一步。只有实际拒绝操作能写决定。关闭窗口只产生零写，不能代用户选择。
2. 首次或重开时 phone recover，pending 时只转其查询 frame 至 mac query。若返回 `status=rejected`、`write_calls=0`，将返回的 frame 原样交还 phone accept。无需新增批准、再次 send 或复制图片。旧 verified 仍按原路径独立处理。
3. 手机仅在本地 accept 成功返回 `status=rejected`、`payload_bytes=0`、`submissions=0` 后显示「Mac 已拒绝」。重复同帧可幂等接受，随后 recover 或 send 直接给同一拒绝终态，无查询帧。切换请求、迟到成功均不得覆盖终态。拒绝本地传图与 Mac 接收后的拒绝分别统计。
4. 只转交内部 frame，不把外层 status 当凭据。unknown 及退出 2 表示本轮未核实或帧无效。退出 73 仍代表写后失联。保留待核实，等原操作核对，禁止补发和自动批准。新手机需在本机先生成 request(change=agent)，再原样转 Mac，遗失的请求不能证明新一轮复核，寿命不明时维持待确认。

## 状态绑定

拒绝帧校验精确字段 `install, task, operation, executor`、`preview_digest`、`decision=rejected`、`revision`、`proof`。独立设备角色只用原隔离安装的合成身份。初次预览修订 2，唯一一次 Agent 交接后修订 4。Mac 先检查当前复核、任务、材料、状态未批准、预览摘要及无已发操作，在原目录锁内持久化明确决定并回读。原查询只在任务、预览与已保存决定一致时复核，重新同步目录后出具与记录绑定的密封证明。没有产物本身不构成拒绝。手机核对本机原派发、安装、操作和任务、执行端、摘要、期望复核修订及密封内容，再原子替换原派发槽。旧版本无法把拒绝终态解析成可再发的初始任务。Query 的零写次数指产物导出，接收端保存拒绝和手机保存终态各有独立的元数据写入。

## 结果与失败

- [八组](refused.txt) 每次命令都重启进程。两个明确拒绝场景各初发一次，含换手拒绝，检查点分别 1 和 3，导出 0，未新增传图。过期复核的确认和拒绝均被挡住。安装、任务、操作、执行端、摘要、结论、代次、证明逐字段错配以及缺证明和跨安装替换均无法结束任务。手机落盘冲突返回 2，旧记录可核实后才接收。重复 query、accept、重开、旧批准和重复 receive 均零新增写入。旧代次回执只能保留待确认。
- 窗口只看、拒绝文件建档失败、记录损坏、写后未知以及批准后结果移除均不发拒绝回执。写后失联与成功均一次导出且可恢复，已成功不受迟到拒绝覆盖。故障夹具仅临时改变本轮生成的合成目录。
- [跨版回放](rollback.txt) 旧记录在新端只查为 unknown。新记录在旧 Mac 也为 unknown，旧手机拒绝新帧并保持 pending。新手机受理后重开和再次 send 不重发，旧版重开新终态拒绝。旧版缺少代次记录，不能由 unknown 猜测拒绝或静默修补。
- [原 P08 宿主](outside.txt) 九例和 [原换手宿主](relay.txt) 41 个角色进程通过，原调度未知先核对、第二张封面和一次导出保持。[旧及新实验混跑](mixed.txt) 四组以原批准流程和原摘要复测。P09 的 [停机升级](p09.txt)、[阻断](fence.txt)、[撤权核对](revoke.txt) 继续通过。
- 首次正确回执被误拒，模拟身份选择使用了执行设备标识，修复为与原宿主一致的角色选择，同时保留设备字段独立校验。[首次失败](bad-role.txt) 和 [逐次进程采样](summary.txt) 单列。错误退出 2、丢回执 73 为负例。日志删除凭据和本机绝对路径。仅记录结果、作用和计数。

[三份固定提交重建](rerun.txt) 从 Git 对象再次提取后运行。旧版与中间版仅重建入口，当前重新执行实验、原宿主、跨版、授权和原生回归。拒绝八组逐行结果一致，两个调试限制按预期拦截。

## 构建与复现

在仓库根目录运行 `/bin/bash docs/evidence/p08-refusal/repeat.sh`。脚本导出上述三份固定提交，仅用各自私有工具白名单、独立 target 和合成 TMPDIR。监控脚本只统计本次子进程树，PATH 排除 Java，采样零命中，短命进程可能漏采。直接运行时先按脚本配置原生环境，离线锁定构建调试 `cargo build --offline --locked --manifest-path shared/album/Cargo.toml --features experimental-p08-fixture --example p08-isolated`，然后依次运行：

```sh
B="$CARGO_TARGET_DIR/debug/examples/p08-isolated"
/opt/homebrew/bin/python3 shared/album/tests/p08_refusal.py "$B"
/opt/homebrew/bin/python3 shared/album/tests/p08_host.py "$B"
/opt/homebrew/bin/python3 shared/album/tests/p034_relay.py "$B"
```

[构建](native.txt)、[完整默认回归](native-test.txt) 93 单测、8 集成和 4 编译拒绝通过。[实验回归](fixture-test.txt) 93 项和 [全特性检查](features.txt) 通过。[默认缺特性](default-example.txt) 与 [发布配置](release-example.txt) 均按预期拒绝。[默认库与实验程序标记](scan.txt) 对比三个定向字符串，默认库均零命中。独立快照中的 Makefile 和 shared/album 全部逐 Git 对象比对固定实现一致。

## 未验

现有调试角色使用已知安装种子和夹具设备身份，验证的是合成环境中的绑定及拒绝状态机。现实部署仍需可信配对、受保护密钥、持久审批代次与独立防回滚。旧协议在 Agent 控制请求缺失时会保持待核实。真实系统授权、真实接收窗口关闭、Android 与 Mac 此版联测、真机、设备网络、云端和正式导出均未验证。外部旧联测与平台角色的安装版本见 [旧成绩](../p09-host-recheck/README.md#旧版双窗口对照)。
