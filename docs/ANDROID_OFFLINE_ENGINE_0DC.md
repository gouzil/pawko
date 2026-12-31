# Android 无 Java 离线 NSH 页面与撤权测试

输入固定为个人应用提交 `bb051b38b9701b04a9022791f67f0604bcc514eb`、受控签名轮 `task-0dc76956a827`、官方 NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`。只读交接目录中包、公开根、源码和提取页的 SHA-256 分别为 `4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e`、`6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b`、`ade20209e8e3d40bc6e2c1d4bab900c71b5139afd8259d9f424f91bec00c8abe`、`ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa`。原包经共享 trust 与官方包库独立验签，结果源码相同；提取文件和 bundle 字节相同，制包轮只读目录中的源码和 bundle 也与对应摘要一致。声明仅允许 `pawko.split.open/update`，其余交接能力为空或 false；该包为独立测试根，未写正式信任库。

证书在 2026-12-29 01:00:29 至 02:01:29 UTC 有效，2026-12-29 01:11 UTC 独立验签通过，测试执行时再次验签；过期后原样复测必须失败，不调整时间或清除信任。核对和复测入口：

```sh
sh tools/nsh-controlled-package-check.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-offline-page-test.sh
```

需要保留仓库内已有 NSH 固定源码、两个隔离 Cargo 缓存和专用 AVD；所有构建使用 native rustup、离线模式、独立 target、禁 wrapper 和增量。独立消费者的锁单列保存，不修改官方源码或原锁。macOS 和 Android arm64 的 normal/build 依赖树无 JNI；静态检查所选 44 个 build.rs 未出现 Java、JNI、Gradle 字样。构建在拒绝网络及 Java 工具进程的 macOS sandbox 中进行；首次 Android 交叉构建因 bindgen 找不到 `stdio.h` 失败，明确指定 NDK 27.1.12297006 的 sysroot 后通过。编译输出为原生测试二进制，不是 APK。

macOS 受限进程及 Android 15 arm64 的 `pawko_nsh_test` 模拟器原生 shell 均运行实际官方 `nsh-engine/js` 与签名页。测试宿主设置明确的页能力上限和资源限制，以测试身份创建独立 `ExclusiveHost`；页面自动发起的真实 `HostCall` 经 `dispatch_json` 返回 30000 分，三人各 10000 分。页面收到 Rust 回复后，`Ready` 和三人的 100.00 出现在官方引擎的 `MountBatch` 文本指令中；它不是窗口显示或触摸验证。

撤权负例中，宿主在收到页面的真实 `split.open` 请求之后、Rust 分派之前，在同一把测试锁内撤销 `draft.read`；Rust 拒绝，宿主向页面 reject 且不交付结果数据，`Open denied` 出现在 MountBatch，测试数据库的 drafts 行数为 0。这是模拟身份、授权和单次请求的受控顺序，不证明已提交写入可撤销，也不证明系统权限或正式登录。测试未构造控件事件，因此未声称 `split.update`、拖动、图形变化或在途写入验证。

macOS 运行时使用 sandbox 拒绝网络、除合成输出以外的写入及子进程；模拟器不允许创建网络命名空间，改为在测试进程中将标准流重定向到设备本轮私有测试目录、关闭其余已打开描述符，再安装仅本进程继承的 seccomp 过滤器拒绝 socket 创建、连接和发送等调用，实际 `socket` 返回 EPERM。该过滤器是本次固定受控页的测试隔离，不是通用应用沙箱或真实系统授权；不修改系统网络或权限。本轮设备输出和测试文件已回收。

此前模拟器相册内存渲染 `22fc5af`、只读恢复 `52c07b5`、默认拒绝 `0895141` 为独立旧版本测试。它们没有接入共用 `cb13a5e` 的 `AlbumRuntime`，不得用作运行代次、票据或当前授权的证据；本轮也未实际执行相册导出。签名页面未接 `begin_start/finish_start`，Mounted Ready 不构成正式启用或健康回执。实际窗口、图形、触摸、可信系统会话与素材授权、APK 签名/安装、真实模型、手机真机和双端均未验证。

# 撤权恢复与服务状态

固定 `81260ebf604b187b76d848bde847539fce3a6e72`：`NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-812-revoke-test.sh` 在 macOS 和模拟器原生 shell 运行共享单元测试。模拟授权在回读前、回读中和检查点后失效时，分别得到 Denied 或 Unknown，未向任务交付 receipt；回调写入为 panic 防护。它使用内存测试宿主，检查点不代表真实持久落盘或系统撤权。

固定 `b7475404d3c2cd65c72fc0481467cdd49ab2a93e` 与 `c38b0a840ac19715e7e829a304ff3deaadf02a83`：`tools/nsh-native-services-b747-test.sh`、`tools/nsh-native-services-c38-test.sh` 分别以相同 `NSH_SERIAL` 在 macOS 和模拟器原生 shell 通过合成声明测试。新版无观测返回 None、已观测无提供方返回 Some(false)、匹配的本机测试观测返回 Some(true)，禁用、不兼容和远端不显示本机生效；旧版 bool 无法区别未知与 false。两版均是只读 Rust 查询，并未启动服务，也无实际 Android 平台调用方或可信运行观测。
