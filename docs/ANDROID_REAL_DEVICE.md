# Redmi K30 5G 真机隔离验收

本文件只记录真机实测，不把模拟器结果记作真机。模拟器、Mac 独立进程与历史记录仍见 [验收索引](ANDROID_INDEX.md) 及其链接。真机为任务提供的 `adb-a8012cb-mG27u7`（ADB 实际以该前缀加 mDNS 传输后缀连接，记录中略去后缀），未接触正式 `local.pawko.travel`、原播报实例、Mac 端口 42616、系统权限或网络设置。当前轮基于提交 `d744674`，在真机接通 P08 双窗口 UI、双窗口中断和签名 AppView 模式，并另开独立 Equal 签名轮。

## 当前入口状态

本次只读 ADB 预检为空，未进入真机安装、前台或签名流程。原 `c0d41d3` 的五轮、后续收紧和离线失败各保留原记录。[签名 AppView 五轮 AVD](ANDROID_SIGNED_AVD_FIVE.md) 使用专属模拟器与独立签名材料，当前真机五轮仍缺。U 新签名开关只限专属 AVD，固定真机安装入口继续检查原输入与证书期限。

## 固定输入

| 项目 | 固定值 |
|---|---|
| Android 树基线 | `d744674`（前序 `2f2e7e0`、`be3d543`、`5be0568` 等）；本轮未改正式 `local.pawko.travel` |
| P08 相册隔离 / P03-P04 交接 | 共用 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`；个人 `6c9e73ce710decaf9355f5781c3033a01e7c0af2` |
| P034 落盘丢应答 / 交接中断 | 共用 `4c6034be26e9a8b1bc9b9a70796ba482b18888db` / `a6c9470afeb55ac5b2cec57d056426798151fc2f`（含实验宿主 `97cfe2a`） |
| 官方 NSH Android SDK | 源码 `build/nsh-mac-source` 固定 `9b9260cd8ce04e797729e424c6188f79715bce85`；发行 ZIP `nsh-embed-android.zip` SHA-256 `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`，其中 `nsh.aar` SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`，`classes.jar` SHA-256 `062a8f5f3a62d3e92074879a1c5a4ff888379e2786a9ba71d1ee61e87b80b1bf`；运行库 0.11.1；U 离线材料 `/tmp/pawko-android-split-handoff-e5a64a` 五份摘要见脚本 |
| 真机 Mac 窗口 | `PawkoReview.app` 从固定 `714a4bd9e57e4b04b04688c695ac4966a1697771` 构建（共享 `fbd0e943…`，`--refusal` 分支使用 `54446f4d…`）；窗口为真实 AppKit 窗口，`P08_REVIEW_WINDOW` 指向 `Contents/MacOS/PawkoReview`，辅助进程为 `Contents/Helpers/p08-isolated` |
| 工具链 | NDK `27.1.12297006`（`aarch64-linux-android30-clang`）、Rust `stable-aarch64-apple-darwin`、离线 `CARGO_HOME=build/pawko-native-929-cargo`、JDK 17.0.5、Android SDK build-tools 35.0.0 |
| 构建约束 | `native-index`、`relay`、`handoff`、`restart`、`interrupt`、`link-drop`、P08 窗口 Rust 构建经 `sandbox-exec` 禁网并禁止 `java/javac/jar/jpackage/gradle/kotlinc` 进程；官方 NSH Android 离线 `appview`/签名 AppView 的 Rust 编译仅禁网，打包、D8、密钥和签名按官方 NSH 后端例外使用 JDK 17.0.5。Equal 独立签名轮只使用 Rust `nsh-package` 与临时密钥，不新增 Java 代码。`Cargo.lock` 离线锁定；禁用 Rust wrapper 与增量。无自写 Java，不另写业务 UI、生成或签名框架。 |

## 只读核对（本轮测试结束时，设备清理后）

`sh tools/nsh-real-device-p08.sh audit` 的实际观察（完整行见 [真机逐项记录](ANDROID_REAL_DEVICE.trace.txt)）：

| 项目 | 观察值 |
|---|---|
| 机型 / 设备 | Redmi K30 5G（`Redmi_K30_5G`），Xiaomi，`picasso` |
| 系统 / API / ABI | Android 15 / API 35 / `arm64-v8a`（abilist `arm64-v8a,armeabi-v7a,armeabi`） |
| ROM | `ProjectPixelage-v2.6-picasso-15.0-UNOFFICIAL-20250413-0946`，显示构建 `BP1A.250305.020 release-keys`；`user` / `release-keys`，`debuggable=0`，`secure=1`，bootloader `locked=1`，verified boot `green` |
| 显示 | 物理 1080×2400，密度 420，override 378 |
| 存储 / 内存 | `/data` 约 26 GB 可用；内存 5482 MB 中约 222 MB 空闲（低内存，非受控测试条件） |
| 电源 / 锁屏 | 100%（AC），温度 24.9℃，`mWakefulness=Awake`；`showing=false`、`secure=true`、`screenState=SCREEN_STATE_ON`、`deviceLocked=0`。全程未输入凭证、未滑动手势、未改锁屏或超时设置 |
| 模拟器识别 | `ro.kernel.qemu` 空、`ro.boot.qemu` 空、`ro.hardware=qcom`；`adb emu avd name` 退出 1（无输出） |
| 已装 Pawko | `local.pawko.travel`，`versionName=0.3.0`，`versionCode=3`，minSdk 30 / targetSdk 35，初装与更新 2026-12-26 23:40:09；APK SHA-256 仍为 `40b737b9a06cf279428ebdf948448ab917406d74c9922c0f2bb3c7f4a699f2b4`；`INTERNET` 已授予，`RECORD_AUDIO` **未授予**；检查时 `pid=` 为空。全程未启动、未卸载、未清数据、未改权限 |
| 测试包与临时目录 | `com.example.pawkorealoffline`、`com.example.pawkop08window`、`com.example.pawkosplitrustoffline`、`com.example.pawkosplitrustequal`、`com.example.pawkosplitrustequalfresh`、`com.example.pawkosplitrustinflight`、`com.example.pawkosplitrustprobe3` 最终均未安装；`/data/local/tmp/pawko-*` 无残留；主机 `build/real-device-p08.*` 与 `build/nsh-split-window.*` 无残留 |

设备可用性：无线 ADB 在屏幕熄灭/空闲时会掉线；非只读真机入口只核对固定身份后发送 `KEYCODE_WAKEUP` 保持亮屏，不输入凭证、不滑动、不触碰锁屏认证或系统设置。只读 `audit`/`blockers` 不唤醒、不重连；全局 `adb reconnect` 只在确认没有其他设备连接时调用。`adb emu` 在物理机上退出 1；不能用 `adb emu avd name/path` 判断真机身份。

## 入口、白名单与守卫

**真机可复测入口**：`tools/nsh-real-device-p08.sh`。只接受任务序列号 `adb-a8012cb-mG27u7` 或任务序列号加 `._adb-tls-connect._tcp` 后缀的实际 mDNS 序列号；核对机型、设备、API 35、ABI、ROM、`user`/`release-keys`、非 QEMU 和硬件属性，拒绝 `emulator-` 与其他序列号。`audit`/`blockers` 只读，不唤醒、不重连。

为复用同一份场景脚本，仅在显式环境变量 `PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7` 时：

- `androidTest/p08/transport.py`、`androidTest/p08/window.py`、`androidTest/p08/link_drop.py` 接受该固定真机与上述两种序列号；`androidTest/p08/window.py` 仅接受 `com.example.pawkop08window`，真机边界为 `(1080, 2400)`，AVD 仍为 `(1080, 1920)`。
- `tools/nsh-p08-window.sh` 增加真机分支（机型/设备/类型/tag/非 QEMU/ABI/SDK/固定提交校验），保留原 AVD 检查在 `else` 分支逐字不变；安装前、每个场景安装/启动前再次确认包不存在并检查 `showing=false` 且 `screenState=SCREEN_STATE_ON`。
- `tools/nsh-android-signed-appview-test.sh` 增加真机分支（同一固定身份校验和固定提交/官方 ZIP 摘要）；原 AVD 检查保留在 `else` 分支逐字不变；`equal-fresh` 仅真机开放，未放宽 AVD 模式。
- `androidTest/nsh-rust-appview/window_driver.py` 真机分支接受固定真机、固定测试包映射（`offline`、`equal`、`upgrade`、`upgrade-revoke`）和 `(1080, 2400)`；真机每次 `ui`/`tap` 前经 `foreground()` 核对测试进程 PID、前台 `topResumedActivity` 与锁屏；AVD 原检查不变。
- `androidTest/p08/window.py` 每次读取 UI 或点击前调用 `ready()` 核对当前测试进程 PID、前台 Activity 和锁屏状态；UI 坐标从本包控件实际 bounds 计算，不再依赖 1080×1920 硬编码；仅接受全部属于测试包的 UI 树。

未授权设备拒绝自测（不触碰设备）：
`NSH_SERIAL=emulator-5598 sh tools/nsh-real-device-p08.sh audit` 退出 1（`real device entry refuses an emulator serial`）；`PAWKO_REAL_DEVICE=adb-other NSH_SERIAL=adb-other sh tools/nsh-android-signed-appview-test.sh` 退出 1；`PAWKO_REAL_DEVICE=adb-a8012cb-mG27u7 NSH_SERIAL=emulator-5598 sh tools/nsh-p08-window.sh … window` 退出 1（`real window entry accepts only the pinned Redmi serial`）；带真机环境运行 `window.py` 且序列号为 `emulator-5598` 退出 1（`pinned physical device and isolated package required`）。`sh -n`、Python `compile()`、`git diff --check` 均通过。

## 真机实测：d744674 历史基线轮

以下为前序轮已验证并保留的实测，不与本轮新场景混算：

| 模式 | 真机实际观察 | 边界 |
|---|---|---|
| `native-index` | 三份 arm64 ELF 在真机 `/data/local/tmp` 以 `shell` 身份（uid 2000，`u:r:shell:s0`）运行：`pawko_album` 13 项、`pawko_personal_trust` 2 项（个人 `6c9e73c`）、`pawko_personal_shared` 1 项，共 **16/16 通过**；Cargo 依赖树无 `jni/jni-sys/jvm-sys`；ELF 摘要与 NEEDED 见记录。未生成 APK | 编译在主机；运行在真机 shell，非应用沙盒 |
| `relay` | 共用 `fbd0e94` 的 `p08-isolated` 手机 ELF 在真机、Mac 本机 Mach-O arm64 可执行文件在本机，8 个场景全通过；拒绝/撤权 0 提交 0 导出；批准/丢回执/重复注入 1 提交 138 字节、1 写入、1 导出（979 字节密文）、零新增素材；`P08_ANDROID_MAC_ISOLATED_OK` | 合成相册、ADB 传输、本机 Mac 进程；非 UI、非应用网络、非真实授权 |
| `handoff` | 共用 `fbd0e94` 的 P03/P04 交接 43 步通过：1 次提交 138 字节、1 次导出、14 个检查点、查询 545 字节、4 次迟到拒绝、封面 2；`P034_ANDROID_MAC_OK` | 合成相册、合成访谈与 ADB 私有信箱；非 UI、非真实录音/转写 |
| `restart` | 共用 `4c6034b` 的两次切换丢应答：56 个角色进程（14 真机 + 42 Mac）、2 次切换应答丢弃后重开复核；1 次提交、1 次导出、14 检查点、零重放写入；`P034_ANDROID_MAC_OK` | 丢应答/进程重开模拟，非掉电、非真实网络丢包 |
| `interrupt` | 共用 `a6c9470` 的三组中断：两组半交接阻断旧批准（2 检查点，0 导出），主链三处退出 75 来自 Mac 执行端注入（真机侧 15 个进程，15 检查点，1 次导出，摘要匹配）；`P034_ANDROID_MAC_OK` | 退出点由夹具注入（进程退出模拟，非物理掉电） |
| `link-drop` | 在 Mac 已暂存后、Mac 写入后各执行一次 `adb -s <serial> reconnect`（仅在确认无其他设备连接后；只轮询指定设备恢复）：1 次提交 138 字节、1 次写入、1 个导出不变、2 次重连、3 次恢复/接收、2 条 109 字节查询、封面 2、摘要匹配；`P08_REAL_LINK_DROP_OK` | 只模拟无线 ADB 传输中断，不是应用网络栈断网 |
| `appview` | 官方 NSH Android SDK 0.11.1 签名的离线 AppView 测试包 `com.example.pawkorealoffline`（单轮 APK SHA-256 `31f7653f…`，v2/v3 验签，权限声明 0，uid 10356）：实窗健康、完整离线流程含滑块 [6,10,10]→[4,10,10]→[3,10,10]→v2 [6,10,10]、三次进程重开不重放、宿主标题像素持久；期间定位并修复 `offline.rs` build 2 版本断言回归（`bed84ef` 引入）；完整流程通过 | 单应用离线分账页，合成证书/身份；非正式客户端、非跨端、非真实模型 |

## 真机实测：P08 双窗口 UI 与双窗口中断（2026-12-29 UTC；当地 2026-12-30）

命令（每次使用独立测试安装与临时目录，结束后卸载并回收）：

```sh
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh window
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh window-refusal
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh window-pair
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh window-interrupt
```

| 模式 | 轮次证据（每轮临时密钥重签，APK 摘要按轮变化） | 真机结果 |
|---|---|---|
| `window` | APK SHA-256 `856b0977d9e8289b1b09d5f81d0148096685ed2895bf0c010a8fe370c01df3a6`，25,686,692 字节；`P08_APK_PERMISSIONS` 仅包名，`P08_APK_GRANTS` 空；`run-as`/应用 uid 10358；安装号与包名固定；场景 `deny`、`revoked`、`approve-loss` | 退出 0；`P08_NSH_WINDOW_ANDROID_MAC_OK window`、`REAL_DEVICE_window_OK`；拒绝/撤权 0 提交 0 导出；`approve-loss` 1 提交 138 字节、1 写入、1 导出、查询 109 字节、封面 2 |
| `window-refusal` | APK SHA-256 `f63c8f0b5aec27b3efedcb6847f4f7f5cb47bfa03c4fb5af32b1c69a68bc62f7`，25,686,692 字节；仅包名权限、空 grants；五次安装 uid 10362–10366；`P08_MAC_PIN 714a4bd9e57e4b04b04688c695ac4966a1697771`；场景 `window-local-deny`、`window-reject`、`window-withheld`、`window-close`、`window-positive` | 退出 0；`REAL_DEVICE_window-refusal_OK`；Mac 实窗 `reject` 已作拒绝决定且导出 0，`withheld` 为已拒绝但手机未取得有效回执，`close` 属于未作决定；三者手机均保持待核实、查询 unknown、导出 0，本地拒绝与 `approve-loss` 对照通过；五个场景均 `P08_NSH_WINDOW_ANDROID_MAC_OK` |
| `window-pair` | APK SHA-256 `4c60e9306d6437a1788fc2aca1fe7f026c9e1b5ecf29023400c380afe58e84fd`，25,686,692 字节；仅包名权限、空 grants；两次安装 uid 10360/10361；`P08_MAC_PIN 714a4bd9…`；场景 `window-reject` + `window-pair`（`handoff`） | 退出 0；`REAL_DEVICE_window-pair_OK`；Mac 实窗拒绝后旧票失效；双窗口切日期优先后旧批准 exit 2、新票 `approve-loss` 写一次、查询 109 字节 verified、唯一导出一致、封面 2 |
| `window-interrupt` | APK SHA-256 `a3d2d148f2f53b0d10fb48d13d6f19f8aaf5221b9aaa1cbd398173a2707e4fcc`，25,686,692 字节；仅包名权限、空 grants；uid 10359；`P08_MAC_PIN 714a4bd9…`；场景 `interrupt`（`manual` 窗口 READY 后 SIGKILL） | 退出 0；`REAL_DEVICE_window-interrupt_OK`；见下述中断序列 |

四轮共同检查（其中 `window` 是手机真实 NSH 窗口加 Mac 独立进程 `p08-isolated`，没有 Mac 实窗；`window-refusal` 的 mac-reject/mac-withheld/mac-close、`window-pair` 和 `window-interrupt` 使用真实 Mac `PawkoReview.app` 窗口；`window-refusal` 的 local-deny 为本地拒绝，positive 为 Mac 进程 approve-loss 对照）：

- **锁屏/前台**：安装前与启动前 `P08_WINDOW_KEYGUARD` 均为 `showing=false secure=true screenState=SCREEN_STATE_ON`；`window.py` 在每一次 `uiautomator dump` 与 `input tap` 前等待并核对当前 PID、前台 Activity、锁屏状态；锁屏显示时不做任何操作。真机实际控件 bounds 位于 1080×2400 内（例如查看/拒绝/允许/核对按钮中心 y=506/633/761/889/1271；x=540），没有按 AVD 比例硬缩放或硬编码点击坐标。
- **私有信箱与权限**：`com.example.pawkop08window` 以 `run-as` 取得应用 uid 10358–10366（`u:r:runas_app:s0`），`window.py` 校验私有 `files/<install>` 权限 `700`、属主为应用 uid，私有目录不含系统权限授予；APK `aapt2 dump permissions` 只有包名，无 `uses-permission`，`P08_APK_GRANTS` 为空；`deny` 场景 `P08_PROCESS foreground=1 android_art=1 libnsh_loaded=1`。Mac 侧 `PawkoReview.app` 为固定提交构建的实际窗口，批准凭证不传回 Android。
- **目录与摘要**：每次安装前再次查询包不存在，安装不传 `-r/-R`，每个场景后卸载并确认包消失；`P08_APK_AUDIT` 校验 APK 可执行成员与官方 D8/NDK 产物一致；临时 `/data/local/tmp/pawko-p08-ui-XXXXXXXX` 与主机 `build/real-device-p08.*` 在退出时回收。各轮 APK/`libnsh.so` 摘要不同属每轮临时密钥和构建临时路径，不作为固定输入。
- **双窗口中断序列**（`window-interrupt`）：共同 `fbd0e94`、可调试测试包私有信箱和固定 Mac Review.app。Android 提交两张后，Mac 本地 receive 仍为 ready/0 导出；`manual` 模式实际窗口发出 `P08_WINDOW_READY` 后，由测试控制器只向本轮新建的 Mac 窗口子进程发送 SIGKILL（`P08_WINDOW_INTERRUPTED after=READY signal=SIGKILL`，退出 -9），未触发 `PRESS`、无决策、无导出（`P08_PAIR_MAC_WINDOW_INTERRUPTED press=0 decision=absent exports=0`）。随后共三次查询：第一次手机仅查询，Mac 返回 `unknown`、`write_calls=0`、dispatch 摘要不变、导出仍 0；再强制停止并重开 Android 测试包（同一私有信箱、源已离线），第二次仅查询仍 `unknown`、0 提交/0 导出（`P08_PAIR_PHONE_RESTART_INTERRUPT query=109 submissions=0 exports=0`）；最后用原票重新打开 Mac 实窗 `approve-loss`，写一次并丢回执，第三次核对得到 `verified`、封面 2、唯一导出（inode/mtime/摘要前后一致）。结果 `P08_PAIR_INTERRUPT_OK mac_window_killed=1 android_restart=1 recovery_probes=2 submissions=1 exports=1 cover=2 same_export=1`（三次查询为两次 unknown、一次 verified）。这是双窗口 UI 的进程被杀/应用重开中断，不是物理掉电或应用网络断网。

## 真机实测：签名 AppView 模式（2026-12-29 UTC；当地 2026-12-30）

命令（每个模式单次安装、结束后卸载；均先在真机核对固定身份与锁屏/前台）：

```sh
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh signed-appview-offline
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh signed-appview-equal
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh signed-appview-equal-fresh
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh signed-appview-upgrade
NSH_SERIAL=adb-a8012cb-mG27u7 sh tools/nsh-real-device-p08.sh signed-appview-upgrade-revoke
```

| 模式 | 测试 APK / 包 | 证书与主机时间（UTC） | 真机结果 |
|---|---|---|---|
| `upgrade`（U） | `com.example.pawkosplitrustinflight`；APK SHA-256 `3605f8a6a7c5031f5b543b697534bd659fc60b9fc74c032d2d3bf5774df2036c`，27,558,493 字节；权限仅包名，`SIGNED_APPVIEW_GRANTS` 空 | v1/v2 `not_before=1798511425`（2026-12-29T02:30:25Z），`not_after=1798597885`（2026-12-30T02:31:25Z）；记录时 `host_unix=1798569870`（18:44:30Z） | 退出 0；`SIGNED_APPVIEW_FOREGROUND pid=21269`；`CROSS_HEALTHY build=1/2`、旧调用拒绝、`CROSS_8_V2_UPDATED_ONCE_READBACK`、重启审计 `count=1 weights=[4,10,10]`、`SIGNED_APPVIEW_CROSS_upgrade_RESTART_NO_REPLAY_OK` |
| `upgrade-revoke`（U） | 同一 `com.example.pawkosplitrustinflight`；APK SHA-256 `353d2a275fd77335fd6a57bd514a0d8c19d359ec49181ecbe5aeb6a1906d55a6`，27,558,493 字节；权限仅包名、空 grants | 同一 U 区间；记录时 `host_unix=1798570064`（18:47:44Z） | 退出 0；`pid=23149`；旧调用拒绝 `reason=stale or denied`、`CROSS_8_V2_UPDATED_ONCE_READBACK`、重启审计 `count=1 weights=[4,10,10]`、`SIGNED_APPVIEW_CROSS_upgrade-revoke_RESTART_NO_REPLAY_OK` |
| `offline`（交叉离线） | `com.example.pawkosplitrustoffline`；APK SHA-256 `6985429817709784993f9992a2b0b589bfd490b3a45be268eda83dd2428220f7`，27,566,685 字节；权限仅包名、空 grants | 该轮独立离线签名器临时证书 `not_before=1798570100`（18:48:20Z），`not_after=1798656560`（2026-12-30T18:49:20Z）；记录时 `host_unix=1798570195`（18:49:55Z） | 退出 0；`pid=23151`；滑块 [6,10,10]→[4,10,10]→[3,10,10]、改名/待处理/领取/激活各 1、三次重开 no_replay、`N08_WINDOW_CACHED_RENAME_QUEUE_RESUME_ONCE_OK` |
| `equal`（原模型候选） | 未安装；`com.example.pawkosplitrustequal` | 原轮 build1 1798517981–1798521641（2026-12-29T04:19:41Z–05:20:41Z），build2 1798518005–1798521665（04:20:05Z–05:21:05Z）；本次 `host_unix=1798570267`（18:51:07Z） | **拒绝**：`prepare_equal.py` 先由官方 CLI 验签 build1（`valid: com.example.n07.healthy 1 …`），随后因证书过期抛出 `ValueError: synthetic certificate interval invalid or expired, fresh round required`，退出 1；未安装 APK，远程临时目录与主机临时目录已清理，未改时钟，未复用旧根 |
| `equal-fresh`（独立新签名轮） | `com.example.pawkosplitrustequalfresh`；APK SHA-256 `b92542ade546c154a07d681bd1a90c45ef4b895801a73d0afb72ff4bc356fc52`，27,574,877 字节；权限仅包名、空 grants | 固定源码 `6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9` / `f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5`，能力 `03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc`；新根 `80f0919718d7826cfe69c7682a321e2ec41b61141b0469fe339d16660fce7ee1`，包1 `0b5c1128128235f7256bd476e65c34743a37fdace7c2154bb053a8f0f2e1950e`，包2 `60efb80c8d1460bde8c39793900ba38d8529183e4f87fbeb416cbfc4260a8c22`；证书 `not_before=1798570406`（18:53:26Z），`not_after=1798656866`（2026-12-30T18:54:26Z）；记录时 `host_unix=1798570496`（18:54:56Z） | 退出 0；`pid=25963`；`N08_SLIDER [6,10,10]`→[4,10,10]→[3,10,10]、`N08_MODEL_ONE_SWIPE_CALLBACKS 3`、`SYNTHETIC_UPDATE_READBACK count=1/2/3 weights=[4,4,4]/[5,5,5]/[6,6,6]`、`N08_EQUAL_MODEL_ORIGINAL_SIGNED_TOTAL_30000_REOPEN_OK`（底层 `offline.rs` 历史文案；当前脚本另打印 `FRESH_SIGNED_EQUAL_ROUND_OK`，本轮运行记录早于该附加标记） |

说明：

- `equal` 原轮被拒绝是预期且必要的结果；`equal-fresh` 是另开的独立签名轮，`androidTest/nsh-rust-appview/prepare_equal_fresh.py` 只复用固定公开源码与能力字节，`equal_fresh_signer.rs` 经 `nsh-package` 在进程内生成临时根/密钥和新的 24 小时证书，不使用原 `e747…` 根或旧包，不改系统/主机时钟；`prepare_equal_fresh.py` 与原 `prepare_equal.py` 均校验固定来源摘要；旧 `/private/tmp/pawko-nsh-v08-exchange.2P0kbKov` 目录在清理前已不存在，build1 的同一字节现取保留的 `/tmp/pawko-android-split-handoff-e5a64a/verified-1.js`（SHA-256 仍为 `6e3143…`），build2 仍取保留的 `task-4fa6a…/observed/success/generated-bundle.js`（`f09fdc…`）。新轮 root/package 摘要与旧轮全部不同，故不能回填或混算为原轮通过；`N08_EQUAL_MODEL_ORIGINAL_SIGNED…` 是 `offline.rs` 历史文案，当前脚本在 equal-fresh 结束时另打印 `FRESH_SIGNED_EQUAL_ROUND_OK`（本轮运行记录早于该附加标记）。
- 名称 `cross` 在脚本里对应 Cargo feature；本轮执行的是 `NSH_CROSS_TEST=offline` 交叉离线模式以及 U 的 `upgrade` / `upgrade-revoke` 两种独立流程，不把重复的 upgrade 计作额外模式。
- 签名 AppView 真机路径只安装固定测试包、无 `-r/-R`，安装前再次查询包冲突；每次 UI dump 前核对锁屏与前台，日志只按测试 PID 过滤；结束后卸载并确认包消失、`/data/local/tmp` 无残留。

## 收紧后复跑、失败样本与设备离线（2026-12-29/30 UTC）

- `c0d41d3` 真机通过后继续收紧了入口：`window.py` 拒绝混入其他包的 UI 树并在每次 `am start` 前检查锁屏；`nsh-p08-window.sh` 与 `nsh-android-signed-appview-test.sh` 清理时验证卸载、包查询和临时目录回收；签名入口拒绝真机 `NSH_CROSS_TEST=off`，安装前严格解析两包证书并同时核对主机与手机当前时间（过期或解析失败退出，不再忽略错误），启动/重开前检查锁屏，`equal-fresh` 结束时另打印 `FRESH_SIGNED_EQUAL_ROUND_OK`；`blockers` 调旧签名脚本前清除 `PAWKO_REAL_DEVICE` 与 `NSH_CROSS_TEST`。
- 收紧后真机复跑：`window`（19:26 UTC 起，APK SHA-256 `5260ff3ddcd942ad280c1a0dabcd8692e7310981c1386ce1af41cf3dfa764e43`，uid 10371，三场景）与 `window-refusal`（19:30 UTC 起，APK SHA-256 `2b2bb1d6d92dafa999d8cd62e2c142cd8678e6f133e51c69695a60d596140c41`，uid 10372–10376，五场景）退出 0。`window-pair` 复跑（19:37 UTC 起，首场景 `window-reject` 通过，第二场景 `handoff`）在 Mac 实窗 0.5 秒自动批准与无线 ADB 守卫/点击延迟的竞争中失败：`RuntimeError: unexpected child exit=2, stdout=0, stderr=50`（`mac("switch-agent")` 返回 2），没有降低断言或补点；该时序失败保留，先前 `c0d41d3` 轮 `window-pair` 已通过（APK `4c60e9…`）。失败后本地清理 trap 已执行；主机无残留临时目录或 Mac 进程，随后设备从 `adb devices`/`adb mdns services` 消失（重启 ADB server、`adb reconnect offline` 均未恢复），最终检查 2026-12-30T02:28Z 设备仍不在线，无法再核验设备侧包状态。因此收紧后的 `window-interrupt` 与签名 AppView 真机复跑未能执行；它们仍以 `c0d41d3` 真机轮为功能证据，并如实记录此缺口。
- 离线检查：严格证书预检逻辑在 01:19 UTC 对 U 两包判为有效（`host_unix=phone_unix=1798593545`），对旧 Equal 两包判为过期并拒绝；`prepare_equal.py` 用保留的 `e5a64a/verified-1.js` 重跑，仍在官方 CLI 验签 build1 后以 `ValueError: synthetic certificate interval invalid or expired, fresh round required` 退出 1；`prepare_equal_fresh.py` 在临时目录成功准备固定源码/能力/签名器后删除。`sh -n`、Python `compile()`、`git diff --check` 通过。U 证书于 2026-12-30T02:31:25Z 到期；最后检查（02:28Z）时临近到期但设备仍离线，未再执行 U 真机轮（先前 upgrade/upgrade-revoke 于 18:44/18:47 UTC 有效期内通过）。Equal 新轮证书至 2026-12-30T18:54:26Z。
- 磁盘清理（按协调要求）：删除工作区 `build` 下 46 个可重建历史构建/目标目录（`nsh-model-d4c.*`、`nsh-offline-0dc.*`、`nsh-headless-android.hNf9t8/target`、`cross-*-target`、`mac-coop-target`、`mac-cross-target`、`nshsignedservice*`、`personal-dispatch-600*`、`reconnect-1a0a152-snapshot`、`native-album-*`、`native-services-*`、`native-v09-*`、`controlled-0dc-*`、`nshservice-target`），build 约 86 GiB → 14 GiB（约释放 72 GiB）；删除 `/private/tmp/pawko-reconnect-task.GjXQ4T3Y`、`/private/tmp/pawko-chat-task.erohJdCx`、`/private/tmp/pawko-cross-*`、`/private/tmp/pawko-target-review.*`（约 3.9 GiB）。保留 `build/nsh-mac-source`、`build/nsh-official`、`build/pawko-native-929-cargo`、`build/mac-cross-cargo`、`build/nsh-avd`、近期小型目录、固定输入 `/private/tmp/pawko-android-split-handoff-e5a64a`、`/private/tmp/pawko-task-4fa6a0097dd9`、`/private/tmp/pawko-nsh-v08-100` 及已提交证据；删除前确认无活动构建进程使用这些目标。`/private/tmp/pawko-nsh-v08-exchange.2P0kbKov` 在清理前已不存在（未由本轮清理命令删除），故固定 build1 源改用保留的同摘要 `e5a64a/verified-1.js`。数据卷可用空间由 37 GiB 在清理后立即检查为 165 GiB，随后因系统其他活动最终约为 143 GiB（按删除清单实测本轮释放约 76 GiB）。`build/nsh-headless-android.hNf9t8/target` 删除后，后续签名 AppView 复测需从离线缓存重建该 target。

## window-pair 顺序复核（Mac 隔离，未接手机）

原真机证据仍见上节与 trace 7.3。按失败点回溯，父进程正在处理 READY 回调。它先读 Mac 状态，再经前台、锁屏检查和手机点击，读取私有切换请求，最后执行 switch-agent。原窗口从 READY 起独立计时 0.5 秒。回调阻塞期间父进程看不到已经排队的 PRESS。历史记录缺少按键和写入时间，无法仅凭退出码确定该次实际先后。

以下各例使用独立安装号、实窗与同一固定 Rust 核心的手机进程。原窗口按 `87ee612` 的构建脚本构建，Review 输入为 `714a4bd9e57e4b04b04688c695ac4966a1697771:3fba9cedc88210b3edfee7dd78ffeb5ef9329c46`。仅 window-pair 在校验固定输入后应用 [同步测试补丁](../androidTest/p08/Review.gated.patch)，生成 Swift blob `bdfff20c10f58cba1488ee5d4d1c3b10cf1d90dc`。两者共用构建脚本 blob `bac41b9b6ab7cd8d219189f37addadd74a700e60`、相册 `fbd0e943defa216902f3ce5cce528ebc4b3806b8` 和 Mac 宿主/UI `9d3d1fc3ea11a8f179df3e1828b4b545610c351d`。测试控制器通过私有 stdin 写一个 0x01 字节，既有 14 秒窗口期限内，只有切换请求通过、旧凭据失效、版本 4、检查点 3、授权范围一致且导出为零后才触发原按钮。Rust 仍按原票据重新校验。

| 构建 | 顺序及结果 |
|---|---|
| 原窗，复现失败 | READY → 自动批准写 1 次 → 送达切换请求，退出 2、stdout 0、stderr 50，导出仍为 1。此时批准时凭据有效。 |
| 原窗，切换先完成 | READY → 切换 → 旧按钮被拒，零导出。新票批准丢回执后仅一份。 |
| 原窗，中断 | READY 后杀测试窗口，两次仅查 unknown，零导出。原票再开批准一次，模拟丢回执。 |
| 同步测试窗 | 预送信号、无信号超时均为零导出。切换后释放旧按钮被拒，仍为零。新票批准丢回执后仅一份。 |

两个版本分别验证查看后关闭、拒绝后再批准，均为零导出。[隔离用例](../androidTest/p08/pair_host.py) 中三条丢回执路径各回读两次，封面为第二张，摘要与预览一致，文件 inode、修改时间及内容相同，手机进程验收回执。切换先完成时旧票失效，批准已完成时后来的切换被拒，符合核心的顺序检查。同步接口只控制测试点击时机。执行时 ADB 列表为空，隔离包状态、真机窗口及签名五轮仍待核验。原窗与同步窗各自只覆盖上表所列进程顺序，Android UI、无线 ADB 和手机重启未参与。

在原离线缓存及 Rust 环境下于仓库根执行，两个输出目录须为本轮私有临时目录。

```sh
set -eu
export CARGO_HOME="$PWD/build/pawko-native-929-cargo"
export RUSTC="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin/rustc"
out=$(mktemp -d "$PWD/build/p08-host.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
mkdir -m 700 "$out/original" "$out/gated"
core=fbd0e943defa216902f3ce5cce528ebc4b3806b8
sh tools/nsh-p08-review-build.sh "$out/original" "$core"
sh tools/nsh-p08-review-build.sh "$out/gated" "$core" window-pair
python3 -B androidTest/p08/pair_host.py "$out/original/mac-window/PawkoReview.app" "$out/gated/mac-window/PawkoReview.app"
```

## 未验与边界

- 收紧后的最终代码未在真机完整复跑：`window-pair` 复跑遇到 Mac 0.5 秒自动批准与无线 ADB 延迟的时序失败，`window-interrupt` 及签名 AppView 在设备离线后未能复跑；`c0d41d3` 真机轮已通过，但不等同于最终收紧后所有路径的复测。真机 **未复跑** 原有 AVD 专属入口（`tools/nsh-native-p08-dual.sh` 及其 AVD 检查），也未在真机执行 `NSH_CROSS_TEST=off` 的 `deny`/`revoke`/`badpixel`/`focus`、`NSH_BUILD=2` 独立离线观察等未列出的常规模块；这些保持原 AVD 入口和历史结论，不记作真机。新增的 `window-interrupt` 只在本轮真机执行，未在 AVD 重跑。
- **未验证**：真实系统权限授予/撤销、真实目录授权、麦克风/扬声器/录屏/合成播报听感、锁屏凭证解锁、真机重启/物理掉电/文件系统损坏、应用网络栈断网或外网、云/模型现场生成与人工转译、真人确认、正式 `local.pawko.travel` 启动、正式跨端配对与双真机、长期资源与低内存压力、系统防回滚、旧 Android 版本。
- `window-interrupt` 的 Mac 侧中断是本轮窗口子进程收到 SIGKILL，Android 侧中断是强制停止并重开测试包；`restart`/`interrupt` 是固定夹具注入的丢应答/进程退出；`link-drop` 是无线 ADB 传输重连。它们均不是物理掉电或应用网络断网；真实断网和物理掉电仍未验证。
- 真机为低内存（本轮约 222 MB 空闲）且无线 ADB 在屏幕熄灭时会掉线；测试期间只发 `KEYCODE_WAKEUP` 保持连接，未改系统设置、权限或正式应用数据。`local.pawko.travel` 的 APK 摘要、版本、安装时间和权限在最后可访问设备时（2026-12-29 18:56Z）保持与只读基线一致；随后设备离线，无法再次核对。

## 独立核验与修正记录

接手旧会话提交 `2f2e7e0` 后及本轮新增核对：

- 旧轮已修正 `blockers` 覆盖临时目录、只读模式唤醒/重连、全局 `adb reconnect` 守卫、包查询失败/已有包/锁屏/前台检查、`link_drop.py` 轮询、文档摘要和 trace 脱敏；相关记录保留于 [真机逐项记录](ANDROID_REAL_DEVICE.trace.txt) 前段。
- 本轮新增真机白名单在四份脚本/驱动中一致（固定前缀、精确序列号或 mDNS 后缀、机型/API/ABI/ROM/非 QEMU），原 AVD 检查逐字保留在 `else` 分支；未授权序列号、模拟器序列号与错误 `PAWKO_REAL_DEVICE` 均在实际设备操作前退出 1。
- 本轮 `window`、`window-refusal`、`window-pair`、`window-interrupt` 四模式均在真机安装/运行/卸载，APK 权限声明 0、`run-as` uid 10xxx、锁屏/前台守卫与实际 bounds 核对通过；`window-interrupt` 验证了 Mac 实窗被杀、Android 重开仅查、原票重开写一次和验证一致。
- 本轮签名 AppView 五轮（offline、equal 拒绝、equal-fresh 新轮、upgrade、upgrade-revoke）均记录证书区间、主机时间、APK 摘要、安装与结果；旧 `equal` 明确拒绝且未安装，`equal-fresh` 独立新根/新包/新证书通过；最终 `audit` 与直接只读检查确认 test packages=none、`/data/local/tmp/pawko-*`=none、`local.pawko.travel` APK SHA-256 仍为 `40b737b9a06cf279428ebdf948448ab917406d74c9922c0f2bb3c7f4a699f2b4`、`pid=none`、权限未变。

## 复测前提

1. 无线 ADB 设备在线（脚本只接受任务序列号 `adb-a8012cb-mG27u7` 或其记录过的 mDNS 传输序列号；`audit`/`blockers` 不做唤醒或重连）。真机需屏幕点亮且未显示安全锁屏（`dumpsys window policy` 的 `showing=false` 且 `screenState=SCREEN_STATE_ON`）；脚本在安装/启动/读 UI 前检查，否则退出 70。
2. 本工作区离线缓存与固定输入就绪（见上表）；`build/nsh-mac-source` 与 `build/nsh-official` 为固定提交/摘要；使用 U 材料前确认当前 UTC 在 `2026-12-30T02:31:25Z` 前（过期会由脚本拒绝/需另开签名轮）；旧 Equal 包已过期，只有 `signed-appview-equal` 用于记录拒绝，`signed-appview-equal-fresh` 为新开独立轮。
3. P08 窗口需可调试 `com.example.pawkop08window` 未安装、Mac `PawkoReview.app` 由 `tools/nsh-p08-review-build.sh` 固定构建；真机使用 1080×2400 实际 bounds。`window-refusal`/`window-pair`/`window-interrupt` 的 Review 窗口仅由本轮临时目录创建，Mac 端无其他任务窗口。
4. `signed-appview-*` 模式需 `/tmp/pawko-android-split-handoff-e5a64a`、固定 `/tmp` Equal 来源/能力字节及离线 cargo 缓存；`equal-fresh` 不读取旧根/旧包，只读固定公开源码；所有模式安装前再次查冲突，结束时只卸载自己安装的固定测试包并回收本轮临时目录。
5. 不操作 `local.pawko.travel`、原播报实例、端口 42616；不修改系统权限、网络设置、时钟或锁屏设置；无 Java 工具链约束仅保留官方 NSH Android 打包/D8/密钥/签名例外。任何测试包、设备私有目录或主机临时目录残留都应先清理再复测。
