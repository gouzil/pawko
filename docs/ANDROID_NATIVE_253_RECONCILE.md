# Android 原生进程相册回执未知对照

共用输入为 `253ccdcd11bc0e407fcbd7a71207ada078ff91c2` 的只读 Rust 相册库；本项测试调用者 `androidTest/native/album_reconcile_process.rs` 只实现合成测试所需的 `AlbumTaskHost` 文件回调，不复制相册状态机、不提供平台协议。测试用独立明文临时目录、合成身份、授权范围和两张合成 PNG，不是受保护的产品存储或正式授权。

macOS arm64 主机和 Android 15 arm64 独立模拟器原生 shell 各实际运行一次测试。每个场景先在一个子进程渲染紧凑布局并核对第二张在首位，再构造待复核 `AlbumTask`：切换 Agent 后旧令牌确认被拒，第二张、进度和草稿保留；新令牌确认后先持久化 Submitted，再写入一次合成 HTML，故意让写后回调返回错误，结果为 `Unknown`。该阶段模拟回执丢失，随后进程正常退出，不是强制断电或真实设备断线。

另一个新进程从测试存档重开，切换调度器并验证旧令牌拒绝，再按同一操作 ID、最初持久化的摘要只读核对：文件一致时得到已验证结果；文件缺失或被测试故障改写时保持 `Unknown`。三种情况均断言恢复进程写回调次数为零、重试不得 `Written`、原先的一次写入标记仍在，恢复前后的文件内容或缺失状态一致。输出分别为 `REOPEN_MATCH_NO_REWRITE`、`REOPEN_MISSING_NO_REWRITE`、`REOPEN_MISMATCH_NO_REWRITE` 和 `CROSS_PROCESS_RECONCILE_PASS`。故障注入对缺失和错误内容的修改发生在测试父进程、仅针对该轮合成文件，不是恢复逻辑写入。

复测：`NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-reconcile-test.sh`。脚本核对隔离 AVD 和 arm64 ABI，导出固定共享提交到新的工作区目录，附加本项测试文件，使用原生 rustup 绝对路径、离线锁定依赖和独立 target 构建；先在主机运行，再用 NDK 交叉编译 ELF64/AArch64，推送到本轮新建的模拟器临时目录运行并回收自己的测试文件。最近构建输出为 `build/native-album-253c.MfHvY2`。没有安装 APK、运行 Java、改变系统权限、网络配置或模型服务。

这证明共享 Rust 契约及合成测试宿主在两个原生进程间的行为，不证明 OS 级身份、存档防篡改、目录授权、突然掉电、真实相册执行器、NSH 触控、可安装应用、双端或真机。完成结果基于本地测试文件回读，不是独立网络执行 ACK。Android 的无 Java 官方 NSH 渲染与系统承载仍缺，P03、P04、P08 仍未通过。
