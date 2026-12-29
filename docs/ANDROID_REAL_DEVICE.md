# Redmi K30 5G 真机隔离验收

本文件只记录真机实测，不把模拟器结果记作真机。模拟器、Mac 独立进程与历史记录仍见 [验收索引](ANDROID_INDEX.md) 及其链接。真机为任务提供的 `adb-a8012cb-mG27u7`（ADB 实际以该前缀加 mDNS 传输后缀连接，记录中略去后缀），未接触正式 `local.pawko.travel`、原播报实例、Mac 端口 42616、系统权限或网络设置。

## 固定输入

| 项目 | 固定值 |
|---|---|
| Android 树基线 | `5be0568`（接续 `59894b7`、`53fd021`、`df86963`、`ef1ae1b`） |
| P08 相册隔离 / P03-P04 交接 | 共用 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`；个人 `6c9e73ce710decaf9355f5781c3033a01e7c0af2` |
| P034 落盘丢应答 / 交接中断 | 共用 `4c6034be26e9a8b1bc9b9a70796ba482b18888db` / `a6c9470afeb55ac5b2cec57d056426798151fc2f`（含实验宿主 `97cfe2a`） |
| 官方 NSH Android SDK | 源码 `build/nsh-mac-source` 固定 `9b9260cd8ce04e797729e424c6188f79715bce85`；发行 ZIP `nsh-embed-android.zip` SHA-256 `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`，其中 `nsh.aar` SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`，`classes.jar` SHA-256 `062a8f5f3a62d3e92074879a1c5a4ff888379e2786a9ba71d1ee61e87b80b1bf`；运行库 0.11.1；离线输入 `/tmp/pawko-android-split-handoff-e5a64a` 五份材料摘要见脚本 |
| 工具链 | NDK `27.1.12297006`（`aarch64-linux-android30-clang`）、Rust `stable-aarch64-apple-darwin`、离线 `CARGO_HOME=build/pawko-native-929-cargo`、JDK 17.0.5、Android SDK build-tools 35.0.0 |
| 构建约束 | `native-index`、`relay`、`handoff`、`restart`、`interrupt`、`link-drop` 的 Rust 构建经 `sandbox-exec` 禁网并禁止 `java/javac/jar/jpackage/gradle/kotlinc` 进程；官方 NSH Android 离线 `appview` 的 Rust 编译仅禁网，打包、D8、密钥和签名按官方 NSH 后端例外使用 JDK 17.0.5。`Cargo.lock` 离线锁定；禁用 Rust wrapper 与增量。无自写 Java，不另写业务 UI、生成或签名框架。 |

## 只读核对

`sh tools/nsh-real-device-p08.sh audit` 的实际观察（完整行见 [真机逐项记录](ANDROID_REAL_DEVICE.trace.txt)）：

| 项目 | 观察值 |
|---|---|
| 机型 / 设备 | Redmi K30 5G（`Redmi_K30_5G`），Xiaomi，`picasso` |
| 系统 / API / ABI | Android 15 / API 35 / `arm64-v8a`（abilist `arm64-v8a,armeabi-v7a,armeabi`） |
| ROM | `ProjectPixelage-v2.6-picasso-15.0-UNOFFICIAL-20250413-0946`，显示构建 `BP1A.250305.020 release-keys`；`user` / `release-keys`，`debuggable=0`，`secure=1`，bootloader `locked=1`，verified boot `green` |
| 显示 | 物理 1080×2400，密度 420，override 378（测试 harness 旧断言为 1080×1920） |
| 存储 / 内存 | `/data` 31 GB 可用；内存 5482 MB 中仅 166 MB 空闲、swap 540 MB（低内存，非受控测试条件） |
| 电源 | 100%（AC），温度 28.2℃，当前 `mWakefulness=Awake` |
| 锁屏 | `secure=true`；初始屏幕熄灭且 `showing=true`、`deviceLocked=1`。仅发送 `KEYCODE_WAKEUP` 后 `showing=false`、`screenState=ON`、`deviceLocked=0`；未输入凭证、未滑动手势、未改锁屏或超时设置。修正后 `audit`/`blockers` 为只读，不再唤醒或重连；其余测试模式在核对固定身份后才唤醒并保持亮屏 |
| 模拟器识别 | `ro.kernel.qemu` 空、`ro.boot.qemu` 空、`ro.hardware=qcom`；`adb emu avd name` 退出 1（无输出） |
| 已装 Pawko | `local.pawko.travel`，`versionName=0.3.0`，`versionCode=3`，minSdk 30 / targetSdk 35，初装与更新 2026-12-26 23:40:09；`INTERNET` 已授予，`RECORD_AUDIO` **未授予**；检查时 `pid=` 为空。全程未启动、未卸载、未清数据、未改权限 |
| 测试包 | `com.example.pawkorealoffline`、`com.example.pawkop08window`、`com.example.pawkosplitrustoffline`、`com.example.pawkosplitrustprobe3` 检查时均未安装；本次所有测试包与 `/data/local/tmp` 私有目录均已回收 |

设备可用性：无线 ADB 在屏幕熄灭/空闲时会掉线（`error: closed` / `device offline`），`adb reconnect` 后需数轮（约数秒至 10 秒）恢复；该现象只属本机无线 ADB 传输，不代表应用网络。脚本在非只读测试期间发送 `KEYCODE_WAKEUP`（`input keyevent 224`）保持屏幕点亮，不输入凭证、不滑动、不触碰锁屏认证或任何系统设置；全局 `adb reconnect` 仅在确认没有其他设备连接时使用。`adb emu` 在物理机上退出 1；不能用 `adb emu avd name/path` 判断真机身份。

## 现有入口的真机评估

| 现有入口 / 模式 | 真机结果 | 证据与具体阻碍 |
|---|---|---|
| `tools/nsh-native-p08-dual.sh` `native-index`、`window`、`window-refusal`、`handoff`、`window-pair` | 全部退出 1，未接触设备 | 脚本第 9 行要求 `NSH_SERIAL=emulator-5598`，第 10–11 行要求 `adb emu avd name/path` 等于 `pawko_nsh_test` 和工作区 AVD 路径 |
| `tools/nsh-android-signed-appview-test.sh` | 退出 1，未接触设备 | 第 4–5 行要求 AVD 名称/路径；`offline/equal/upgrade/upgrade-revoke` 还要求 `NSH_SERIAL=emulator-5598`（第 10–13 行） |
| `androidTest/p08/transport.py` | 退出 1：`ValueError: isolated device and temporary path required` | 第 61–66 行硬编码 `emulator-5598` 与 AVD 检查 |
| `androidTest/p08/window.py`、`androidTest/nsh-rust-appview/window_driver.py` | 不适用于真机 | 硬编码 `emulator-5598`、`com.example.pawkop08window` 或 `com.example.pawkosplitrust*`、AVD 检查、1080×1920 边界 |
| `androidTest/nsh-rust-appview/drive_offline.py` | 原始版本不能直接用于真机；本提交经 `PAWKO_REAL_DEVICE` 分支复用 | 原第 22 行硬编码截屏 `(1080, 1920)`；现改为读取 `window_driver.SCREEN`（AVD 仍 1080×1920，真机 1080×2400） |

**真机可复测入口**：`tools/nsh-real-device-p08.sh`，只接受任务序列号 `adb-a8012cb-mG27u7` 或其记录过的 mDNS 传输序列号（任务序列号加 `._adb-tls-connect._tcp` 后缀）、机型、设备、API 35、ABI、ROM、`user`/`release-keys`，并拒绝 `emulator-` 与其他序列号；`audit`/`blockers` 只读，不唤醒、不重连。为复用同一份场景脚本，仅在显式环境变量 `PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7` 时，`transport.py`、`window_driver.py` 才接受该固定真机与固定测试包，且只接受上述两种序列号；未设置时原有 AVD 检查逐字保留。真机每次读取 UI 或点击前都在 `window_driver.foreground()` 中核对测试包进程、前台 Activity 及锁屏状态（`showing=false` 且 `screenState=SCREEN_STATE_ON`）；`appview` 在安装前、启动前和驱动 UI 前均确认锁屏状态，仅解析全部属于测试包的 UI 节点，日志只取测试进程 PID/UID，避免读取其他应用界面或整机日志。`drive_offline.py` 的标题像素核对使用 `screencap` 全屏帧缓冲，但只在前台为测试包且锁屏未显示时读取，并仅在内存中切取标题控件区域比对，不保存或输出其他屏幕内容。

## 真机实测

所有模式均从仓库根目录、离线缓存与固定输入就绪时运行；各次运行使用独立安装号、临时 `TMPDIR` 与设备私有目录，结束后清理。`audit`/`blockers` 只读；其他模式先核对设备身份，再点亮屏幕并保持无线 ADB。`appview` 在安装前、启动前与驱动 UI 前均确认 `showing=false` 且 `screenState=SCREEN_STATE_ON`，否则以 `REAL_APK_FLOW skipped` 退出，不把锁屏当成通过；读取 UI 前核对测试包前台，日志只取测试进程或测试 UID。

```sh
sh tools/nsh-real-device-p08.sh audit
sh tools/nsh-real-device-p08.sh blockers
sh tools/nsh-real-device-p08.sh native-index
sh tools/nsh-real-device-p08.sh relay
sh tools/nsh-real-device-p08.sh handoff
sh tools/nsh-real-device-p08.sh restart
sh tools/nsh-real-device-p08.sh interrupt
sh tools/nsh-real-device-p08.sh link-drop
sh tools/nsh-real-device-p08.sh appview
```

| 模式 | 真机实际观察 | 边界 |
|---|---|---|
| `native-index` | 三份 arm64 ELF 在真机 `/data/local/tmp` 以 `shell` 身份（uid 2000，`u:r:shell:s0`）运行：`pawko_album` 13 项、`pawko_personal_trust` 2 项（个人 `6c9e73c`）、`pawko_personal_shared` 1 项，共 **16/16 通过**；Cargo 依赖树无 `jni/jni-sys/jvm-sys`；ELF 摘要与 NEEDED 见记录（`libc/libdl` 或 `libc/libdl/libm`）。未生成 APK | 编译在主机；运行在真机 shell，非应用沙盒 |
| `relay` | 共用 `fbd0e94` 的 `p08-isolated` 手机 ELF 在真机、Mac 本机 Mach-O arm64 可执行文件在本机，8 个场景全通过（`deny`/`revoked`/`reject`/`approve-loss`/`approve`/`missing`/`interrupted`/`duplicate`）。`deny`/`revoked`：0 提交、0 字节、0 导出；`approve-loss`/`approve`/`duplicate`：首次 138 字节、1 次提交、1 次写入、1 个导出（979 字节密文）、后续查询 109 字节、零新增素材；`missing` 无导出仍待核实；`interrupted` 不自动重放。`P08_ANDROID_MAC_ISOLATED_OK` | 合成相册、ADB 传输、本机 Mac 进程；非 UI、非应用网络、非真实授权 |
| `handoff` | 共用 `fbd0e94` 的 P03/P04 交接 43 步通过：1 次提交 138 字节、1 次导出、14 个检查点、查询 545 字节、4 次迟到拒绝、封面 2、原草稿/范围/预览摘要一致；`P034_ANDROID_MAC_OK` | 合成相册、合成访谈与 ADB 私有信箱；非 UI、非真实录音/转写 |
| `restart` | 共用 `4c6034b` 的两次切换丢应答：56 个角色进程（14 真机 + 42 Mac）、2 次切换应答丢弃后重开复核；1 次提交 138 字节、1 次导出、14 个检查点、封面 2、摘要匹配、零重放写入；`P034_ANDROID_MAC_OK` | 切换应答丢失由固定夹具注入并重开进程核对（丢应答/进程重开模拟，非掉电模拟、非真实网络掉包或物理断电） |
| `interrupt` | 共用 `a6c9470` 的三组中断：`--agent-rebind`（4 真机/11 Mac 进程，2 检查点，0 导出）、`--agent-staged`（同）、`--interrupt`（真机 15 个进程/47 Mac 进程，15 检查点，1 次导出，8 次查询生成/6 次发送，4 次迟到，摘要匹配）；两组半交接阻断旧批准，主链三处退出 75 来自 Mac 执行端注入（`switch-agent`/`approve-loss`/`switch-scheduler`），不是手机进程退出；`P034_ANDROID_MAC_OK` | 退出点由夹具注入（进程退出模拟，非物理掉电）；未验断电后文件系统损坏 |
| `link-drop` | 新增真机传输断链模拟：在 Mac 已暂存后、Mac 写入后各执行一次 `adb -s <serial> reconnect`（仅在确认无其他设备连接后调用；轮询只等待该指定设备恢复，4–8 轮，每轮间隔 1 秒，轮数非精确掉线秒数），重连后继续 recover/query/accept；1 次提交 138 字节、1 次写入、1 个导出不变、2 次重连、3 次恢复/接收、2 条 109 字节查询、封面 2、摘要匹配；`P08_REAL_LINK_DROP_OK` | 只模拟无线 ADB 传输中断，不是应用网络栈断网；未改手机网络/VPN/飞行模式 |
| `appview` | 官方 NSH Android SDK 0.11.1 签名的离线 AppView 测试包 `com.example.pawkorealoffline`：见下表与完整流程 | 单应用离线分账页，合成证书/身份；非正式客户端、非跨端、非真实模型 |

### `appview` 构建、APK、进程与结果

一次完整通过轮（`run_id=8211BB120815427F95FED3E698A0664B`）的记录：

- **APK**：SHA-256 `31f7653fbda7dfdebc505eefbf5a3bbb8c55bfb56a83429548875ac70f8014f5`，大小 27,566,685 字节；APK v2、v3 验签为 true（v1/v3.1/v4 false）；`aapt2 dump permissions` 只有包名，无 `uses-permission`；`classes.dex` SHA-256 `cf4e96738d07ad2164baa71129c6c64347c1d0461dd3cd28509cbc18fa48506c`；`lib/arm64-v8a/libnsh.so` SHA-256 `d31f45a86b88bd0ad7fc73d1e059fb75c0f01b628ab61e026f2323b62382a7b5`（NEEDED：`liblog/libjnigraphics/libandroid/libdl/libm/libc`）。每轮生成新的临时密钥与证书（有效期 24 小时），APK 摘要按轮变化，不跨轮回填。
- **安装与进程**：`adb install --no-incremental` 成功；`versionCode=1`、`minSdk=26`、`targetSdk=35`、`versionName=1.0`；进程 `u0_a356`（uid 10356，Groups 9997/20356/50356），`/proc/<pid>/status` 的 Uid/Gid 均为 10356；无声明或授予的 Android 权限。
- **窗口与健康**：启动为 `COLD`、`TotalTime=523 ms`；`topResumedActivity` 为该测试 Activity；UI 树 41 个节点、仅本测试包；日志 `SYNTHETIC_SAME_VIEW_FRAME_PIXEL_HEALTHY run=...`（官方 NSH 内视图的布局、帧提交、PixelCopy 与当前会话健康回执均走到）。
- **完整离线流程**（`drive_offline.py` 真机路径，屏幕点亮且 `showing=false`）：`N08_SLIDER 成人A weight [6,10,10]`（69.23/115.39/115.38）→ `N08_PROCESS_REOPEN cached no_replay` → `N08_RENAMED`（标题改名，输入/源包未改，claims=0）→ `N08_SLIDER [4,10,10]`（50.00/125.00/125.00）→ `N08_PENDING`（requests=1、claims=0、activations=0）→ `N08_PROCESS_REOPEN pending no_replay` → `N08_SLIDER [3,10,10]`（39.13/130.44/130.43）→ `N08_MOCK_HANDOFF`（deliveries=1、activations=0）→ `N08_APPROVED`（claims=1、activations=1）→ `N08_PROCESS_REOPEN enabled`（build=2，no_replay）→ `N08_VISIBLE_HOST_TITLE_PIXELS_PERSISTED`（宿主标题像素持久）→ `N08_SLIDER Quick adjust [6,10,10]` → `N08_WINDOW_CACHED_RENAME_QUEUE_RESUME_ONCE_OK`，退出 0。
- **清理**：卸载 `com.example.pawkorealoffline` 成功，`local.pawko.travel` 仍在且未被操作；`/data/local/tmp` 测试目录回收。

### 发现的失败样本与修复

首次在真机跑完整 `appview` 流程时，`N08_APPROVED` 后 `restart("enabled")` 失败：日志 `nsh::component: native component panicked in 'factory'`，新进程未产生 `N08_CACHE stage=enabled`（失败样例保留在 trace 中）。定位：当前树 `androidTest/nsh-rust-appview/offline.rs`（`bed84ef` 引入）断言 `verified.app.version == build.to_string()`；而固定离线签名器 `948c31b` 的 build 1/2 两个包都写 `version: "1"`，只有 `equal` 模型候选包写 `version = build.to_string()`。因此离线流程在 build 2 重开时必然 panic；这同样会使模拟器 `L` 入口在 `bed84ef` 之后失效（本轮未在 AVD 复跑）。修复为按特性区分：`equal` 仍断言 `build.to_string()`，非 `equal` 断言 `"1"`。修复后同一真机完整流程通过。另在 `window_driver.events()` 增加 panic 行输出以便定位（仅失败时打印）。

## 未验与阻碍

- **未在真机执行 P08 双窗口 UI 场景**（`window`、`window-refusal`、`window-pair`）：现有入口与 `window.py` 强制 AVD 序列号/路径，并依赖 Mac `PawkoReview.app` 窗口、可调试 `com.example.pawkop08window` 的 `run-as` 私有信箱、1080×1920 坐标/边界；本轮未改这些 UI 入口。真机侧以共用 Rust 状态机的 headless 场景（`relay`、`handoff`、`restart`、`interrupt`、`link-drop`）与官方 NSH AppView 离线实窗流程（`appview`）覆盖，不把二者等价为双窗口 UI 通过。
- **未在真机执行** `nsh-android-signed-appview-test.sh` 的 `cross`/`equal`/`upgrade`/`upgrade-revoke`/`revoke`/`badpixel`/`focus` 模式：其中 `equal` 依赖外部 `/tmp` 原始模型材料与有效证书窗口，`cross`/`upgrade` 依赖两版签名材料；本轮只跑离线流程。
- **未验证**：真实系统权限授予/撤销、真实目录授权、麦克风/扬声器/录屏/合成播报听感、锁屏认证与解锁、真机重启/物理掉电/文件系统损坏、应用网络栈断网或外网、云/模型生成与人工转译、真人确认、正式 `local.pawko.travel` 启动、正式跨端配对与双真机、长期资源与低内存压力、系统防回滚。
- **补充的模拟项与双窗口中断**：`restart`（切换应答丢失并重开）、`interrupt`（夹具注入三处 Mac 执行端退出 75 并重开真机进程，进程退出模拟）和 `link-drop`（两次真实无线 ADB 重连，传输断链模拟）已在本真机执行；它们不是物理掉电模拟、不是应用网络栈断网，也不是双窗口 UI 中断；物理掉电/真实应用断网仍未验证。双窗口中断未新增、未在真机执行：`window`/`window-refusal`/`window-pair` 仍依赖 AVD 专用 `window.py`、Mac `PawkoReview.app` 窗口和可调试测试包信箱，需另加真机分支与 1080×2400 坐标核对后才能测试；不能用上述 headless 模拟替代双窗口 UI 通过。
- **限制**：真机为低内存（约 166–281 MB 空闲）且无线 ADB 在屏幕熄灭时会掉线；测试期间只发 `KEYCODE_WAKEUP` 保持连接，未改系统设置、权限或正式应用数据。`link-drop` 只模拟无线 ADB 传输中断，`interrupt` 的退出点由夹具注入，均非物理掉电或真实网络栈断网。

## 独立核验与修正（2026-12-30）

接手旧会话提交 `2f2e7e0` 后，只读复核了最终 diff、提交和逐项记录，并对入口做了安全性修正：

- 序列号只接受任务序列号 `adb-a8012cb-mG27u7` 或记录过的 mDNS 传输序列号，拒绝其他序列号和前缀伪装；全局 `adb reconnect` 只在确认没有其他设备连接时调用。`transport.py`、`window_driver.py`、`link_drop.py` 同步收紧。
- `audit`/`blockers` 保持真正只读，不发送 `KEYCODE_WAKEUP`、不重连；其余模式先核对固定身份，再点亮屏幕并保持无线 ADB。
- 修复 `blockers` 用命令输出覆盖临时目录变量 `out`、退出时可能误删任意路径的问题：诊断文本改用独立变量，清理只接受校验过的 `build/real-device-p08.XXXXXX` 与固定 `/data/local/tmp` 私有目录模式。
- `appview` 在安装前、启动前和驱动 UI 前均检查锁屏（明确匹配 `showing=false` 且 `screenState=SCREEN_STATE_ON`），否则不安装、不读 UI 并退出；读取 UI 前确认测试包在前台，仅接受节点全部属于本测试包的界面树；日志改为按测试进程 PID 或测试 UID 过滤；包查询失败立即停止，安装前再次查询且不传替换参数；真机 `window_driver.foreground()` 在每次读取 UI 或点击前核对进程、前台 Activity 和锁屏状态，`caption_pixels` 也只在该状态下读取全屏帧缓冲并在内存切取标题区域。
- 独立复跑 `audit`、`blockers` 和完整 `appview` 离线流程（`be3d543` 状态）：`run_id=07C8822D5DB84E768150D2A250665F8A`，APK SHA-256 `3168d208f8f08d01ba66186e3d2d80edefcfa1d9d7fc130a29f390a0bbf6a7d1`，v2/v3 验签、权限声明 0，进程 uid 10357，完整流程 `REAL_APK_FLOW exit=0`、`REAL_DEVICE_APPVIEW_OK`；结束后 `local.pawko.travel` APK 摘要仍为 `40b737b9a06cf279428ebdf948448ab917406d74c9922c0f2bb3c7f4a699f2b4`，权限未变，测试包与 `/data/local/tmp` 本轮目录无残留。逐项输出见 [trace 末尾](ANDROID_REAL_DEVICE.trace.txt)。
- 后续收紧验证（未再次整轮安装）：用模拟 adb 确认包查询失败、已有测试包安装、锁屏 `showing=true`、缺少 `screenState=SCREEN_STATE_ON` 及 adb 失败均拒绝继续，且未创建临时目录残留；真实设备 `keyguard_clear` 实测返回 0（`showing=false` 且 `screenState=SCREEN_STATE_ON`）；`sh -n`、Python 语法与 `git diff --check` 通过。`link_drop.py` 轮询仅等待指定设备恢复，不再调用全局 `adb reconnect offline`。
- 修正文档和 trace：`interrupt` 的三处退出 75 来自 Mac 执行端（真机侧 15 个进程）；Mac 侧为 Mach-O arm64 可执行文件；`9102f1…` 是发行 ZIP，AAR 为 `627bfdf9…`；`link-drop` 轮询次数不能直接当作精确掉线秒数，且 ADB 重连不是应用网络断网；trace 已去除完整 mDNS 序列号后缀和主机绝对路径。本页 APK/`libnsh.so` 摘要按轮记录，每轮临时密钥与构建临时路径不同，跨轮不作为固定输入。

## 复测前提

1. 无线 ADB 设备在线（脚本只接受任务序列号 `adb-a8012cb-mG27u7` 或其记录过的 mDNS 传输序列号；不传 `NSH_SERIAL` 时按固定值解析唯一设备；`audit`/`blockers` 不做唤醒或重连）。
2. 本工作区离线缓存与固定输入就绪（见上表）；`build/nsh-mac-source` 与 `build/nsh-official` 为固定提交/摘要；`/tmp/pawko-android-split-handoff-e5a64a` 五份材料通过脚本内摘要校验。
3. `appview` 需屏幕点亮且未显示安全锁屏（`dumpsys window policy` 的 `showing=false`）；安装前和驱动 UI 前都会检查，否则跳过并退出，不将锁屏状态记为通过。
4. 不操作 `local.pawko.travel`、原播报实例、端口 42616；不安装其他测试包；脚本只卸载自己安装的固定测试包并回收本轮 `/data/local/tmp` 私有目录。
5. 若后续要在真机补双窗口 UI 中断，先为 `window.py`/`nsh-p08-window.sh` 增加固定真机分支、前台/锁屏守卫及 1080×2400 边界，再单独记录，不能与本次 headless 结果混算。
