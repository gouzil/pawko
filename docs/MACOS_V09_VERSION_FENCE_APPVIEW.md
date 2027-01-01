## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `61edd83b9c59d7cde737491a5c91c8fb862a3990`（2026-12-29 10:32:54 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac AppView 分账版本隔离对照

本轮只运行隔离测试包；个人应用共用代码固定为 `2cc404c27de77d43d5e37f5f142570b38fe910d0`，NSH 固定官方 0.11.1。两份 JS 使用既有模型结构的手写转译结果，分别校验固定摘要后由官方 Rust 包库用一套全新测试根、进程内生成的私钥重签；两包共用该次测试根，不与旧根、旧安装混用。独立官方 CLI 验证两包，实际宿主的个人应用 `verify` 再检查签名、当前时间、应用身份、build、能力和测试安装绑定，并把验签后提取的源码与固定 JS 逐字节对照后交给 `Bundle::source`。**没有直接把原 `.nshpkg` 加载到 AppView，也没有运行模型或启用生产动态加载。**

包采用独立 ad hoc 签名及 App Sandbox，仅含沙箱和用户选择只读 entitlement；未打开系统选择器或取得文件授权。每个测试进程开始时检查到环回地址的连接以及容器外合成哨兵读取均被系统拒绝，状态保存在独立测试包的专属容器；这些断言不是对所有网络路径、系统身份或任意不可信代码的全面证明。NSH 页面只有 `pawko.split.open` 和 `pawko.split.update` 两项 host 能力；业务计算和测试授权使用固定的 Rust 共享实现。

## 同一安装的版本切换

在一个合成安装先保存 300 元、参与人权重 5/6/7，然后显式测试批准 v1，`begin_start` 后重新签发对应视图票据。真实 v1 AppView 显示 83.33/100.00/116.67 元，实际 Ready 后以同一会话的 lease 写入健康回执；通过该页面的真实滑块触发并保留一个未交付的 HostCall。宿主持锁停用、停止和移除 v1，然后在同一个进程依次批准 v2 并创建 v2 AppView：从不同时保留两个活动视图，但**同一进程先后装载两个视图**，不是跨进程验证。

v2 的真实 AppView 显示继承的 83.33/100.00/116.67 元并完成同会话健康回执后，才放行先前保留的 v1 请求。直接使用旧读、写、计算票据和原始排队 HostCall 调 `dispatch_json` 均拒绝，宿主拒绝旧回调且不返回数据；旧视图在回调放行前已停止，不能声称旧页面实际收到拒绝；测试数据库中计数触发器显示从初始输入建立之后到此时零次草稿写入，原始权重仍为 5/6/7。被拒绝的 `dispatch_json` 使 `ExclusiveHost` 停写，测试显式恢复并只为 v2 重新授予视图票据，不给旧请求替换票据。然后通过真实 v2 滑块调整为 4/6/7，Rust 成功返回，数据库计数恰好为一次，实际页面显示 70.59/105.88/123.53 元，数据库回读与返回一致。

## 无草稿新安装

另一个全新的测试包、进程和安装直接以合成 `conversation::enqueue` 请求安装 v2，安装及首次真实页面 `open` 前后均断言没有草稿、写入计数为零。AppView 实际显示 Ready 和 120/120/60 元后提交同会话健康回执。与前述预置 5/6/7 输入的升级安装分开，不把预置输入算作无草稿默认值。

## 验证和复现

`tools/test-mac-version-fence.sh` 在新的私有构建目录内使用固定 2cc404c 快照和固定 Cargo 锁，使用原生 rustup、离线构建、禁用 wrapper 与增量；签名和构建进程禁止 IP 网络以及 Java 工具，测试包在独立 App Sandbox 内运行。设置 `PAWKO_VERSION_TEST_ROOT`、`PAWKO_SPLIT_CARGO_HOME`、`PAWKO_VERSION_SOURCE`、`NSH_SOURCE`、`NSH_BIN` 和 `RUST_TOOLCHAIN_BIN` 为对应绝对路径后执行 `sh tools/test-mac-version-fence.sh`；每次重新生成测试根和两包，公钥与包摘要会变化。应观察 `V1_READY_HEALTH_PASS`、`V2_INHERITED_HEALTH_PASS`、其后的 `OLD_QUEUED_AND_TICKETS_DENIED_ZERO_WRITES`、`V2_REAL_CONTROL_SINGLE_WRITE_PASS`、`FRESH_NO_DRAFT_BEFORE_OPEN`、`FRESH_NO_DRAFT_DEFAULT_PASS` 和 `FRESH_HEALTH_PASS`。

另在同版 `personal/trust` 离线运行 2 项单测，通过自然等待证书到期验证官方验签仍接受签名时刻、个人侧 verify/accept 按当前系统时间拒绝，且不推进信任下限；这不证明系统时钟受保护。最终一轮测试包的文件 SHA-256：v1 `6b94de016aef1be62fb3b579f3d0a9fc9a094cba9642e9d726004d0b83b050b0`、v2 `32a092c358df6ec0bcdb180fc1958b4f71f302b727fcd43615ab04a67ad2e8a5`、测试公钥 `477cf61c0392a38d30f786775f1af022473a72dd7c1e4b9936ac32a16d4e3430`。原始验证结果、测试公钥和两份签名包以脱敏形式保存在本任务独立证据目录，未提交模型材料、包或私钥。

尚未验证跨进程独占持有与在途回调协调、原包直接加载、真实系统授权和撤权、可信存储与防回滚、真人录放或双端；本轮 AppView 使用的是隔离测试批准。`f2d4396` 相册 Policy 与此个人应用 Service 是不同调用边界，Mac 相册尚无全局停止到 `revoke_all` 的正式接线。

## 本轮空间清理

保留四轮脱敏构建、验证和界面日志，测试公钥及公开签名包、摘要，以及仅含合成输入和写入计数的数据库摘要；未提交测试包或密钥。经核对归属和进程已退出，删除本任务四个独立构建目录及复制后的原始临时日志，原目录合计约 6.6 GiB，文件系统显示可用空间约由 14 GiB 增至 21 GiB；未清理先前任务的离线依赖缓存或其他现场。尝试清理本任务独有测试容器时系统返回 `Operation not permitted`，首个容器可能已被部分清理，八个容器目录仍在；未修改系统权限或继续强制清理。
