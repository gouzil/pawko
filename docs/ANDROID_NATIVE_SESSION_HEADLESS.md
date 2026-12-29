# Android 无 Java 原生边界与会话验证

本项为隔离合成测试，不是 Android 应用权限或相册验收。测试输入固定于 `9297ff7754f424df6d8505317f7726c700fbbad9`、`a25c87ebc6e6263e31d34e771d63dcedfbe162d9`、`ebd10a591e8b97101a24c61bfd8102a1f2b071cd`；NDK 27.1.12297006、Android 15 arm64 模拟器 `pawko_nsh_test`，独立 target，离线编译，Rust wrapper 与增量禁用。测试依赖从本机已有公开 crate 缓存复制到 `build/pawko-native-929-cargo`；未下载。复测需保留该隔离缓存和指定 AVD：

```sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-929-test.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-session-test.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-session-ebd-test.sh
sh tools/nsh-native-headless-deps.sh
```

- 929 默认不启用 `experimental-native-import`：macOS 和模拟器 shell 均返回拒绝，输出为空、合成文件内容和偏移未变化；这是默认拒绝的库测试，不是 Android 系统授权。
- 同版受控进程恢复：写后模拟回执丢失，恢复后的旧会话在重新绑定前拒绝；重新绑定、切换调度后只读核对，相符得到完成，文件缺失或不符保持未知，均无第二次写入。首次沿用 253 夹具时因接口新增 `WritePermit`、内置版本参数而编译失败；适配后又因反序列化任务未重绑定而获 `Blocked`，现已保留该拒绝断言并按合成授权重新绑定后通过。明文测试状态、合成锁与授权不代表真实持久状态、用户解锁或系统权限。
- a25 会话模拟：缺少 Authority、空会话/同意、过期、缺少或不一致版本及错误资源被拒；有效版本变化旧会话被拒，重新绑定后检查通过。任务锁为测试内 mutex，零读写是测试回调计数，不是系统调用监测。
- ebd 在同一范围、同一测试身份和素材模拟撤权并以不同 grant_generation 重授权；旧 Session 返回 Stale、零回调读写，新 Session 重新绑定后可重查。没有可信 grant_generation 的 Android 来源，故不能据此开启产品导入或输出。

## NSH 0.11.1 依赖与边界

个人应用固定 `bb051b38b9701b04a9022791f67f0604bcc514eb` 的同进程 Headless 使用官方源码 `9b9260cd8ce04e797729e424c6188f79715bce85`。其 `nsh-testing/bundle` 开启 `js`，`js` 开启 `live`；即使关闭默认特性，该驱动的非 wasm 依赖仍强制 `nsh-core/websocket`、`loader` 及 `nsh-engine/net`。Android 目标离线 Cargo 依赖树显示 `nsh-testing → nsh-core/websocket → rustls-platform-verifier 0.7.1 → jni 0.22.4`，`ureq` 的 TLS 路径也依赖相同验证器。按本期禁止 JNI 的条件，未编译或运行该 Headless 消费者。

独立测试消费者移除 `nsh-testing` 后保留 `nsh-engine/js`，Android normal/build 依赖树未出现 JNI；该检查更新的是一次性消费者锁，官方源码和原锁未改。它未验证所有构建脚本及运行行为，不证明构建端无 Java，也没有 `Headless` 的事件、屏幕、拖动与 TSX 进程内编译功能；尚未编译、执行页面或证明可以安全替代上述功能。关闭网络并不授权绕过签名和 TLS 检查。

现状分层：Rust 库和 Android 模拟器 shell 已测试；官方 NSH 页的 Android 无界面引擎、系统窗口与触控、系统素材同意和撤权、Keystore、独立防回滚、可信 APK 签名与验证、实际安装、手机及双端真机均未验证。当前没有可证实的无 Java 应用内解锁会话、来源授权或持久信任根；shell 身份、文件描述符、测试密钥与布尔状态均不构成平台授权。旧的相册 UI 和历史测试证据未删除，生产动态加载与个人账目传输未开启。

同一受控页后续核对：只读 `task-7c98347146e3-source/source-1/App.tsx` 为预期 `ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe`。个人应用工作区 `task-f77315418bd4-run1` 与 `run2` 中的 `source/App.tsx` 均为 `3b9ab14239688156e37ba1e853ad751e7452da8d37366573b033d41120bfdcd7`，它们的 `output/build/bundle.js` 均为 `733a4fcb9260bb1e130c9dd938df3d80aef0f1662418454e2e7cdeb1a36abaf9`，均不匹配本次指定的源码和 bundle 摘要 `ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa`。因此未加载这些文件，已向协调员询问正确原始 bundle 位置。无 `nsh-testing` 的候选在 macOS 构建主机和 Android 目标的 normal/build 依赖树均未发现 JNI，但尚未完成构建脚本及整个调用链审计，也没有与受控页相连的真实事件驱动；不以此声称可编译或可以通过页面回调。
