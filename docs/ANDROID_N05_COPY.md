# N05 Android 相册目录许可与另存回执

Android 基线 `7ff442fe1b30`。PRD v0.9 第 21 章 N05 要求预览后撤销目标目录许可，旧页再次提交零新写入，重开后仍受限。已经发出的操作须单独核对，未确认时显示待核实。

原基线之后的 Android 隔离宿主历史回执补验见[跨进程只读核对](ANDROID_N05_COPY_HISTORY.md)。

## 现有路径

- [P06 相册](ANDROID_P06_ALBUM.md)和[已确认任务重开](ANDROID_P06_CONFIRMED_RESTART.md)验证 `AlbumTask` 的私有预览、确认、执行和已完成产物的只读回读。历史 [Rust 恢复授权](ANDROID_OFFLINE_ENGINE_0DC.md)与 [P08 文件范围](ANDROID_P08_SCOPE.md)分别覆盖私有结果核对及发送前模拟撤权。
- Android 的旧宿主仅对清单显示另存。相册进入 `requireCopyAllowed` 会拒绝，原 Rust bridge 也对 `export.copy` 直接拒绝。两条正式入口保持原状。对照个人固定提交 `19f1a301d1fd` 的 `personal/evidence/task-d607525df2d8/RESULTS.md` 和 `7f5ae6f78f0c` 的 `personal/evidence/task-1e62f8a7ce3b/RESULTS.md`，这些是 Headless 证据。
- 隔离 Android 宿主用 P06 原 `AlbumTask` 和红、蓝两张合成 PNG，封面为第 2 张。在 `023bf6d` 的只读归档提取原 `pawko-album-gate`（blob `be1f839544d74e09ae24bb2d165d8434befe936c`），与个人对照版本相同。将标准输入输出接口接为隔离宿主内的 Rust 函数，请求校验与目录描述符独占写入和回读不变。页面只发固定动作，路径与许可由隔离宿主固定。目标目录用应用自己的 `files/n05` 下四个合成目录，写前通过 `export.copy` 授权及原票再校验。

## 复跑

从 Android 工作区根目录按 [专属只读 AVD 步骤](ANDROID_P06_RESTART.md#复跑)启动并核对归属、包缺席及亮屏无锁。

```sh
NSH_SERIAL=emulator-5598 NSH_N05_PROBE=1 sh tools/nsh-native-p08-dual.sh window-voice
NSH_SERIAL=emulator-5598 NSH_N05_PROBE=album-regression sh tools/nsh-native-p08-dual.sh window-voice
```

N05 使用 P06 调试包 ID `com.example.pawkop06voice` 的独立构建。仅允许原专属 AVD，预检要求当时包未安装。第二条命令独立安装原 P06 页面，运行既有同进程相册和三种强停重开断言。原独立语音组与后台退出矩阵的历史结果见前述 P06 记录。

## Android 实窗结果

最终 N05 安装内，PID 17569、18333、19423 的 APK 摘要同为 `cde6fd6da4bcc316d61fadd1ab4c359725057543d077e54839a34f6ae0566025`。原操作、两个 Launcher 冷开都在专属 Android 15 arm64 AVD。命令退出 0。私有相册写入一次才进入另存测试，后续任务快照与私有 HTML 指纹始终不变。四个目标目录预置各自的哨兵，避免已存在同名目标掩盖授权行为。

| 实窗操作 | 回执与调用 | 磁盘独立核对 |
| --- | --- | --- |
| 预览、确认、执行私有导出 | 私有操作 `Done`，有原私有收据，目录适配器调用 0 次 | 私有 HTML 947 字节，封面二，目标目录零新增、零改写 |
| 预览并提交正常目录 | 适配器调用 1 次并返回 `written`，页面显示已回读 | 目标新增 1 份，和私有原件逐字节一致 |
| 同页预览受限目录、模拟撤权、再提交 | 当前旧票复查得 `Revoked`，页面显示目录许可不可用，适配器增量 0 | 受限目录无新增、无改写，正常副本和哨兵均保留 |
| 撤权后换 PID，点状态与再次提交 | 无恢复许可，授权得 `NotAuthorized`，适配器调用 0 次 | 四个目录与原私有相册不变 |
| 同页延迟交付 | 先调用 1 次并截留原返回。提交和核对仍为待核实，调用不增加。原页再次检查原许可后送达当次 `written`，页面才确认 | 迟到目录始终 1 份，后续零新增、零改写 |
| 已发出后丢回执并换 PID | 原 PID 调用 1 次，截留结果未交付。新 PID 的状态、再次提交、核对及模拟交付均未确认，适配器调用 0 次 | 丢回执目录仍只有原副本，零新增、零改写 |

三个目录副本都是 947 字节，SHA-256 为 `f65de8901d04bb5f603f672d688966edd30204e207dc1f1bbc68e87e23672f6d`，保留第二张封面。已确认的私有任务收据不用于确认三个另存副本。 [脱敏窗口与审计轨迹](ANDROID_N05_COPY.trace.txt)

## 构建和首轮记录

离线使用 NSH 0.11.1（`9b9260c`）、Android Build Tools 35.0.0、NDK 27.1.12297006。编译产物以 NDK `llvm-strip` 剥离，APK 内只有官方 AAR 经 D8 产生的一份 DEX 和一份 arm64 `libnsh.so`，都与打包输入逐字节一致。APK v2/v3 验签通过，单签名者，零请求权限，ELF 动态依赖为 Android 系统库。进程抽样见 Cargo、Rust、NDK、NSH、Android 打包和签名工具，宿主 PID 映射含 ART 和 `libnsh.so`。依赖树显示 JNI 来自官方 `nsh-platform-android`，Java 用于官方 Android 启动层、D8 和签名工具，无自写 Java。

首次静态检查报告新脚本导入顺序，调整后通过。首轮 N05 实窗完整通过。随后为预览票与暂存回执加上同一目标目录标识的核对，最终 APK 复跑也完整通过。保留构建中 `rust-objcopy` 缺 `libLLVM.dylib` 的宿主剥离告警，以及调试包 ID 占位告警。NDK 剥离、装包和实窗均成功。

首轮 P06 定向回归在同进程相册首次确认处退出 1。原驱动以完整矩阵的编号 22 区分进入相册组的时机，新定向入口从编号 0 开始，读取函数误用旧的待确认断言。定向入口现沿用原相册组读取检查，所有同进程与强停场景的状态、修订、写入和回读断言保持原样。

第二轮定向回归通过同进程、暂停待回执和已暂停三案，已完成案在读取应用私有状态时 ADB 退出 255。限定定向回归只在 NSH 页前台补取一次只读状态，并沿用原 PID 和回执序号断言。该处理不重新点击，不补发确认或导出。

第三轮定向回归退出 0。同进程相册只写一份。强停后重开的暂停待回执案写入 0 次，已暂停案经原流程重新授权、继续及确认后写入 1 次，已完成案只读原产物。三案均通过原草稿、收据、写入计数及同一私有任务核对。

结束时确认本轮测试包、设备 UI 临时目录和五轮构建目录已清除。按名称、路径、PID、端口和只读参数复核后关闭本轮 AVD，清理自建日志和临时材料，保留 AVD、缓存与固定输入。

## 证据口径和未验范围

系统输入点击 NSH 实窗，另用 Launcher 图标换进程重开。目标许可撤销、回执截留与交付由隔离宿主模拟。适配器实际写入、同步并回读，用其原返回做确认。测试驱动另用 `run-as` 比对文件名、设备号、inode、大小、mtime、摘要及相册字节。磁盘证据不交给页面，也不产生回执。

原 `AlbumRuntime::activate_recovery` 限 `private-album`，`AlbumTask::reconcile` 处理自己的待核实操作。固定目录适配器只有当次 `written`、`deny` 或 `unverified`，没有持久外部操作号或只读核对请求。跨进程的已发出标记由隔离夹具保留，用来继续观察待核实与无重发，不能证明正式 Android 能恢复待核实状态。正式接线仍缺目标目录 picker 会话与许可、可绑定原操作的持久回执和只读查询。真机、系统目录授权、真实媒体、厂商文件提供者与真实故障未验。
