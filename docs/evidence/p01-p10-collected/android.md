# Android 分支 v0.9 验收证据采集（只读）

采集对象：`/Users/gouzi/orca/workspaces/pawko/pawko-android-nsh-v08`（分支 `gouzil/pawko-android-nsh-v08`），全部证据取自该树 `HEAD` 的提交内容（`git -C … show HEAD:<path>` / `ls-tree` / `log`），未运行构建或测试，未修改该树。采集期间该工作区有其他写入者在并行改动：开始时见 `M android/nsh-bridge/Cargo.toml`、`M android/nsh-bridge/src/lib.rs`、未跟踪 `androidTest/jnicallback/`、`tools/__pycache__/`；收尾时又见 `M androidTest/p06/session.rs`、`M androidTest/p06/voice.rs`、`M androidTest/p06/window.py` 及未跟踪 `docs/ANDROID_P06_RESTART.md`、`tools/nsh-portable-jni-callback-test.sh`（均不在 `HEAD`）。本文件不采用任何未提交/未跟踪内容，仅记录采集时 `HEAD`（`da68ae5`）的提交内容。

## 1. 分支、HEAD、共享核、环境与真实性

| 项 | 记录 |
|---|---|
| 分支 | `gouzil/pawko-android-nsh-v08` |
| HEAD | `da68ae539814f567a111d9a394194847cbecdc4a`（short `da68ae5`），2026-12-30T21:34:07+08:00，subject：`Verify Android P06 voice handoff through launcher shortcuts after closing the NSH activity` |
| 索引基线 | `docs/ANDROID_INDEX.md` 标基线 `59894b7`；各轮另固定自己的 Android/共享提交，索引明确“没有把多轮通过拼成某一版产品整体验收” |
| 判定口径 | `docs/ANDROID_INDEX.md`：平台为模拟器，配对、授权、身份、音频事件与数据均用实验夹具；真实手机单列 `docs/ANDROID_REAL_DEVICE.md`；“正式包、受保护身份和真实录放尚无证据” |
| 版本 | 旧总表 `docs/ANDROID_NSH_V08_ACCEPTANCE.md` 为 Android NSH v0.8 隔离探针；2026-12-29/30 增补 P01–P10 与 N01–N08 的 v0.9 分项轮。无整版 v0.9 通过结论 |

### 1.1 共享核 / 共用层 / 外部固定提交（文档点名）

| 提交 | 性质/内容 | 引用文档（相对该分支） |
|---|---|---|
| `37cb29043547e58d6a69a1ab0d856b499cf16908`（含 `1ed4dcb` 策略原文） | 早期共享输入：`shared/album`、`shared/album-ui` | `docs/ANDROID_NSH_V08_ACCEPTANCE.md` |
| `c41c279e70feec3f16222474fd75d0516c43be10` | 隔离 Android 宿主增量（core、shared/album、相册页） | `docs/ANDROID_NSH_V08_ACCEPTANCE.md` |
| `cebf314a29a046bc3defa9d77bed46cb78db90ba`（含 `71bfd0b`） | 一次性另存接口、只读共享输入 | `docs/ANDROID_NSH_V08_ACCEPTANCE.md`、`docs/ANDROID_MAC_CROSS_REPLAY.md` |
| `356559679f5ccc4bcad9f7fc8606b98854ce5449` | 离线草稿与 `resume`（Python/SQLite，Android 未接入） | `docs/ANDROID_NSH_V08_ACCEPTANCE.md` |
| `82c71507b829c9f6c930b4868e336f9ac48cc33f`、`fb44f497e5a13c0626d8c83c43efd4c7d91b8556` | 共用 Engine/相册 Rust；任务页与 Rust `intent.rs` | `docs/ANDROID_V09_TASK_EXPORTER_EVIDENCE.md` |
| `ef2b42a4f4fecb4daded63b4cf3ea54eedb59344` | P08 独立进程原生 debug 示例两端固定输入 | `docs/ANDROID_P08_DUAL.md`、`docs/ANDROID_P08_MAC_VERIFY.md` |
| `9eab52116dbfd06c82de24f635a3223249259128` | P08 本地控制三项 Rust 测试 | `docs/ANDROID_P08_CONTROL.md` |
| `fbd0e943defa216902f3ce5cce528ebc4b3806b8` | P08 实窗/拒绝/配对与 P03/P04 实窗、Redmi 多轮共用 `shared/album` | `docs/ANDROID_INDEX.md`、`docs/ANDROID_P034_HANDOFF.md`、`docs/ANDROID_P034_WINDOW.md`、`docs/ANDROID_P08_WINDOW.md`、`docs/ANDROID_P08_PAIRED.md`、`docs/ANDROID_P08_REFUSAL.md`、`docs/ANDROID_REAL_DEVICE.md` |
| `4c6034be26e9a8b1bc9b9a70796ba482b18888db`（含 `3ec6d69`） | 两次切换丢应答/落盘丢应答固定版 | `docs/ANDROID_P034_RESTART.md`、`docs/ANDROID_P034_INTERRUPT.md`、`docs/ANDROID_REAL_DEVICE.md` |
| `a6c9470afeb55ac5b2cec57d056426798151fc2f`（含 `97cfe2a`） | 半交接/交接中断实验宿主修复，含 `docs/evidence/p034-interrupt` | `docs/ANDROID_P034_INTERRUPT.md`、`docs/ANDROID_REAL_DEVICE.md` |
| `0c7b0d20adb8de9f4fe03eda51c9b8a5eb102e5a`（含 `837c1dc`） | P03/P04 写后丢回执、Agent/调度接手固定版 | `docs/ANDROID_P034_WRITER.md`、`docs/ANDROID_INDEX.md` |
| `fef753bf31a8c7f1991a2ff43215d4f4de7d36e2` | P08 拒绝回执与范围确认固定版 | `docs/ANDROID_P08_DECISIONS.md`、`docs/ANDROID_P08_ROUTE.md`、`docs/ANDROID_P08_SCOPE.md` |
| `34b46f63441823e82b70566f5fb4018c965b3af1` | P06 `interaction::Interaction` 与 `voice_service::VoiceRuntime` 所在 `shared/album` | `docs/ANDROID_P06_VOICE.md` |
| `6c9e73ce710decaf9355f5781c3033a01e7c0af2` | `pawko_personal_trust` 测试库；N08 离线页固定 Rust | `docs/ANDROID_INDEX.trace.txt`、`docs/ANDROID_N08_OFFLINE.md`、`docs/ANDROID_REAL_DEVICE.md` |
| `2cc404c27de77d43d5e37f5f142570b38fe910d0` | 签名个人应用更新/策略/信任版本栅栏与证书时效 | `docs/ANDROID_SIGNED_APPVIEW_E5A64A.md`、`docs/ANDROID_APPVIEW_HEALTH_E5A64A.md`、`docs/ANDROID_SIGNED_INFLIGHT.md`、`docs/ANDROID_CERTIFICATE_2CC.md` |
| `04271ff010a941997fdb4369385ac059a7ee128f` | 原生 P03/P04 定向测试固定提交 | `docs/ANDROID_NATIVE_P03_P04_042.md` |
| `253ccdcd11bc0e407fcbd7a71207ada078ff91c2` | 原生进程相册核对固定提交 | `docs/ANDROID_NATIVE_253_RECONCILE.md` |
| `8d04adcc63b115e1c328f0b5f63886bf3e734c09` | 相册 C ABI 固定提交 | `docs/ANDROID_NATIVE_8D04_EVIDENCE.md` |
| `600effcfd41ecc181ccfc694a28f25e41741cad0` | 原生分账 `dispatch_json` 固定提交 | `docs/ANDROID_NATIVE_600_DISPATCH.md` |
| `6f2afd2ada482c87462a531c29c3415c37826852` | `personal/shared`、`personal/trust` ExclusiveHost JNI 固定提交 | `docs/ANDROID_PERSONAL_EXCLUSIVE_JNI.md` |
| `6d8991e6627706b19ecbe181d4f4f166d59130f0` | P01 服务清单 Android/Mac 双方固定输入 | `docs/ANDROID_P01_CATALOG.md` |
| Mac/其他只读固定输入 | `714a4bd9e57e4b04b04688c695ac4966a1697771`（Mac 窗口源）、`9d3d1fc3ea11a8f179df3e1828b4b545610c351d`（Mac 宿主/UI）、`54446f4d7a37e1c2ab8a7a6809112167c8b8c992`（Mac 双窗/拒绝）、`38ecf564506fef3252a210578f4d6452f351df2e`（Mac 独立核对助手）、`d8de824c42f33e27028cfdc7d1054864ab70733f` 与 `42d116815c41aac865333289d6bf1f4933820013`（P01 Mac 参照）、`151742b60799252723b3c91087bdc8c32875bb0a` 与 `64da0401a72254a4b36607656fbe602090df12f6`（P06 Mac 参照）、`43ac023`（证据 README）、`f8febf79a44d3cc5477d777831296f786adbe1df`（早期 Mac 原生测试快照）、`6cee720e76a11b408ec0b855a3cc8a6bf795063e`（Mac 窗口就绪检查） | `docs/ANDROID_P01_CATALOG.md`、`docs/ANDROID_P034_WRITER.md`、`docs/ANDROID_P06_VOICE.md`、`docs/ANDROID_P08_PAIRED.md`、`docs/ANDROID_P08_DECISIONS.md`、`docs/ANDROID_P08_MAC_VERIFY.md`、`docs/ANDROID_NSH_V08_ACCEPTANCE.md` |
| 早期/历史固定输入 | `40bdac9`、`47844b3`、`1a0a152`、`cebf314`、`2ce22d9`、`975b2c9`、`c5449d5`、`56c030f`、`1190124`、`bb051b3`、`81260eb`、`b747540`、`c38b0a8`、`f2d4396`、`5dfe8ed`、`1f9d745`、`c0d0609`、`2060c2d`、`2469a36`、`4e42447` | 见 `docs/ANDROID_RECONNECT_1A0A152.md`、`docs/ANDROID_CROSS_CONTROL_TEST.md`、`docs/ANDROID_NSH_PLAN_56C030F.md`、`docs/ANDROID_NSH_SIGNED_SPLIT_20261228.md`、`docs/ANDROID_OFFLINE_ENGINE_0DC.md`、`docs/ANDROID_CERTIFICATE_2CC.md`、`docs/ANDROID_MODEL_D4C_STARTUP.md`、`docs/MACOS_V07_ACCEPTANCE.md`、`docs/ACCEPTANCE.md` |

### 1.2 工具链、构建与依赖检查（按文档汇总）

- **模拟器**：专属只读 Android 15 / API 35 arm64 AVD `pawko_nsh_test`，`emulator-5598`，AVD 1080×1920；`-read-only -no-snapshot -no-snapshot-save`，P01/P06/P034/P08/P03 轮用 `-no-window -no-audio -no-boot-anim -no-metrics`；仅本轮 AVD 归属/路径/ABI/API/锁屏/包缺席前置核验。
- **构建链**：Rust 1.99.1（早期探针）/stable-aarch64-apple-darwin、NDK 27.1.12297006、Android SDK platform 35、build-tools 35.0.0、JDK 17.0.5、Cargo 离线锁定；独立 `git archive` 快照、独立 target、禁止 wrapper 与增量、`sandbox-exec` 禁网并禁止常见 Java 工具；官方 NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`、`nsh.aar` SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`、发行 zip `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`、`classes.jar` `062a8f5f3a62d3e92074879a1c5a4ff888379e2786a9ba71d1ee61e87b80b1bf`。
- **原生离线（R 组）**：`pawko_album` 13 项 + `pawko_personal_trust` 2 项 + `pawko_personal_shared` 1 项 = 16 项通过（模拟器 shell 与 Redmi 真机 shell 均 16/16）；Cargo 树无 `jni/jni-sys/jvm-sys`；`libphone.so` 仅依赖 `libc/libdl`；不生成 APK。完整 NSH 测试驱动经 TLS 验证器引入 JNI（`nsh-testing → nsh-core/websocket → rustls-platform-verifier 0.7.1 → jni 0.22.4`），因禁 JNI 未编译该消费方。
- **官方 NSH 宿主/测试 APK**：官方 NSH 0.11.1 Android 后端 `nsh-platform-android`、Rust 宿主/phone 原生库、官方 `AppActivity`/`NshView`/`NativeActivity`；官方 AAR `classes.jar` 经 D8 生成唯一 DEX，NDK `llvm-strip` 产物与包内库逐字节核对；每轮临时测试证书，`apksigner` v2/v3 验证，APK 声明权限 0（仅包名），可调试/禁备份/测试签名，非正式发布包；无自写 Java，业务决策在 Rust，页面由 NSH 构建。
- **已知构建告警**：多轮宿主构建时 `rust-objcopy` 去调试信息缺 `libLLVM.dylib`（SIGABRT/警告），涉及 `nsh-platform-android` 构建脚本与 `nsh-macros`；NDK 的 `llvm-strip` 处理目标库后，APK 验签、安装、实窗运行仍通过；`ANDROID_SIGNED_AVD_FIVE.md` 的四次成功构建未再出现该告警。
- **真机**：Redmi K30 5G（`picasso`，Android 15/API 35，arm64-v8a，ProjectPixelage v2.6，1080×2400，内存 5482 MB 中约 222 MB 空闲，无线 ADB 易掉线），任务序列号 `adb-a8012cb-mG27u7`；`local.pawko.travel` 0.3.0(3) 已装但全程未启动/修改，`RECORD_AUDIO` 未授予，APK SHA-256 `40b737b9a06cf279428ebdf948448ab917406d74c9922c0f2bb3c7f4a699f2b4`。设备最后在线约 2026-12-29 18:56Z / 2026-12-30T02:28Z 仍离线。
- **真实模型/录放/设备使用**：P01–P10 的 Android v0.9 轮**未使用真实模型、真实麦克风/扬声器录放或正式双端应用**；音频为纯文本合成标记，授权/配对/身份/回执丢失为夹具模拟。真实设备用于 Redmi 单列轮（shell 原生 ELF、Redmi 实窗 P08 双窗口 UI、签名 AppView，文件见下）。`docs/ACCEPTANCE.md` 的 v0.3（2026-12-27/28）历史记录用过本机 OpenBMB MiniCPM-o 4.5 GGUF（`47eeee5`，Q4_0，llama.cpp-omni `a64932e`）、系统 Tingting 合成音频、Redmi 实机 0.3.0 与 Mac 实机，但那不是本分支 v0.9 P/N 轮，不能外推。N01/N02/N08 的模型页来自外部模型轮结构转译后外部制包/签名，Android 端未现场调用模型。

## 2. P01–P10 逐项证据与缺口

### P01 内置/停用/不兼容/仅 Mac 实现清单（状态：部分）
- **证据**：`docs/ANDROID_P01_CATALOG.md` + `docs/ANDROID_P01_CATALOG.trace.txt`；索引行 `P01 部分`。固定提交：Android 轮基线 `909996069326d2315742905474549d490c71b869`（另见 `docs/ANDROID_INDEX.md` 原生契约 `c38b0a8 → fbd0e94` R/W），平台实现提交 `68017029753fee742c505245b8d1ec3bccfd0015`（HEAD~1，subject：`Verify P01 catalog selection and observed state in an isolated Android NSH window`），共享双方固定 `6d8991e6627706b19ecbe181d4f4f166d59130f0`；Mac 参照 `d8de824…`、`42d1168…`、`docs/MACOS_V09_SERVICES_CATALOG.md`。
- **实窗**：专属只读 AVD（1080×1920）上 `window-catalog`（`NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-dual.sh window-catalog`）；NSH 页 `androidTest/p01/App.tsx`、Rust 宿主 `androidTest/p01/catalog.rs`、驱动 `androidTest/p01/window.py`、计数探针 `androidTest/p01/instrument.py`。共 24 次系统点击（重开前 22、重开后 2）。首读四项：本机画册启用（1.0.0，`album.export@1`）、本机紧凑未启用、Mac 画册仅远端、Alt 紧凑平台不兼容；画册必需 `album.auth@1`、可选 `album.notes@1`，紧凑无依赖。选择本机→已选但未生效/None→显式观测对照→本机生效；选择 Mac 显示远端报告生效且本机绑定不迁移；Mac 离线/停用/平台不兼容清空失效选择；恢复不自动选回；平台变更复核兼容性；强停后同 UID 新 PID 无旧选择。清单读取/选择/刷新/重开期间文件许可、素材读取、提交、导出计数均为 0；两次显式观测对照外无授权/绑定激活；重开私有 files 仅 profile/observation/effects。正对照用同 APK 的 Rust phone/mac 角色合成两图（138 B 素材、605 B 提交、1 次批准写、1 导出、第二张封面）。
- **构建/依赖**：官方 NSH 0.11.1、D8 处理固定 classes.jar、临时证书签名 v2/v3、Rust 经官方 NSH Android 入口；APK 权限 0、无网络/真实素材；进程映射实见 ART 与 libnsh；构建抽样见 java/keytool，未采到 javac/Gradle/Kotlin，无自写 Java。旧契约 `c38b0a8 → fbd0e94` R/W：同表列内置/停用/不兼容/仅 Mac，选中缺观测为 None、已观测无提供方 false、匹配 true，旧 bool 混淆未知与停用；旧轮为合成只读清单。
- **失败记录**：初调驱动未就绪；修正 NSH `Each` 列表绑定后通过；正对照 Android env 启动失败（127），改为 `run-as` 内导出 `TMPDIR` 执行包内二进制；`rust-objcopy` 缺 libLLVM 告警。
- **未验/缺口（未记录）**：真机、正式包、真实相册、系统可信探测与真实服务生命周期、远端身份与健康状态、外网/云端、第三方安装、实际服务进程、持久化配置迁移；依赖仅展示声明，未验 P02 组合；选择仅进程内。

### P02 依赖缺失/恢复/可选/循环（状态：本分支未记录）
- 本分支 docs 无 P02 专项文档、trace 或条目（`git grep -n P02 HEAD -- docs` 仅命中 `docs/ANDROID_P01_CATALOG.md:28`：“依赖为展示声明，未验证 P02 组合”）。
- 仅有且不能升级为 P02 证据：P01 展示了 `album.auth@1`（必需）/`album.notes@1`（可选）声明，未执行缺失、恢复、可选缺省或循环依赖组合。

### P03 相册待确认时切换 Agent + 访谈转写继续（状态：部分）
- **证据**：`docs/ANDROID_INDEX.md` 行 `P03 部分`；`docs/ANDROID_NATIVE_P03_P04_042.md`、`docs/ANDROID_P034_WINDOW.md`、`docs/ANDROID_P034_HANDOFF.md`、`docs/ANDROID_P034_RESTART.md`、`docs/ANDROID_P034_INTERRUPT.md`、`docs/ANDROID_P034_WRITER.md`、`docs/ANDROID_P08_PAIRED.md` 及对应 `.trace.txt`。相关提交：Android `1d64938`、`7da23e0`、`af6b25a`、`358630e`、`bbbdbe4`、`72c5646`、`478338a`；共享固定 `fbd0e94`、`4c6034b`、`a6c9470`、`0c7b0d2`（含 `837c1dc`）、`04271ff`。
- **原生定向（合成）**：`04271ff` 在 macOS 与 AVD 原生 shell 各 2 项通过；P03 用真实内置 `original-first`/`date-first`，同一待确认任务切 Agent 后保留第二张封面、草稿、进度 2、Review/未确认，旧令牌确认被拒、切换前后零输出，新 Agent 重新预览/确认后仅一份加密输出并回读第二张在前；三段合成访谈文本在切换前/切换后/确认后由独立线程收到确认（只证夹具线程可前进，不证真实录音/转写）。
- **AVD 实窗**：`window-handoff`（共享 `fbd0e94`，手机 NSH 实窗+Mac 独立进程）：切换 Agent 前后同一草稿、进度 2/2、第二张封面；旧批准票 `exit 2`；访谈连续性与去重由 Mac 进程核对。`window-pair`（`384`/`fbd0e94` 同步测试窗）与 `window-writer`（`0c7b0d2`）：Mac 实窗或同步测试窗批准后写一份；`docs/ANDROID_P034_WRITER.md` 记录手 Agent `original-first→date-first`，只授权接手 Agent 模拟 `export.reconcile`，拒绝读素材/再确认/写入，原操作与新操作均不能再提交；合成访谈 a1（切换前）、b1（并行线程/切换检查点）、a2（重开），最终 transcript revision 3。
- **中断/重开**：`docs/ANDROID_P034_INTERRUPT.md`（`a6c9470`+`97cfe2a`）两组半交接 `agent-rebind`、`agent-staged` 在 2→3 后任务仍标原 Agent/ready，旧批准/旧拒绝/变更重放均退出 2、无导出；主链 `agent-checkpoint` 退出 75 后修订 4 已是日期优先、3 检查点/0 导出，访谈三段保序去重保留，重开终态仍活动。Redmi 真机 shell 跑 `handoff` 43 步（14 检查点/1 导出/138 B/查询 545 B/4 迟到拒绝/封面 2）、`interrupt` 两组半交接阻断（2 检查点/0 导出）与主链（15 进程/15 检查点/1 导出/摘要匹配）。
- **缺口（未记录/未验）**：真实录音、真实并行转写与手机独立转写未验（访谈为合成文本）；Mac 侧为内置自动控件/独立测试进程，未验真人操作；未验真机双窗口下的访谈转写连续性（真机仅 shell 角色）；无真实网络/掉电/系统可信存储；拒绝旧票是预检与按键分列，非真实 OS 撤权；未完成正式 Agent 插件替换。

### P04 替换调度 + 迟到回执 + 重连、单一写入者、先核验再重发（状态：部分）
- **证据**：同上 P03 文档链 + `docs/ANDROID_P034_WRITER.md`（AVD 实窗最终轮）、`docs/ANDROID_P034_RESTART.md`（独立进程丢应答）、`docs/ANDROID_P034_INTERRUPT.md`（交接中断）、`docs/ANDROID_P034_HANDOFF.md`（离线跨进程）、`docs/ANDROID_INDEX.md` 行 `P04 部分`。提交：共享 `fbd0e94`、`4c6034b`（含 `3ec6d69`）、`a6c9470`（含 `97cfe2a`）、`0c7b0d2`（含 `837c1dc`）；平台 `32` 见上；`72c564612de5`（接线基线）、`478338a89f67`（双窗驱动/APK 对照）、Mac `714a4bd`/`9d3d1fc`。
- **AVD `window-writer`（0c7b0d2）**：同一次合成安装两张图（138 B，605 B 帧）；Mac 实窗批准写一份后 `exit 73`、stdout 空；手机依次切“日期优先”（recovery 帧，先注入已撤权/错代次均退出 2，有效授权接手后旧批准/重复换手退出 2）与“优先级调度”（旧派发 stale、旧执行 denied、新派发 blocked）；累计检查点 1→3→7→9→11，导出累计 0→0→1→1→1；四次查询（3 拒绝+1 有效）各 109 B，零额外素材/提交；恢复代次 2 后强停重开新 PID，只查原操作得 verified，核对读 1/交付读 1/写 0；第二张封面、唯一加密文件 inode/mtime/密文 SHA-256 不变；再注入两次旧执行结果（累计 4 次 stale）；第二次重开只本地核验，信箱无新帧。
- **独立进程 `restart`（4c6034b）**：重开阶段修订 2→4→7→9→10/11→14，检查点 1→3→7→9→10/11→14，导出 0→0→1→1→1；Agent 切日期优先丢 stdout、新复核写后丢回执 `exit 73`（写 1）、换优先调度丢应答、移开产出两次 unknown、放回两次 verified、重复接收/四次迟到 stale；Android 14 次独立进程、Mac 42 次；手机 7 次查询中 6 次到 Mac（每次 109 B，共 654 B）。`interrupt`：`agent-rebind` 4/11 进程 2 检查点 0 导出，`agent-staged` 4/11 进程 2 检查点 0 导出，主链 15/47 进程 15 检查点 1 导出；三次退出点 `agent-checkpoint`、`output-synced`、`scheduler-rebind` 均实进程 `exit 75`，旧执行迟到退出 2，新调度仅提交未生效控制、禁止新派发。
- **跨进程/真机**：`handoff`（fbd0e94，`p034_relay.py` blob `4409e83…`，`6ea0657` transport）：修订 2→4→7→9→10/11→13/14，检查点 1→3→7→9→10/11→13/14，导出 1；Mac 42 次、Android 14 次（真机 `restart` 56 角色进程含 42 Mac、14 真机，2 次切换应答丢弃，14 检查点/1 导出）；Redmi `interrupt` 真机侧 15 进程/15 检查点/1 导出；Redmi `link-drop` 在暂存后与写入后各一次真实 `adb reconnect`（轮询 4–8 轮，非精确掉线时长）：1 提交 138 B、1 写入、1 导出不变、2 重连、2 条 109 B 查询、封面 2、摘要匹配。
- **缺口（未记录/未验）**：回执丢失、迟到注入、文件缺失、退出点与应答丢弃均为夹具注入/`/dev/null`/进程退出模拟，非真实设备网络中断、物理掉电、真实网络丢包；未验真实设备系统可信持久化、真实系统授权、真机窗口中断（`window-interrupt` 只真机不在 AVD 重跑）；旧 `99ae531` 重连为历史回环实断（首轮摘要缺失、次轮观察到完成摘要，仍无独立执行 ACK）；`link-drop` 仅无线 ADB 传输中断，非应用网络栈断网；未验证多任务并行吞吐/排序（仅阻止待核对任务再执行）。

### P05 替换记忆插件、迁移失败恢复、删除内容不复活（状态：本分支未记录）
- 本分支 docs 无 P05、记忆插件、迁移失败或删除不复活条目（`git grep` 无 P05/“记忆”命中；`docs/ANDROID_INDEX.md` 列出的插件与跨端项仅 P01/P03/P04/P06/P08）。
- 相邻但不可计为 P05 的记录：`docs/RELEASE.md` v0.3 称首个工作区没有旧数据库和迁移脚本、升级前停稳并导出、不可用清空数据或覆盖安装掩盖迁移失败（这是 Mac/Android 旧 Java 客户端 v0.3 的发布说明，不是 Android NSH P05 执行证据）；`docs/MACOS_V07_ACCEPTANCE.md` 亦无记忆插件迁移记录。

### P06 语音中替换交互插件、关页后从系统入口停止/打断/静音（状态：部分；AVD 14/14）
- **证据**：`docs/ANDROID_P06_VOICE.md`（“专属只读 AVD 上 14/14 通过”）+ `docs/ANDROID_P06_VOICE.trace.txt`；索引行 `P06 部分`/“P06 原生合成”。平台提交 `da68ae539814f567a111d9a394194847cbecdc4a`（HEAD，subject 即 P06 关页后启动器快捷方式语音交接），基线 `68017029753fee742c505245b8d1ec3bccfd0015`；共享 `34b46f63441823e82b70566f5fb4018c965b3af1` 的 `shared/album`：`interaction::Interaction` direct/guided 与 `voice_service::VoiceRuntime` synthetic-clear/synthetic-guided；只读参照 `151742b6…`、`64da0401…`。
- **实窗与系统入口**：`window-voice`（`NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-dual.sh window-voice`）；ADB 系统返回键滑出应用列表、UIAutomator 边界长按 `Pawko06` 图标、点 Launcher 静态快捷方式 Interrupt/Mute/Emergency stop/Revoke；先核对系统任务栈无同包 Activity、前台为 Launcher；静态快捷方式分发到未导出 `android.app.NativeActivity`，读 Intent 动作后立即结束。`androidTest/p06/` 的 `App.tsx`、`entry.rs`、`voice.rs`、`session.rs`、`fixture.py`、`window.py`、`shortcuts.xml`；22 次启动器快捷方式操作（打断 3、静音 5、急停 10、撤权 4）+ 78 次 NSH 页面操作；14 例覆盖切换前/等待两端回执中/切换后；另 2 例静音后直接急停/撤权无法利用旧恢复资格；14 次终态回页尝试继续均未重开。
- **观测**：14 轮合成相册停在第 2 张封面、未确认/未写；14 份合成会话各新建；收音开始 22 次、播报开始 22 次；24 个输入片段多出的 2 个来自打断后原收音继续；旧答每轮仅标一次、合成结果两条；每案读语音日志/结果/确认/相册快照；`Interaction` 与 `VoiceRuntime` 共用同一 Rust 锁串行化模拟上报；静音恢复消费单次资格、更高代次同绑定新票、重复继续报 Stale；旧票/旧监听/旧输入/旧播报拒绝；直接/交接/继续时再次申请已占用收播资源均报忙（Busy；结算后 Stale；撤权 Denied）。
- **构建/依赖**：`docs/ANDROID_P06_VOICE.md` 构建审计：离线锁定、共同 NSH 0.11.1、SDK35/NDK27/临时测试签名、APK 一份 DEX/一份 libnsh.so，权限 0，ART+libnsh 同 PID/独立 UID，Rust 系统入口经官方后端公开 JNI 与系统 Activity Intent，页面 NSH 构建，无自写 Java；抽样进程含 cargo/rustc/clang/llvm-strip/nsh/aapt2/java/keytool/adb（约 350 ms/2 s 采样，不足以覆盖所有短命进程）；`rust-objcopy` 两次缺 libLLVM 告警但成功。
- **失败与修正（保留）**：首次只验证快捷方式列表；合成相册缺合成确认许可、旧修订校验失败、页面断言失败后锁中毒/进程退出；补许可后旧修订返回 Stale；按 Home 页面留任务栈且长按未必弹菜单，改系统返回键并确认 Activity 消失、滚动到可操作位置；固定短等待读到上一页，改有界等待与逐次断言序号；静音恢复后急停误判 Stale（实测先 Busy 后 Stale、撤权 Denied）；交接中断以 Activated 当唯一证据后改为从 CaptureStarted 绑定核对；初版 12 格通过后增加 2 例静音终止等断言。
- **缺口（未记录/未验）**：仅关页后原进程仍驻留；未验进程被系统回收后重建、锁屏、系统通知动作、媒体键、悬浮层、长期后台保活、正式包、正式通知/麦克风提示；真实声学打断、麦克风、扬声器、音焦点、回声、听感防重播均未验；未接真机、真实授权、外部/第三方交互插件、真实相册、受保护存储；范围不含并行任务持续、取消模型推理、终止全部任务、撤下通知或 N07 故障注入。历史仅合成契约（`fbd0e94` interaction 七项）；原 N07 记录只作历史对照。

### P07 测试授权服务缺失/超时/拒绝/撤销目录（状态：本分支未记录）
- 本分支 docs 无 P07 专项文档、trace 或条目；`git grep -n P07 HEAD -- docs` 仅命中 `docs/ANDROID_P08_ROUTE.md:76` 的文档摘录行号笔误（“摘录文档时按相邻行号取到 P07，匹配断言阻断，改按 P08 行名定位”），并非 P07 证据。
- 相邻但不可计为 P07：`N05`（模拟撤权/恢复授权/写前重查）、`N06`（证书过期/吊销/旧版本拒绝，Rust 库为主）、`P08`（手机发前撤权、Mac 拒绝/回执丢失为共享夹具模拟）分别记录于对应文档；均未覆盖“授权服务缺失、超时、拒绝服务或撤销目录”的独立 P07 场景。

### P08 手机呼叫仅 Mac 导出插件、断连恢复、拒传必需文件（状态：部分）
- **证据**：`docs/ANDROID_INDEX.md` 行 `P08 部分`；`docs/ANDROID_P08_CONTROL.md`、`docs/ANDROID_P08_DUAL.md`、`docs/ANDROID_P08_WINDOW.md`、`docs/ANDROID_P08_MAC_VERIFY.md`、`docs/ANDROID_P08_PAIRED.md`、`docs/ANDROID_P08_REFUSAL.md`、`docs/ANDROID_P08_DECISIONS.md`、`docs/ANDROID_P08_ROUTE.md`、`docs/ANDROID_P08_SCOPE.md`、`docs/ANDROID_REAL_DEVICE.md` 及各 `.trace.txt`/`.pair.txt`/`.role.txt`。
- **固定输入与提交**：共享 `9eab521`（本地控制，3 项 Rust 测试过：成功路径 138 B/605 B 提交、1 写后 `exit 73`、109 B 查询、979 B 密文/947 B HTML、缺产物 unknown 两次）；`ef2b42a`（独立进程 8 场景）；`fbd0e94`（单窗/双窗/拒绝/配对 AVD 与真机）；`fef753b`（拒绝回执/范围/路由）；Mac `714a4bd`/`54446f4`/`9d3d1fc`；独立核对助手 `38ecf56`（helper blob `b298c5a…`、`6ea0657` relay、`28fc820` 控制）；平台轮提交 `bbbdbe4`、`af6b25a`、`59894b7`、`df86963`、`14de154`、`5a45c4e`、`9099960`、`478338a`、`0e2b0c0`、`72c5646`、`c0d41d3` 等。
- **核心观测（模拟）**：主机/模拟器清单中画册仅 `fixture-mac`，本机无该导出器；鉴权/配对/发现/身份均合成。拒传、发前撤权（第二张）、目标改 `fixture-alt`/云端、缺文件许可以及重开后注入错轮成功回执均 0 提交、0 素材、0 查询、0 导出；`fixture-alt` 仅清单显式选择与一份提议，未进入真实 relay，备选端接收计数记未验。批准路径：手机一次提交两张合成 PNG 共 138 B（解码业务帧 605 B，红 `red.png` 在前、蓝 `blue.png` 为第 2 张封面，排除 `excluded.png`）；Mac 写前 0 导出；写一次后 `exit 73`/stdout 空；重开新 PID 仅发 109 B 原操作查询，核对读 1、交付读 1、写 0，唯一密文 979 B/HTML 947 B、inode/mtime/密文摘要不变；成功摘要 `9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20`；重复/坏/错安装回执被拒；两次核对 reconcile 1→0。
- **修订过程（按版本分列）**：① `59894b7` 拒绝基线：手机拒传为零；Mac 在线拒绝/扣留决定/直接关窗三种在手机新 PID 查询均为 unknown（7 次 Mac 查询、零新增素材/导出），旧票仍可复核区分关窗与拒绝。② `fef753b`（`df86963`/`window-receipts` + `window-receipts-pair`，`docs/ANDROID_P08_DECISIONS.md`）：7 个独立任务，明确拒绝、决定丢失、关闭、旧代次 2、新代次 4、批准丢回执分别核验；11 次原操作查询共 1199 B、2 次零素材换手请求；手机经共享 Rust accept 核验拒绝回执后才显示“已核实 Mac 拒绝导出”，重开仍可读、封口后 send 反例返回 rejected；错轮/截损/跨任务决定被拒。③ `window-scope`（`5a45c4e`，`fef753b`）：手机先独立确认 Mac 执行位置再确认文件；`decline`/`deny`/`revoked` 三组 0 提交 0 导出且重开显示停止；`direct`/`mac-withheld-v2`/`approve-loss` 138 B/605 B 提交，109/436/109 B 查询，0/0/1 导出；6 任务共 3 次提交（1815 B 含 414 B 素材）与 654 B 查询。④ `9099960` 路由离线审计（`docs/ANDROID_P08_ROUTE.md`，无 AVD）：只读观察器证识清单可选 `fixture-alt` 但实际派发恒指向 `fixture-mac`，缺许可/撤权/改目标零帧；核心仅支持单个接收端，“生产环境云端可用时是否始终拒绝”未验。⑤ `478338a`/`0e2b0c0`/`72c5646`（`docs/ANDROID_P08_PAIRED.md#avd-switch`）：AVD 同步测试窗 `window-pair` 在手机真实 UI 显示切换完成后才释放 Mac 旧控件（旧票被拒、0 导出），原窗 `window-interrupt` 补列，`window-refusal` 复核；三入口全部退出 0。
- **真机（Redmi）**：`fbd0e94` + Mac `PawkoReview.app`（`714a4bd`）：`relay` 8 场景全过；`window` 3 场景、`window-refusal` 5 场景、`window-pair` 2 场景、`window-interrupt` 全真机退出 0（`c0d41d3` 轮，APK 摘要见 `docs/ANDROID_REAL_DEVICE.md`）；真机为 1080×2400 实际 bounds、`run-as` 私有 0700 信箱、锁屏/前台守卫；`window-interrupt` 为 Mac 实窗 READY 后 SIGKILL、手机重开两次 unknown、原票重开写一次 verified、唯一导出；`link-drop` 两次真实 `adb reconnect` 后 1 提交/1 写/1 导出不变。
- **失败与缺口**：收紧后复跑 `window`、`window-refusal` 真机通过；`window-pair` 在 Mac 0.5 秒自动批准与无线 ADB 延迟竞争下失败（`RuntimeError: unexpected child exit=2, stdout=0, stderr=50`，保留失败样本，未补点；先前 `c0d41d3` 轮通过）；随后设备离线，收紧后的 `window-interrupt` 与签名 AppView 真机复跑未能执行（仍以 `c0d41d3` 轮为功能证据）；真机未跑原 AVD 专属入口及 `off`/`revoke`/`badpixel`/`focus`/`NSH_BUILD=2` 模式；未验真实系统权限/目录授权、真实断网/外网、云端自动改派、多设备同时在线、云默认、真人点击/确认、正式跨端认证、正式导出、物理掉电；手机最终显示核验状态而非导出正文。

### P09 升级新增网络权限、拒绝则保留旧版/停用、卸载重装（状态：本分支未记录）
- 本分支 docs 无 P09 专项文档、trace 或条目（`git grep` 无 P09/“网络权限”对应场景；仅有各 APK “无网络权限/权限声明零项”的构建边界描述，以及 N06/N08 的签名 AppView 升级/撤销：`offline`、`equal-fresh`、`upgrade`、`upgrade-revoke`、证书过期拒绝、保留输入/写入审计 `[1,2]`、拒绝旧入口重开等）。
- 上述 `upgrade`/`upgrade-revoke` 是同一组固定 `pawko.split.open/update` 能力下的版本切换与模拟 `draft.write` 撤销（`docs/ANDROID_SIGNED_INFLIGHT.md`、`docs/ANDROID_SIGNED_AVD_FIVE.md`），**不是**“升级后新增网络权限、用户拒绝则保留旧版/停用、卸载重装”的 P09 用例；无相应拒绝扩权/保留旧版/卸载重装记录。

### P10 初始化失败/插件崩溃/重启仍失败、无关任务继续、恢复并关闭故障项（状态：本分支未记录）
- 本分支 docs 无 P10 专项文档、trace 或条目；无插件崩溃注入、初始化失败、连续重启仍失败、无关任务继续、恢复后关闭故障项场景。
- 相邻但不可计为 P10：`N07` 索引标“未完成”，无可声称通过的 N07 复测入口，未实测 NSH 超限、关页恢复、并行清单持续、平台静音与真实录放；`docs/ANDROID_NSH_V08_ACCEPTANCE.md` 仅记录自然限额配置未验证实际触发；P06 未覆盖进程被回收后重建或故障注入。`docs/MACOS_V07_ACCEPTANCE.md` 的 M 组与 `docs/ACCEPTANCE.md` 的 A/D 组也未覆盖 P10。

## 3. 其他原有条目（D / A / V / M / N / B）

| 条目 | 本分支记录状态 | 提交/固定输入 | 环境与真实性 | 缺口/未记录 | 文档 |
|---|---|---|---|---|---|
| D01–D08 | 通过（历史 v0.3）；本分支早期探针另称 `make test` D01–D08 通过 | 首版 `2469a36`、基线 `4e42447`（v0.3）；Android 分支 `docs/ANDROID_NSH_V08_ACCEPTANCE.md` 早期探针 | JVM 临时身份与内存传输；非 Android/双端真机；v0.9 NSH 分支未重跑完整 42 项 | 不构成 v0.9 或 Android 平台验收；真机/正式包未验 | `docs/ACCEPTANCE.md`（D 表，`evidence/regression.txt`）、`docs/ANDROID_NSH_V08_ACCEPTANCE.md` |
| A01–A13 | 历史 v0.3 第 14 章逐项：A01/A02/A05/A07/A08/A13 在 JVM+AVD+双真机均通过（子检查）；A03/A04/A06/A09/A11/A12 部分；A10 双真机/公网未测 | v0.3 产品代码 `2469a36`、基线 `4e42447`、APK `40b737b9…`；Redmi 0.3.0(3) + Mac v0.3 | 含 Redmi 真机与 Mac 同网直连历史 v0.3 轮；真实本地 MiniCPM-o 4.5（`47eeee5`）+ Tingting 合成音频；非 Android NSH v0.9 轮 | A03 完整播报/插话/听感未过；A10 公网/换网未测；A12 外网/托管未测；Android NSH 分支声明原有 42 项未重跑 | `docs/ACCEPTANCE.md`、`docs/FIELD.md`、`docs/evidence/*.txt`（v0.3 历史） |
| V01–V08 | 未记录 | — | — | 本分支 docs 无 V01–V08 条目/文档（`git grep` 无命中） | — |
| M01–M06 | macOS 第 20 章独立验收（未完成）：M01–M06 均“部分/未测”，真实录放均未测 | 基线 `2060c2d`，`DesktopTrayTest`/`DesktopReviewTest`/`DesktopNativeTest` 等 | macOS 隔离 bundle、自动菜单/UI 夹具，模型禁用；非 Android 分支结果 | 首页/侧栏人工与无障碍、真实主对话拆任务/语音归属、真实录放/模型、访谈转写与地图执行器、屏幕授权/多桌面均缺 | `docs/MACOS_V07_ACCEPTANCE.md` |
| N01 | 部分 | `6cb0dae`、制包 `1f9d745`、`4b07880`、`3066c48`、`bed84ef`；共享个人 UI `6c9e73c` | AVD 实窗+外部模型结构转译/受限工具转制包、外部签名；NSH 0.11.1 `AppView` + PixelCopy 同会话健康；U/E 签名轮 | 手机主对话实际生成、同一用户两端开页、正式宿主包版本、全段时延未验；build1/2 重打测试 APK 不证正式包未变 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_MODEL_D4C_STARTUP.md`、`docs/ANDROID_SIGNED_APPVIEW_E5A64A.md`、`docs/ANDROID_APPVIEW_HEALTH_E5A64A.md`、`docs/ANDROID_N08_MODEL_EQUAL.md` |
| N02 | 部分 | `6c9e73c`、`3066c48`、`bed84ef` | Rust 30000 分 2/2/1→12000/12000/6000；签名 build2 显示 120/120/60；升级继承 39.13/130.44/130.43 后均分 100/100/100、图宽 95/319/319→245/245/245，重开不重放 | 曾误用较早 4/10/10 图宽已改；未由手机现场输入车费零/自然语言新增规则并重排布局；无真实模型 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_N08_MODEL_EQUAL.md`、`docs/ANDROID_APPVIEW_HEALTH_E5A64A.md` |
| N03 | 部分 | `dbcf09a`、`2cc404c`、`4f9e9fc`；`ANDROID_SIGNED_INFLIGHT.md` 引 `3066c48`、`2cc404c` | 同安装保留 6/10/10，升级途中旧请求拒绝，新票 4/10/10，审计代次 [1,2]，跨进程只读零重放；离线草稿/领取/激活各一次 | 首轮旧视图意外重挂后修正；仅测试身份/沙盒库；配对手机接收模块、输入另行同意、家庭列表、旧链接与缓存隔离未验；个人输入跨端关闭 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_SIGNED_INFLIGHT.md`、`docs/ANDROID_N08_OFFLINE.md` |
| N04 | 部分 | `0ba6030`、`dbcf09a`、`6c9e73c`、`c3cb8de` | 域仅 open/update，APK 无请求权限；受控页面 open 后撤 `draft.read` 返回拒绝、drafts 0 行；升级/模拟撤写权拦旧更新、新授权可更新 | 首次无界面 read 撤权不等于 write；模拟器无法建网络命名空间，seccomp 仅本进程；未证恶意原生组件读账单/网络/文件全路径拦截、错误授权整页拒载、真实系统授权 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_OFFLINE_ENGINE_0DC.md`、`docs/ANDROID_MODEL_D4C_STARTUP.md` |
| N05 | 部分 | `1d64938`、`1fa2398`、`fbd0e94`、`da68ae5` 前后 R/W/B | 模拟撤权/版本过旧时写前重查拒绝；核对中撤权无回执；新恢复授权只读旧产物；另一任务写后退出未知先查且无第二次写；实窗转移前模拟撤权无提交、Mac 拒绝后手机待核实 | 写前断言为 Rust 合成授权；转移/目录/操作核对许可独立；未验 Android 真实目录授权、旧预览实窗重复提交、重启后 OS 目录撤权 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_OFFLINE_ENGINE_0DC.md`、`docs/ANDROID_MODEL_D4C_STARTUP.md` |
| N06 | 部分 | `c3cb8de`、`6c9e73c`、`dbcf09a`、`c3cb8de`/`2cc404c`/`6c9e73c` | 短期包官方签名有效但过期后宿主拒绝；身份错、旧运行时、能力审批不符、降级、篡改、吊销、丢信任库均拒；U 跨版旧回调拒绝与新数据保留 | 历史故障是仅按签名时间判定会接受过期包；补验为 Rust 库，未逐项实窗执行损坏更新、撤销根、扩权拒批、保留原版/页面解释；未验平台防回滚；旧 Equal 两包已过期，真机原 equal 被 `prepare_equal.py` 拒绝（退出 1 未安装） | `docs/ANDROID_INDEX.md`、`docs/ANDROID_CERTIFICATE_2CC.md`、`docs/ANDROID_SIGNED_AVD_FIVE.md`、`docs/ANDROID_REAL_DEVICE.md` |
| N07 | 未完成 | 仅历史限额记录 `56c030f`、单页隔离 `0ba6030`/`docs/ANDROID_OFFLINE_ENGINE_0DC.md`；R 仅作 P06 控制对照 | 历史页设限额；无界面引擎拒绝受限宿主调用；合成语音状态机可停止 | 无可声称通过的 N07 复测入口；未实测 NSH 超限、关页恢复、并行清单持续、平台静音、真实录放 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_NSH_PLAN_56C030F.md`、`docs/ANDROID_OFFLINE_ENGINE_0DC.md` |
| N08 | 隔离场景部分通过 | `4f9e9fc`（L）、`bed84ef`（E）、`6c9e73c`；L 制包/签名来自个人轮 | L 只改宿主标题、草稿/缓存/页内标题保留，待处理 1/领取 0/激活 0→领取 1/激活 1、重复拒绝、重开不重放；E 五进程保留输入，真实均分控件一次滑动三次更新，末值 [6,6,6]，最终图宽 245/245/245 | L 为预插控件、E 为外部模型结构转译另行制包原签名页；断建靠扣留候选模拟；未测真实断网、手机独立模型生成/签名构建交付；首轮模式检查与过时图形断言失败已留存 | `docs/ANDROID_INDEX.md`、`docs/ANDROID_N08_OFFLINE.md`、`docs/ANDROID_N08_MODEL_EQUAL.md`、`docs/ANDROID_SIGNED_AVD_FIVE.md` |
| B01–B07 | 未记录 | — | — | 本分支 docs 无 B01–B07 条目/文档（`git grep` 无命中；`docs/BUILTINS.md` 仅述内置画册/紧凑插件示例，非 B 用例记录） | `docs/BUILTINS.md`（仅内置插件说明） |

补充：`docs/ANDROID_V09_TASK_EXPORTER_EVIDENCE.md` 记录任务页/导出绑定（`82c7150`、`fb44f49`，AVD 实窗+JNI，`TASK_PAGE_JNI_PASS`，两种内置画册/紧凑各写一次、切换后旧 revision 拒绝、JNI 缺失/伪造/错误版本/撤权拒绝）；其正文明确“P03 真实 Agent 替换及访谈并行、P04 调度切换与旧执行端迟到回执、P08 仅 Mac 能力选择和文件传输拒绝均待共享 Engine、持久执行权及平台接口完成，均未判通过”，且“P01、P06、N01–N08、主对话队列及真实录放和两端真机未因本次改动重验”。该文档是后续 P 轮之前的任务页/导出器静态与模拟基础，不是 P-item 通过记录。

## 4. 已检查文档清单（1 行范围）

- `docs/ANDROID_INDEX.md`：总索引，汇总 P01/P03/P04/P06/P08、N01–N08、Redmi 真机轮、构建/依赖/APK 证据与边界；明确不拼成整版验收。
- `docs/ANDROID_INDEX.trace.txt`：索引轮 16 项原生测试输出（pawko_album 13、pawko_personal_trust 2、pawko_personal_shared 1）、Cargo 依赖反查、APK/ELF 摘要与进程映射。
- `docs/ANDROID_NSH_V08_ACCEPTANCE.md`：v0.8（2026-12-28）隔离探针与未完成表，共享 `37cb290`/`c41c279`/`cebf314`/`356559`、Mac 原生双向阻塞与早期探针历史；不是产品验收通过。
- `docs/ANDROID_P01_CATALOG.md` + `.trace.txt`：P01 专属只读 AVD 实窗四类声明、选择/观测/离线/停用/重开与 24 次点击、零计数、构建摘要及未验。
- `docs/ANDROID_P034_WINDOW.md`：P03/P04 手机实窗+Mac 独立进程 `window-handoff` 计数 1→3→7→9→11、1 导出与 Mac 窗口交接边界。
- `docs/ANDROID_P034_WRITER.md` + `.trace.txt`：P03/P04 `window-writer` 写后丢回执、换 Agent/调度、只读核对、唯一导出与 127 进程独立对照（`0c7b0d2`/`5a4893c`）。
- `docs/ANDROID_P034_RESTART.md` + `.trace.txt`：P03/P04 `restart` 独立进程两次切换丢应答（`4c6034b`），14 检查点/1 导出/四次迟到 stale。
- `docs/ANDROID_P034_INTERRUPT.md` + `.trace.txt`：`interrupt` 两组半交接阻断与三次退出点主链（`a6c9470`），逐进程计数与未验边界。
- `docs/ANDROID_P034_HANDOFF.md` + `.trace.txt`：Android AVD shell+Mac 原生进程 `handoff` 43 步/8 阶段、第二张封面、访谈去重与检查点/导出计数。
- `docs/ANDROID_P06_VOICE.md` + `.trace.txt`：P06 关页后系统启动器快捷方式 14/14 矩阵、合成语音/授权、22+78 操作、构建审计与未验（无真实音频）。
- `docs/ANDROID_P08_CONTROL.md`：P08 Android shell 本地控制与管道预检（3 Rust 测过、138 B/605 B 提交、109 B 查询、979 B 密文）。
- `docs/ANDROID_P08_DUAL.md` + `.trace.txt`：P08 8 个独立合成场景，Android shell 手机角色与 Mac arm64 接收角色，拒绝/撤权/丢回执/缺失/重复注入。
- `docs/ANDROID_P08_WINDOW.md` + `.trace.txt`：P08 单手机 NSH 窗+Mac 独立进程三路径（拒传/撤权/批准丢回执），138 B/605 B/109 B 计数。
- `docs/ANDROID_P08_MAC_VERIFY.md` + `.trace.txt`：P08 独立 Mac 核对助手对 Android 恢复查询两次只读核对，核对读 1/交付读 1/写 0。
- `docs/ANDROID_P08_PAIRED.md` + `.trace.txt`、`.trace` 关联 `ANDROID_P08_AVD_SWITCH.trace.txt`：双窗口同步测试窗/原窗 AVD 复核、旧票拒绝、`window-interrupt`、`window-refusal` 与固定输入。
- `docs/ANDROID_P08_REFUSAL.md` + `.trace.txt`：旧版拒绝基线（Mac 在线拒绝/扣留/关窗在手机均 unknown，7 查询零导出）与后续拒绝回执要求。
- `docs/ANDROID_P08_DECISIONS.md` + `.pair.txt`/`.role.txt`：`fef753b` 版拒绝回执 7 个合成任务、错轮/截损/旧代次/新代次/批准丢回执与计数（11 查询 1199 B）。
- `docs/ANDROID_P08_ROUTE.md` + `.trace.txt`：P08 原文对照、六组旧范围核对、派发/换端/旧许可路由离线观察器与“云端改派未验”。
- `docs/ANDROID_P08_SCOPE.md` + `.trace.txt`：P08 执行位置与文件传送分开确认六组实窗及 1815 B 提交/654 B 查询计数。
- `docs/ANDROID_REAL_DEVICE.md` + `.trace.txt`：Redmi K30 5G 真机审计、16/16 原生离线、P08 relay/window/window-refusal/window-pair/window-interrupt、签名 AppView 五轮、收紧后失败样本与设备离线。
- `docs/ANDROID_SIGNED_AVD_FIVE.md` + `.trace.txt`：AVD 签名 AppView 五轮（offline/equal-fresh/upgrade/upgrade-revoke 四轮通过、旧 equal 过期拒装）、双时钟与构建/依赖审计。
- `docs/ANDROID_SIGNED_INFLIGHT.md`：入途升级持留旧 HostCall、`upgrade`/`upgrade-revoke` 两新装、审计 `[1,2]`、无重放与未验项。
- `docs/ANDROID_SIGNED_APPVIEW_E5A64A.md` + `docs/ANDROID_APPVIEW_HEALTH_E5A64A.md`：签名分账页官方 NSH AppView 初轮与同会话 frame/PixelCopy 健康观察、撤权/焦点/坏像素/升级负例与边界。
- `docs/ANDROID_CERTIFICATE_2CC.md`：个人信任 `2cc404c` 证书时效、官方 NSH 接受而共享 trust 拒绝、版本栅栏与未验平台防回滚。
- `docs/ANDROID_NATIVE_P03_P04_042.md`：原生 shell/主机 P03/P04 定向测试（`04271ff`）与合成范围。
- `docs/ANDROID_OFFLINE_ENGINE_0DC.md`：无 Java 离线 NSH 页（`bb051b3`、`9b9260c`）撤读权零草稿、无界面限额、no-JNI 依赖审计与边界。
- `docs/ANDROID_MODEL_D4C_STARTUP.md`：无界面模型页 build1/2 启动票据、`Unconfirmed` 否定性证据、临界启动/旧 lease/模拟单项撤权。
- `docs/ANDROID_N08_MODEL_EQUAL.md`、`docs/ANDROID_N08_OFFLINE.md`：N08 离线本地标题/待处理队列/恢复唯一激活（L）与实窗 Equal 滑块、五进程不重放、图宽（E）及未验。
- `docs/ANDROID_NSH_PLAN_56C030F.md`：结构化分账测试包 `56c030f` 隔离导入、身份隔离、`NshTrust` 升级/重开及限额未触发。
- `docs/ANDROID_NSH_SIGNED_SPLIT_20261228.md`：三批签名分账页（原始/长拖候选/现场 MiniCPM 结构）JNI 拖动/升级/撤权与边界。
- `docs/ANDROID_OFFICIAL_WINDOW_PROBE.md`：官方 NSH 0.11.1 counter 示例 AVD 窗口/触摸探针，非业务页、非健康回执。
- `docs/ANDROID_WINDOW_HEALTH_TOUCH_BOUNDARY.md`：官方 Android NSH 的 Java/JNI 边界、`Ready`≠健康、APK 签名链缺口及无界面否定性证据。
- `docs/ANDROID_PERSONAL_EXCLUSIVE_JNI.md`：隔离 `local.pawko.nshservice` 独占宿主 JNI、恢复/撤权/多进程锁/强停重开与 advisory lock 边界。
- `docs/ANDROID_NATIVE_SESSION_HEADLESS.md`、`docs/ANDROID_NATIVE_253_RECONCILE.md`、`docs/ANDROID_NATIVE_600_DISPATCH.md`、`docs/ANDROID_NATIVE_8D04_EVIDENCE.md`：原生依赖/JNI 边界（929 等）、回执未知/缺失/不符跨进程核对、分账 dispatch 与 C ABI 内存渲染（均非导出/验收通过）。
- `docs/ANDROID_RECONNECT_1A0A152.md`、`docs/ANDROID_RECONNECT_GATE_TEST.md`：历史 Mac→Android 回环断线重连两轮（首轮摘要缺失、次轮完成摘要，无独立执行 ACK）与 FIFO 放行自检。
- `docs/ANDROID_CROSS_CONTROL_TEST.md`、`docs/ANDROID_CROSS_PRIVATE_STREAM_975B2C9.md`、`docs/ANDROID_LOCAL_REVIEW_PIPE_TEST.md`、`docs/ANDROID_MAC_CROSS_REPLAY.md`：配对私有输入/跨端控制与选图/本地 FIFO 放行/待执行 Mac 联测计划（含未完成与失败轮）。
- `docs/ANDROID_V09_TASK_EXPORTER_EVIDENCE.md`：任务页与导出绑定 JNI（`82c7150`/`fb44f49`），并声明 P03/P04/P08 待共享接口、不构成通过。
- `docs/ACCEPTANCE.md`、`docs/MACOS_V07_ACCEPTANCE.md`、`docs/RELEASE.md`、`docs/BUILTINS.md`、`docs/NETWORK.md`、`docs/FIELD.md`：v0.3 历史验收（D/A 表、真机/AVD/本地模型与合成语音、未测项）、macOS 第 20 章 M01–M06 未完成记录、0.3.0 发布/迁移/回退边界、内置二插件与网络直连/中转说明。
- `docs/evidence/*.txt`（`android-avd`、`clients*`、`field*`、`journey`、`lan*`、`mac-ui`、`model`、`network`、`regression`、`scoped`、`voice-history`、`voice-live*`、`window*`、`sources.sha256`）：v0.3 历史证据原文，被 `docs/ACCEPTANCE.md` 引用；不是 Android NSH v0.9 P/N 轮。
- 其余存在但本轮只通过索引/树清单查看的 `ANDROID_*.trace.txt`、`.control.txt`、`.pair.txt`、`.role.txt`、patch 与构建脚本：作为上述文档的逐事件/构建附件，未逐行重读。
