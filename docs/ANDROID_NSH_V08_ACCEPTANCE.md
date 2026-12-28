# Android NSH v0.8：隔离探针与待验收

记录日期：2026-12-28。此记录不是产品验收通过；原有 42 项用例未重新执行，第三方插件仍属二期。真实相册页、正式宿主、跨端接力和个人应用未接通。

## 输入与环境

- 官方 [longbridge/nsh v0.11.1](https://github.com/longbridge/nsh/releases/tag/v0.11.1)，CLI 显示 `nsh 0.11.1 (9b9260c)`；官方 Android release AAR SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`，发行 zip SHA-256 `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`，已用随发行物提供的 SHA-256 文件校验。ABI 包含 arm64-v8a、armeabi-v7a、x86_64。
- Android SDK platform 35、build-tools 35.0.0、NDK 27.1.12297006，Rust 1.99.1；隔离模拟器 Android 15、API 35、arm64，独立应用 ID `local.pawko.nshprobe`，无手机连接。模拟器与构建输出均在本工作区 `build/`。
- 共享输入：`37cb29043547e58d6a69a1ab0d856b499cf16908` 的 `shared/album` 和 `shared/album-ui`，含 `1ed4dcb` 的策略原文；不合并分支。共用相册页离线构建成功，共享 Rust 4 项测试通过，Rust 库 Android arm64 交叉编译成功；共享相册页面在隔离 NshView 中出现「旅行相册」首帧，`album.snapshot` 固定返回 null、没有执行器，这不表示页面已接入业务。
- 同事的固定计数样例 `com.example.pawkotest` 1.0.0 build 1：包 SHA-256 `0c469e2022f08cfea37e0b15a29f616e1a32bb33b40d80a5df9ac76fb5e9d39b`，测试根公钥 SHA-256 `b0a37baa0dc0edbb341a7e185a9b058dfa5d418d793b1b407c1c531c59bb1f7d`。测试根只用于隔离探针，不是产品信任根。

## 本次观察

1. 独立 APK 中官方 `NshTrust.openPackage` 接受固定有效包；官方 `NshView` 在显示后的无障碍树出现 `[0][Tap]`，注入一次测试点击后出现 `[1][Tap]`，随后销毁视图，`send` 返回 false。固定样例不是相册页或真实业务。
2. 无效根被拒；`01 02 03` 包被拒，原因为 `bad magic`；对有效包最后一字节翻转后被拒，原因为 `the signature does not verify`。`setGrantedCapabilities` 对无效 JSON 返回 false、对 `{}` 返回 true，`setLimits(16,512,1000,100,1000)` 可调用；尚未证明实际能力被拒或限额被触发。
3. Android 独立 JNI 测试桥链接上述共享 Rust 库：测试身份的默认拒绝、测试授权后选择、旧 revision 拒绝、撤权拒绝、切换身份旧会话失效、旧身份 snapshot 拒绝、关闭后拒绝均通过。另对 `1ed4dcb` 策略原文交叉编译并运行原有 Rust 单测 1 项通过。这些都是固定数据模拟，非 Android 正式身份、系统授权、运行中视图撤权或真实写入。
4. 原有 `make android` 构建通过，输出 `local.pawko.travel` 0.3.0 APK，签名验证 v3 通过；该包未安装，也未包含本探针或正式 NSH 接入。`make test` 的 D01–D08 本次通过；它使用 JVM 临时身份与内存传输，不能算 Android 或双端真机结果，也不是全部 42 项验收。
5. 拟定接口的 Android `AlbumGuardImpl` 在隔离模拟器通过：选择第二张与确认得到 apply，已确认任务返回 duplicate，旧视图、旧 term、旧 revision、错误设备、撤权和越界封面返回 deny。它调用共享 Rust `decide` 和 `recheck`，`export.write` 与 `export.copy` 恒为 deny；已在模拟器以完成状态、测试摘要和目录标识验证未支持的 copy 被拒。后续 copy 必须使用宿主提供的目标目录标识并重查目录权限。此时 `AlbumGuard` 是探针构建时生成的临时接口桩，尚须与事项 96 的正式提交核对；测试调用者自行提供 allowed 和会话等数据，不是实际授权。JNI 返回值仅为测试时点的候选决策，不能当作后续执行授权。桥没有接入 `PawkoActivity`、页面或 `Engine`，正式产品构建没有启用它，保留原有可信界面。需要在可信会话和系统权限基础上与共享 Engine 持同一锁完成授权复核和副作用提交。
6. 官方 `NshTrust.openPackage` 文档说明接受包时持久推进最高 build。失败后版本回退、新增权限拒绝、丢失信任记录和重开路径未实测，不能通过删除记录绕过防回退；共用 trust `dda089e` 尚未接入。

## 复测

先使用官方 release zip 和其 `.sha256` 校验文件下载并校验，再解压；准备同事交接的上述固定样例与测试根，测试脚本会核对 AAR、样例和根摘要。先用 Android avdmanager 建立独立 `build/nsh-avd/pawko_nsh_test.avd`，从该工作区启动名称 `pawko_nsh_test` 的模拟器，指定独立 serial；脚本核对模拟器名和路径，拒绝真实设备。脚本会安装并卸载仅供测试的 `local.pawko.nshprobe`。

```sh
NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" \
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \
NSH_FIXTURE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/signed \
NSH_SERIAL=emulator-5598 sh tools/nsh-android-probe.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-android-policy-probe.sh
```

需本仓库可读取上述共享提交、Rust Android target 和已缓存 Cargo 依赖；构建脚本将提交快照提取到 `build/shared-37cb290`，不修改他人工作区。固定样例交接目录是临时输入；失效时需要重新取得相同摘要的文件。未提交任何测试根私钥、包、音频或模型。

## 未完成及验收边界

| 范围 | 状态 |
| --- | --- |
| N01、N02 | 未测：从对话生成、分账交互、两端安装包不变；固定计数器不算生成的个人应用。 |
| N03、N04 | 未测：真实账号/缓存隔离、系统权限交集、禁止网络和原生组件逐次鉴权；JNI 固定数据检查不能代替。 |
| N05 | 未测：实际相册预览后撤权及旧页零写入、在途回执核对。 |
| N06 | 仅测坏格式与篡改拒绝；吊销、不兼容、新增权限拒绝及可信回退未测。 |
| N07 | 未测：真实资源限额触发、语音打断、同时清单及真实录放。 |
| N08 | 未测：离线改名、新 TSX 草稿、重连唯一启用与手机独立生成/构建。 |
| 双端相册 | 未测：第二张封面、重复确认、目标端产物回读与写入次数、原端零重复写入、失联重试及指定暂停不影响清单。 |
| 真实模型、Mac、Android 真机 | 本次均未测试；没有连接手机，也未操作麦克风、录屏或系统权限。 |

正式接入还需要事项 96 提供共享 Engine 的可信身份和设备映射、持久 revision、同锁授权复核及提交接口，和双方可用的隔离测试数据与接力设备。仍须以实际执行端回执与产物为准，不由页面判断完成。
