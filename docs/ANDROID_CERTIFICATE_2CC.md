# Android 测试宿主证书时效与版本隔离

固定共享提交 `2cc404c27de77d43d5e37f5f142570b38fe910d0`，官方 NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`。Android 15 arm64 专用 AVD `pawko_nsh_test` 的原生 shell 与 macOS 隔离进程使用相同 Rust 代码；不连接正式信任库、不改系统时钟或权限。构建离线、禁 Rust wrapper 和增量，使用独立 target。复测需保留本机固定源码、公开 crate 缓存及只读交接材料：

```sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-personal-2cc-test.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-cert-host-2cc.sh
```

后者默认使用新的独立 target；在本工作区可指定此前本任务专用 target 节省构建空间，例如 `PAWKO_CERT_TARGET="$PWD/build/nsh-headless-android.hNf9t8/target"`。第一条和第二条脚本都含有效模型包检查；其证书于 2026-12-29 02:29:55 UTC 过期，过期后必须用新的独立签名轮，不能回拨时间、修改校验或跨根复用记录。

原始受控包 `4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e` 的证书到 2026-12-29 02:01:29 UTC；公钥根为 `6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b`。此前 `0ba6030` 在有效期内的页面证据保留。过期后 02:14–02:18 UTC，官方 NSH 0.11.1 `TrustStore::verify` 仍接受原包签名；共享 `pawko_personal_trust::verify` 返回 `certificate not currently valid`，`accept` 拒绝且没有推进测试版本下限。同一个 2cc 测试宿主在构造 NSH Bundle 或安装目录前拒绝该包；模拟器输出 `OFFICIAL_SIGNATURE_ACCEPTED_SHARED_CERT_EXPIRED_BEFORE_START` 和 `NO_INSTALL_OR_ENGINE_START`。该校验复用共享实现，没有在 Android 另建签名验证框架。

当前模型轮两包和公钥分别为 `41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8`、`c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae`、`2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5`，证书有效至 02:29:55 UTC。有效期内两包通过相同共享验证，提取源码与各自 bundle 一致；build 2 又在 2cc 的无界面 NSH 引擎中真实发起 open，挂载文本显示 120/120/60，未取得系统窗口健康，因此仍为 Unconfirmed。该有效轮使用独立测试身份、内存根、仅 host open/update 的能力上限和模拟器单进程断网过滤；不是 APK 或真机。

`2cc404c` 版本栅栏在相同专用模拟器原生 shell 中用新的短期测试根和内存私钥为两个已核对 bundle 重签。一个独立安装保存 5/6/7 后升级，旧/混合票据、直接旧读取/计算/写入及序列化的旧 update 请求被拒，保存值保持不变；新会话可读，begin_start 后无健康证据的更新被拒。该用例在隔离副本中裁去无真实窗口的模拟 Healthy 回执及其后写入；旧请求是 Rust 层序列化请求，不是升级时真实 NSH 旧 HostCall。不能据此认定新版本真实页面的后续一次写入或实际跨版本 UI 安全已通过。

共享实现比较的是设备 `SystemTime`；本轮没有证明系统时钟可信、防回拨或在已运行视图到期时自动停止，也没有把测试根放入正式库。产品侧需要可信时钟及生命周期复核；无法建立时应保持拒绝，正式动态加载仍关闭。

更正 `6cb0dae` 记录：当次真实 update HostCall 的负例撤销的是合成 `draft.read` 而非 `draft.write`；拒绝、无结果交付和零草稿行观察不变，不能将其作为写授权撤销证据。

共用 `f2d4396` 的 `Policy::revoke` 按精确 Scope 失效，Android 当前无 Java 原生相册侧只有测试夹具，没有正式全局停止接线；将来的宿主必须在同一序列化边界使用共用 `revoke_all` 并停止、回收视图。`5dfe8ed` 的隔离存储接线同样缺可信 Android 生命周期、认证存储和独立防回滚来源。两者目前均未完成平台验证。
