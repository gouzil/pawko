# Android 验收索引（PRD v0.9 第 21、22 章）

## Android 分支整合 `09849b5`

2026-12-31 在 `a849cfd` 上整合 `09849b529d8a2838f6d2212f77a3c701c244fc55`。沿用其原生 justfile 和模型启动器，移除旧 Java 宿主、JNI 桥及对应专用测试。以下历史证据保留原轮次和入口名。当前 Android 测试使用 `tools/nsh-native-p08-dual.sh` 和 `tools/nsh-android-signed-appview-test.sh`。原独立策略探针的撤权用例已移入 `native-index`，仍使用相同的策略源码。

| 入口 | 本轮结果 |
| --- | --- |
| `make native native-test`（迁移前入口；当前为 `just native native-test`） | 合入后的相册库离线构建成功，178 个库测试、7 个集成测试和 4 个文档测试通过。 |
| `cargo test --offline --locked --manifest-path personal/shared/Cargo.toml`，另加 `--features experimental-build-activation` 复跑 | 默认和实验配置各通过 23 项，6 项按原设置忽略。首轮全禁网络的沙盒阻止两个跨进程测试绑定 Unix 套接字，退出 101。保留 IP 拒绝并允许本机 Unix 套接字后通过。 |
| `NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-dual.sh native-index` | 专属只读 Android 15 arm64 AVD 上 13 项相册、2 项信任及 2 项个人共享测试通过。原生测试 ELF 依赖树无 JNI。 |
| `NSH_SERIAL=emulator-5598 NSH_N05_PROBE=durable sh tools/nsh-native-p08-dual.sh window-voice` | [N05 历史回执](ANDROID_N05_COPY_HISTORY.md)三案通过，各复制一次，确认 2 条、待核实 1 条。丢回执后 PID `4931 → 5548 → 6343`，确认未落盘案 `6826 → 7452`。APK 摘要 `ca0d91f9c475dd5d5da0c07930c947b8e7c1766d82c4a6679dc8bcb58dbafb69`。 |
| [离线现签及 travel 入口](ANDROID_N01_N02_SIGNED.md#离线复跑) | 同一 APK 的两版分账实窗通过。300 元、零车费，升级后显式应用 120／120／60 元。PID `9112 → 9366` 重开保持 12 写。APK 摘要 `dd3e2855227a04b6e996440edd582defa6841b8ac35677c293831551dde2b7e0`。 |
| `NSH_SERIAL=emulator-5598 sh tools/nsh-native-p08-dual.sh window-voice` | 在整合提交 `052dd0de1c5a74c109cbf9ea69cb33ad1ecc8ff0` 上复跑完整 P06 实窗，退出 0，无首败。14 案 100 次状态快照、8 案重开、6 案冷开通过；相册语音回归导出一次，2 张封面、947 字节。耗时 22 分 37 秒（含离线构建）。APK 摘要 `f3c99f645c7d9466bca1b53b0c21e6b329806120e680b60f6b32d31076fb6386`。 |

两份测试 APK 均通过 v2／v3 验签、零申请权限及官方 DEX 和 Rust 原生库比对。使用固定输入及官方 NSH Android SDK 0.11.1。宿主 `rust-objcopy` 缺少 `libLLVM.dylib` 的剥离告警仍在，NDK 剥离和实窗运行通过。测试包、临时目录和本轮专属实例已回收。历史真机记录单列，本轮未运行真机、正式应用、模型或 Mac 窗口。

上述完整实窗复跑在 2026-12-31 的 Android 15/API 35 arm64 专属只读 AVD 上完成，核心 `023bf6d5f7fb21a6cf46738145be2a1f23364a6a`、NSH `9b9260cd8ce04e797729e424c6188f79715bce85`。本轮未验项：真机、正式包、真实模型和 Mac 实窗未运行；测试包、临时目录与本轮只读实例已清理。

基线为本分支 `59894b7`。本次在 Android 15/API 35 arm64 专属 AVD 补跑了 [16 项原生测试、APK 与进程检查](ANDROID_INDEX.trace.txt)。其余按历史实测轮标识，后文的版本是各自固定输入。没有把多轮通过拼成某一版产品整体验收。平台为模拟器，配对、授权、身份、音频事件与数据均用实验夹具。真实手机单列见 [Redmi K30 5G 真机隔离验收](ANDROID_REAL_DEVICE.md)；该轮不改写本页原有模拟器/主机各行的范围。正式包、受保护身份和真实录放尚无证据。

## P09 普通与受保护应用保留数据卸载和原包重装

[普通版实窗](ANDROID_P09_RETAINED_ORDINARY.md) · [普通版轨迹](ANDROID_P09_RETAINED_ORDINARY.trace.txt) · [受保护第二版实窗](ANDROID_P09_RETAINED_PROTECTED.md) · [受保护轨迹](ANDROID_P09_RETAINED_PROTECTED.trace.txt)。两组分别在同一隔离 APK 和宿主安装中完成一次注册注销、原回执核对和一次原包恢复。未批准时注册为零，独立授权前零启动。普通组另拒绝另一份有效签名包。受保护组核对原 Head、下限与原两次启用保持。两组重新授权后各拖动一写，冷开只回读。

[普通首版停用后预览实窗及首败](ANDROID_P09_STOP_PREVIEW.md) · [脱敏轨迹](ANDROID_P09_STOP_PREVIEW.trace.txt)。宿主在用户选择前拦截联网候选。原版主动停用后，卸载预览从漏报修复为显示 1 条待核对调整，处理旧回调后显示 0 条，保留说明持续可见。取消无改动，确认只注销一次，换 PID 核对同一回执，原包独立批准后恢复一次。另行授权后一手势一写，冷开零补写。

[管理回执未交付的 Android 实窗](ANDROID_P09_REPLY_LOSS.md) · [脱敏轨迹](ANDROID_P09_REPLY_LOSS.trace.txt)。普通 v1 与受保护 v2 各自验证卸载和同签原包重装已落盘但管理页未收成功回执。重复点击无重复提交，迟到提示不覆盖已核对状态。换 PID 读原回执，无自动启动和授权。各注销、恢复一次，另行授权后拖动一写，冷开零补写。

## P09 受保护应用停用与再启用

[Android 实窗、首败与复跑](ANDROID_P09_APP_MANAGEMENT.md) · [脱敏轨迹](ANDROID_P09_APP_MANAGEMENT.trace.txt)。同一隔离安装的受保护 v2 经实际点击停用、重复停用、在途及迟到回调拒绝和换 PID 零启动。显式再启用时仍零业务授权。另行模拟授权、开页后拖动一次一写，再重开只回读。当前包吊销后再启用被拒，安装记录和草稿保留。正式入口、系统许可、卸载及真机未验。

## M05 插话后暂停访谈与 Android 地图

[离线联测、失败与复跑](ANDROID_M05_MAP.md) · [分块收据和三处读数](ANDROID_M05_MAP.trace.txt)。专属 AVD 从 NSH 实窗发起下载，Mac 隔离测试包每轮等 Android 落盘并回读后才刷新。八块到齐，匹配回执才显示已暂停，相册只写一次并核实第二张封面。使用本地测试中继和合成输入，已配对真机下载仍待验。

## P06 已确认相册换 PID 重开

[只读历史、单独授权与复跑](ANDROID_P06_CONFIRMED_RESTART.md) · [单次连续全量](ANDROID_P06_FULL_RUN.trace.txt) · [上轮分段轨迹](ANDROID_P06_CONFIRMED_RESTART.trace.txt)。同一隔离包安装连续通过原 14 例、8 例重开、同进程相册与已确认相册六案。Launcher 回页后原结果不变，新相册未沿用原任务状态。另核对停止回执、单次写入、第二张封面与摘要。

## P06 静音、语音继续与相册执行

[执行端和独立回读](ANDROID_P06_ALBUM.md) · [脱敏记录](ANDROID_P06_ALBUM.trace.txt)。待确认、等待暂停回执和已暂停时，语音继续均未触发相册写入。单独继续相册、复核封面、确认和执行后仅写一次，第二张居首。沿用下方只读历史和未收到完整回执的判据。

## P06 同一安装下的进程退出与重开

[冷启动、原始失败与边界](ANDROID_P06_RESTART.md) · [PID 和回执轨迹](ANDROID_P06_RESTART.trace.txt)。复跑下方 14 例，新增静音、切换等待、急停、撤权各两种进程退出方式。核对系统启动器、旧会话只读记录、未发半句、待确认相册和独立新建。

## P06 关页后切换交互与系统快捷方式

[专属 AVD 操作与限制](ANDROID_P06_VOICE.md) · [14 例脱敏记录](ANDROID_P06_VOICE.trace.txt)。关页后长按隔离包启动器图标，分别点打断、静音、急停与撤权。切换前、中、后及静音后终止共 14 例。已测同进程 NSH 重开与显式继续，收播与停止回执均为合成。

## P01 服务清单与宿主观测（第 22 章）

[专属只读 AVD 实窗与对照](ANDROID_P01_CATALOG.md) · [逐次点击、快照与构建摘要](ANDROID_P01_CATALOG.trace.txt)。同屏核对来源、设备、安装位置、版本、依赖、选择和观测。停用、不兼容与 Mac 离线均清除失效选择。合成报告和进程内票据的范围见记录。

## P08 第 22 章拒传后换端复核

[原文与六组映射](ANDROID_P08_ROUTE.md) · [离线选址、派发和重开事件](ANDROID_P08_ROUTE.trace.txt)。拒传、发前撤权和替换目标均未生成帧。回执丢失只向原 Mac 查询一次，导出一份。备选设备只在模拟清单中可选。产品级云端自动改派仍未验。

## P08 执行位置和文件范围（事项 99）

[分步授权及重开对照](ANDROID_P08_SCOPE.md) · [脱敏轨迹](ANDROID_P08_SCOPE.trace.txt)。专属只读 AVD 上独立确认 Mac 执行和手机文件许可。拒绝执行、拒传和发前模拟撤权都检查新进程重开。接收后 Mac 独立拒绝或批准另计，沿用本机管道和模拟授权。旧窗口、写后宿主换权及真机历史单列。

## P03/P04 写后丢回执与两次切换

[双窗操作、授权对照与复跑](ANDROID_P034_WRITER.md) · [脱敏记录](ANDROID_P034_WRITER.trace.txt)。共用层 `0c7b0d2` 的专属 AVD 轮先在 Mac 测试窗批准一次，丢回执后从手机实窗切换 Agent 和调度。撤权、代次不符与旧授权回放均拒绝交付，重开后核实唯一导出与第二张封面，再重开从本地恢复。原 P03/P04 历史轮见下表。

## P08 专属 AVD 复核

[本轮输入、操作顺序和边界](ANDROID_P08_PAIRED.md#avd-switch) · [分入口事件和构建摘要](ANDROID_P08_AVD_SWITCH.trace.txt)。`window-pair` 使用同步测试窗，真实 Android 页面显示切换完成后才触发 Mac 旧控件。`window-interrupt` 使用原始窗口，覆盖决定前中断、手机重开、写后丢回执和只读核对。两轮均在 API 35 arm64 专属模拟器运行，沿用下文单列的真机历史。

## 签名 AppView 五轮复核（独立 AVD）

[本轮复测](ANDROID_SIGNED_AVD_FIVE.md) · [脱敏签名、证书、APK 和界面事件](ANDROID_SIGNED_AVD_FIVE.trace.txt)。模拟器实窗四轮通过，原 Equal 按预期在安装前拒绝。U 旧材料已过期，两条在途升级用固定 U 输入和原离线签名器分别开新轮。当前真机入口未运行，历史轮见 [真机记录](ANDROID_REAL_DEVICE.md)。

## 复测入口

在本树根目录、原专用 AVD 和离线缓存就绪时运行。脚本核对序列号、名称、工作区路径和 ABI；窗口还检查 API、安装冲突并回收本次安装。每行开头注释为下表的命令代号。不同模式串行运行。签名材料须先看下方有效期。

```sh
export NSH_SERIAL=emulator-5598
# P06  专属只读 AVD，Android 启动器快捷方式与 NSH 页
sh tools/nsh-native-p08-dual.sh window-voice
# R  共用库定向用例，shell 进程
sh tools/nsh-native-p08-dual.sh native-index
# W  Android 窗口 + Mac 独立进程，本轮补验
sh tools/nsh-native-p08-dual.sh window
# D  双窗口手机拒绝、Mac 拒绝与直接关窗，含本机进程批准对照
sh tools/nsh-native-p08-dual.sh window-refusal
# H  两端原生进程含重复核对、缺失结果
sh tools/nsh-native-p08-dual.sh handoff
# B  两个实际窗口，待确认换 Agent、写后换调度和回查
sh tools/nsh-native-p08-dual.sh window-pair
# 同一 AVD，原始 Mac 测试窗在 READY 后中断
sh tools/nsh-native-p08-dual.sh window-interrupt
# L  独立导入样例，构建端可用性由宿主模拟
NSH_HEALTH=observe NSH_CROSS_TEST=offline sh tools/nsh-android-signed-appview-test.sh
# E  原 Equal 只作过期拒绝。新轮另用公开源码签名
NSH_HEALTH=observe NSH_CROSS_TEST=equal sh tools/nsh-android-signed-appview-test.sh
NSH_HEALTH=observe NSH_CROSS_TEST=equal-fresh sh tools/nsh-android-signed-appview-test.sh
# U  原包已过期，原签名材料的 build=2 只保留历史命令；在途用新轮
# 原轮历史 NSH_BUILD=2 NSH_HEALTH=observe sh tools/nsh-android-signed-appview-test.sh
NSH_FRESH_INFLIGHT=1 NSH_HEALTH=observe NSH_CROSS_TEST=upgrade sh tools/nsh-android-signed-appview-test.sh
NSH_FRESH_INFLIGHT=1 NSH_HEALTH=observe NSH_CROSS_TEST=upgrade-revoke sh tools/nsh-android-signed-appview-test.sh
NSH_HEALTH=deny sh tools/nsh-android-signed-appview-test.sh
# 真机（Redmi K30 5G）单列入口，详见 ANDROID_REAL_DEVICE.md
# 上面导出的 NSH_SERIAL=emulator-5598 会让真机入口拒绝，先清除
unset NSH_SERIAL
sh tools/nsh-real-device-p08.sh audit
sh tools/nsh-real-device-p08.sh blockers
sh tools/nsh-real-device-p08.sh native-index
sh tools/nsh-real-device-p08.sh relay
sh tools/nsh-real-device-p08.sh handoff
sh tools/nsh-real-device-p08.sh restart
sh tools/nsh-real-device-p08.sh interrupt
sh tools/nsh-real-device-p08.sh link-drop
sh tools/nsh-real-device-p08.sh appview
sh tools/nsh-real-device-p08.sh window
sh tools/nsh-real-device-p08.sh window-refusal
sh tools/nsh-real-device-p08.sh window-pair
sh tools/nsh-real-device-p08.sh window-interrupt
sh tools/nsh-real-device-p08.sh signed-appview-offline
sh tools/nsh-real-device-p08.sh signed-appview-equal
sh tools/nsh-real-device-p08.sh signed-appview-equal-fresh
sh tools/nsh-real-device-p08.sh signed-appview-upgrade
sh tools/nsh-real-device-p08.sh signed-appview-upgrade-revoke
```

E 的 build 1/2 分别于 2026-12-29 05:20:41 / 05:21:05 UTC 到期，U 两包于 2026-12-30 02:31:25 UTC 到期。过期要拒绝并另开独立签名轮，不能更改时钟、混用测试根或把重签结果回填原轮。L 用校验过的源码另签一次性测试包。材料依赖、根与摘要见各行原始记录。真机轮于 2026-12-29/30 UTC 记录：原 `equal` 已过期并在 `prepare_equal.py` 拒绝（退出 1，未安装）；随后在 `signed-appview-equal-fresh` 中用固定公开源码、Rust `nsh-package` 和全新临时根另开独立轮（新根/新包/新证书，旧根不复用），详见 [真机记录](ANDROID_REAL_DEVICE.md)。

## N01–N08

| 编号与覆盖 | 固定输入和入口 | 实际观察与回读 | 失败、缺口 |
|---|---|---|---|
| N01 专属 AVD 受保护首发与原包加载 | [受保护首发及现场原包](ANDROID_N01_PROTECTED_FIRST.md) · [脱敏轨迹](ANDROID_N01_PROTECTED_FIRST.trace.txt)；[旅行分账旧入口](ANDROID_N01_N02_SIGNED.md)、[实窗](ANDROID_SIGNED_APPVIEW_E5A64A.md) 4b07880、[首帧核对](ANDROID_APPVIEW_HEALTH_E5A64A.md) 3066c48、[模型候选](ANDROID_N08_MODEL_EQUAL.md) bed84ef | 本机生成、离线构建、签名与启用的两份原包原样交接。Android 空安装手动初始信任，独立模拟批准，确认前零启动。两版各启用一次，实际加载包摘要均匹配发端，同一 APK 四次健康开页，两次冷重开无补写。旧同源码新签及独立预建候选分列。 | Head 与批准是隔离模拟。正式主对话、可信构建交付、平台身份与审批、手机独立生成及真机未验。 |
| N01 Android 首发中断恢复 | [恢复实窗](ANDROID_N01_FIRST_RECOVERY.md) · [脱敏轨迹](ANDROID_N01_FIRST_RECOVERY.trace.txt) | 两次独立安装，批准未确认和启用回执缺失均强停、换 PID 重开。批准只读复核后仍待确认，启用未知时仍待核实，查到原回执后显式恢复围栏。每案最终累计启用 1 次，首版健康开页 1 次，草稿写入 0。 | 同源码新签、Head 故障注入和手机模拟批准。自然回收、写入中断、正式身份与回执、真机未验。 |
| N02 Android 实窗通过 | 6c9e73c R；[历史首帧](ANDROID_APPVIEW_HEALTH_E5A64A.md)、[均分](ANDROID_N08_MODEL_EQUAL.md)；[旅行分账两版](ANDROID_N01_N02_SIGNED.md) | 系统输入 300 元、车费零，升级保留三等份和输入。儿童卡片前移，点击应用后 120／120／60 元。两次系统拖动的三条回执守恒，末比例 10／10／6；换 PID 重开只回读，草稿累计 12 次写入保持。 | 两版基于外部模型结构和同源码新签。Android 预建候选与批准为隔离对照，初始失败单列。真机、手机独立生成和跨端输入未验。 |
| N02 受保护改版中断恢复 | [改版恢复实窗](ANDROID_N01_UPGRADE_RECOVERY.md) · [脱敏轨迹](ANDROID_N01_UPGRADE_RECOVERY.trace.txt) | 已有非默认草稿时验证批准待确认和启用回执未知两案，强停换 PID 后只读核对。旧版冷开均由原保护接口拒绝。显式确认及启用或围栏恢复后，v2 各累计启用 1 次，原比例保留至手动应用。金额守恒，末次冷开零补写。 | 同源码新签、模拟批准及文件 Head 故障，真实进程退出和窗口。真机、平台回执、自然回收及掉电未验。 |
| N03 双安装规则与本地隔离通过 | [双安装](ANDROID_N03_ISOLATION.md) · [脱敏轨迹](ANDROID_N03_ISOLATION.trace.txt)；[跨版在途](ANDROID_SIGNED_INFLIGHT.md) dbcf09a + 2cc404c，U；[本地草稿](ANDROID_N08_OFFLINE.md) 4f9e9fc，L | 同一 AVD 两个 APK 同时安装，独立加载同一份验签分账页。A 保存后 B 默认首开零草稿；同值输入和同手势金额相同且守恒。仅改 B 后两端各换 PID，只回读本地草稿，写入数分别保持 5、8，对侧存储指纹不变。历史同安装升级的旧请求拒绝与跨进程零重放另列。 | 初轮 UI 树抓取退出 255，修复有界重取后重跑通过。配对换机、真实身份与权限、输入传递、同步、家庭列表及链接和缓存隔离未验。 |
| N04 隔离实窗和模拟 | [N04 最小授权](ANDROID_N04_AUTH.md) · [脱敏轨迹](ANDROID_N04_AUTH.trace.txt)；[0ba6030](ANDROID_OFFLINE_ENGINE_0DC.md)、dbcf09a U、6c9e73c R | 合规签名页实际手填 300 元、车费零并拖动，重开零补写。签名增权候选预览拒绝、未到用户选择；错误配置有可见提示，目标页零启动，旧草稿保持。既有 Headless 模拟的传输及账单处理器均零，文件 API 拒绝。 | 正式授权选择、该增权包在选择手填后的行为、Android 原生取数、文件 I/O 计数以及真实系统授权未验。旧探针仅在本进程限制 socket。 |
| N05 专属 AVD 目录实窗与模拟撤权 | [目录另存与回执](ANDROID_N05_COPY.md) · [脱敏轨迹](ANDROID_N05_COPY.trace.txt)；1d64938、[恢复授权](ANDROID_OFFLINE_ENGINE_0DC.md) 1fa2398、fbd0e94 | 私有导出与目标目录另存分开，正常许可下原 Rust 适配器写入并回读一份。预览后旧页撤权与换 PID 重开均拒绝，目录零新增、零改写。同页迟到可交付原返回，丢回执重开保持待核实，未重发。历史的私有恢复、转移许可与 Mac 拒绝分别见原证据。 | 目录许可及回执拦截由隔离宿主模拟。正式 Android 相册另存仍拒绝，外部副本缺可持久绑定操作的只读查询；真实目录选择与撤权、系统和真机未验。 |
| N05 Android 另存历史只读核对 | [实窗、首败与命令](ANDROID_N05_COPY_HISTORY.md) · [脱敏轨迹](ANDROID_N05_COPY_HISTORY.trace.txt) | 先登记再调用原适配器。已确认但页面未收到结果时，换 PID 按当前模拟许可核对原历史回执。确认未落盘、摘要不符或撤权仍待核实，冷开调用适配器和查找目标目录均为 0。 | 路径缺失对照仍可核对历史；独立文件计数仅为测试证据。正式目录许可、当前外部副本状态和真机未验。 |
| N06 专属 AVD 通过 | [签名拒绝与重开](ANDROID_N06_SIGNED.md) · [脱敏轨迹](ANDROID_N06_SIGNED.trace.txt)；[证书反例](ANDROID_CERTIFICATE_2CC.md)、6c9e73c R、dbcf09a U | 内容不符、候选吊销、目标版本配置不兼容、未批准扩权均在启用前拒绝。四次可信旧版换 PID 重开零补写，主动拖动守恒。双吊销冷启动实窗提示停用，旧页零启动、零回调、草稿不变。 | 0.11.0 是隔离目标配置。正式用户拒绝、实际旧运行时、热吊销、真实信任状态及平台防回滚未验。 |
| N06 Android 运行中包吊销 | [停用实窗](ANDROID_N06_HOT_REVOCATION.md) · [脱敏轨迹](ANDROID_N06_HOT_REVOCATION.trace.txt)，个人宿主 `bcdb66c` | 修前只吊销当前包仍新增两写。修后仅吊销候选时可信旧页的在途回调和新拖动各一写，重开无补写。当前包吊销时同 PID 显示停用，在途更新、旧控件位置的新手势和迟到载荷重放均零新增写入。换 PID 后拒绝启动，保留吊销前草稿。 | 本机签名清单和模拟可信交付。原回调来自系统手势，迟到回调由测试重放。正式清单分发、平台信任与真机未验。 |
| N06 Android 受保护改版后热吊销 | [第二版实窗](ANDROID_N06_UPGRADE_HOT.md) · [脱敏轨迹](ANDROID_N06_UPGRADE_HOT.trace.txt)，个人 `7f64e0f65e78` | 两套安装各自首次确认、保留非默认草稿和独立批准升级。只吊销 v1 时，v2 单次新拖动一写，重开无补写。吊销当前 v2 时同 PID 停用，在途、新手势和迟到载荷重放零写；换 PID 后 v2 因吊销、v1 因摘要或信任下限拒开，v2 当前记录及草稿保留。 | 本机签名清单复用原测试交付；窗口、手势和强停真实，批准与迟到载荷重放为隔离样例。正式授权、清单分发及真机未验。 |
| N07 专属 AVD 合成并行 | [限额与双路回执](ANDROID_N07_LIMIT.md) · [同进程时序](ANDROID_N07_LIMIT.trace.txt) · [历史单页](ANDROID_NSH_PLAN_56C030F.md) · [独立 P06](ANDROID_P06_VOICE.md) | 同一 PID 的正常对照和 3 个实窗超限场景均通过。外层打断、静音和停止及独立清单第 2 步均落在 guest 首末脉冲内。SDK 2,000 ms 截断后 guest 有新回调并可退出，清单完成，未发草稿和待确认相册保持。 | 回执为合成。该轮系统启动器独立回归。全局授权失效、真实录放及真机未验。 |
| N07 Android Launcher 与限额重叠 | [系统快捷方式实窗](ANDROID_N07_LAUNCHER_LIMIT.md) · [脱敏轨迹](ANDROID_N07_LAUNCHER_LIMIT.trace.txt) | 隔离 APK 保留原 NSH Activity，系统入口使用独立任务栈。三种 Launcher 快捷方式在同 PID 的 JS 2,000 ms 预算内点击、收件、处理并得到合成回执。回原页得到新回调，清单达 3/3，草稿和待确认封面二保持，零导出。 | 原清单切后台销毁、早读日志和超时后处理各有记录。正式入口、真实录放、权限变更与真机未验。 |
| N08 隔离场景部分通过 | [4f9e9fc](ANDROID_N08_OFFLINE.md) L、[bed84ef](ANDROID_N08_MODEL_EQUAL.md) E，个人层 6c9e73c | L 只改宿主本地标题，草稿、缓存字节和页内标题保留。离线待处理 1、领取 0、激活 0，恢复后领取和批准激活各 1，重复操作拒绝，重开不重放。E 五进程保留输入，真实均分控件一次滑动三次更新，末值 6/6/6。 | L 是预插控件，E 是外部模型结构转译、另行制包的原签名页。首轮模式检查和过时图形断言失败已留存。断建靠扣留候选模拟，未测真实断网、手机独立模型生成、签名和构建交付。 |

## 插件与跨端

| 编号与覆盖 | 固定输入和入口 | 实际观察与回读 | 失败、缺口 |
|---|---|---|---|
| P01 原生契约 | [c38b0a8](ANDROID_OFFLINE_ENGINE_0DC.md) → fbd0e94 R，W | 同表列内置、停用、不兼容、仅 Mac；选中但缺运行观测为 None，已观测无提供方为 false，匹配才为 true。W 显示执行位置和两文件。 | 旧 bool 混淆未知与停用。旧轮为合成只读清单。本轮补[隔离清单窗口](ANDROID_P01_CATALOG.md)，系统可信探测和实际服务生命周期仍未验。 |
| P03 部分 | [1d64938](ANDROID_NATIVE_P03_P04_042.md) → 7da23e0、[af6b25a](ANDROID_P08_PAIRED.md) 和本轮 R、B | 同一任务待确认，旧顺序切日期优先，保留草稿、进度 2/2、第二张封面、素材范围。旧票按批准失败，新票才写一份。原生线程的三段合成访谈可前进。 | 拒绝旧票预检与实际按键分列。Mac 是内置自动控件，未录音、未并行真实转写，未验真机。 |
| P04 部分 | [写后退出](ANDROID_NATIVE_P03_P04_042.md) R，[独立进程](ANDROID_P034_HANDOFF.md) H、[手机实窗](ANDROID_P034_WINDOW.md) 和 B，均用 fbd0e94 补核 | 原生子进程写后退出，重开换调度，晚到旧执行被拒。双窗口检查点 1→3→7→9→11，累计导出 0→0→1→1→1。手机进程重开，只查原操作 109 字节，Mac 再写 0，第二张封面与唯一密文内容一致。 | 回执丢失和迟到注入为模拟。未验证真实设备网络中断、掉电、系统可信持久化。旧 [99ae531](ANDROID_RECONNECT_1A0A152.md) 为历史回环实断，首轮摘要缺失、独立次轮观察到完成摘要，仍无独立执行 ACK。旧工具不在本轮开放范围。 |
| P06 原生合成 | fbd0e94 R，interaction 七项 | 等待收音和播放两端停止后切换，旧代次和重复事件被拒。撤权、手动停止取消待切换，提交不明可停止，合成事件重开和子进程去重。 | 历史仅合成契约。后续[系统启动器与 NSH 实窗](ANDROID_P06_VOICE.md)另验，真人录放与正式通知仍待验。 |
| P08 部分 | [独立进程对照](ANDROID_P08_DUAL.md) ef2b42a；[单窗口](ANDROID_P08_WINDOW.md) bbbdbe4、[双窗口](ANDROID_P08_PAIRED.md) af6b25a、[拒绝对照](ANDROID_P08_REFUSAL.md) 59894b7 和本次 W，实窗共用 fbd0e94 | 画册只在 Mac，手机列两张并选第二张封面。首次 138 字节素材，批准写后丢回执回查 109 字节、零新增素材，产物摘要与封面相符，导出一次。 | 合成配对和授权、ADB 信箱与本机管道。未验真实断网、云侧监控、真机、真人确认或正式跨端认证。 |

P03、P04 的[两次切换丢应答复测](ANDROID_P034_RESTART.md)固定 4c6034b，独立原生进程重开。[半交接与三处进程退出](ANDROID_P034_INTERRUPT.md)固定 a6c9470，两组修订 3 均阻断，主链 15 个检查点、1 次导出。

### P08 拒绝基线独立计数

- 手机拒绝传送或模拟撤回第二张权限，提交 0、素材 0 字节、无接收调用、导出 0。
- 手机同意一次后 Mac 按拒绝，已收到两张，旧票无法批准，导出 0。在线传回裸决定也缺少可验证回执，扣留后一并重开均待核实。
- Mac 直接关窗，无拒绝控件事件，原票可再次查看。查询同样 unknown，手机待核实。三种接收端场景共七次协议查询、零新增素材和导出。[原逐事件](ANDROID_P08_REFUSAL.trace.txt)单独保留。新版[拒绝回执独立进程与双窗口](ANDROID_P08_DECISIONS.md)按 fef753b 另测，旧版计数单列。

## 真机（Redmi K30 5G，Android 15 / API 35，ProjectPixelage）

真机为任务序列号 `adb-a8012cb-mG27u7`（ADB 实际以该前缀加 mDNS 传输后缀连接，记录中略去后缀），arm64-v8a，`local.pawko.travel` 0.3.0 (3) 已装但全程未启动/修改；RECORD_AUDIO 未授予。只读核对、现有 AVD 入口拒绝证据、APK 摘要、进程权限和完整逐项输出见 [Redmi K30 5G 真机隔离验收](ANDROID_REAL_DEVICE.md) 与 [逐项记录](ANDROID_REAL_DEVICE.trace.txt)。真机入口的 `audit`/`blockers` 只读不唤醒；其余模式先核对固定身份再点亮屏幕，所有模式均不修改正式安装、系统权限或网络设置。

| 真机轮 | 固定输入 | 实际观察 | 未验/边界 |
|---|---|---|---|
| 原生离线（真机 shell） | P08 `fbd0e94`，个人 `6c9e73c` | 三份 arm64 ELF，uid 2000 shell，16/16 通过（13+2+1）；Cargo 树无 jni；真机运行，无 APK | 主机编译、shell 运行，非应用沙盒 |
| P08 相册隔离 | `fbd0e94` | `relay` 8 场景全通过：拒绝/撤权 0 提交 0 导出；批准/丢回执/重复注入 1 提交 138 字节、1 写入、1 导出 979 字节、零新增素材；缺失保持待核实 | 合成相册与 ADB 信箱，无 UI、无真实网络 |
| P03/P04 交接与中断 | `fbd0e94`、`4c6034b`、`a6c9470` | `handoff` 43 步（14 检查点/1 导出/138 字节）；`restart` 丢应答 2 次（56 进程/14 检查点/1 导出）；`interrupt` 两组半交接阻断旧批准（2 检查点/0 导出），主链三处退出 75 为 Mac 执行端注入（真机侧 15 个进程，15 检查点/1 导出/摘要匹配） | 注入退出点与丢应答（丢应答/进程退出模拟），非物理掉电或真实网络丢包 |
| 真机传输断链模拟 | `fbd0e94` | `link-drop` 在暂存后与写入后各一次真实 `adb reconnect`（轮询重连 4–8 轮，非精确掉线秒数）：1 提交 138 字节、1 写入、1 导出不变、2 次重连、2 条 109 字节查询、封面 2、摘要匹配 | 仅无线 ADB 传输中断，不是应用网络栈断网 |
| 官方 NSH 离线实窗 | NSH 0.11.1 源码 `9b9260c`、发行 ZIP `9102f1…`、AAR `627bfdf9…`、离线签名材料 | `appview`：签包 `com.example.pawkorealoffline`（v2/v3 验签，权限声明 0，uid 10356）安装并实窗健康；完整离线流程含滑块 [6,10,10]→[4,10,10]→[3,10,10]→v2 [6,10,10]、改名不变输入/源包、待处理 1/领取 0/激活 0→领取 1/激活 1、三次进程重开不重放、宿主标题像素持久；过程中发现并修复 `offline.rs` build 2 版本断言与离线签名器 `version="1"` 不符的回归（`bed84ef` 引入，同样影响 AVD `L` 入口；本轮未在 AVD 复跑） | 单应用离线分账页，合成证书；非正式客户端、跨端、真实模型或真人确认 |
| P08 双窗口 UI（真机续轮） | `fbd0e94`；Mac `PawkoReview.app` pin `714a4bd9…` | `window`（APK `856b09…`，uid 10358）3 场景、`window-refusal`（APK `f63c8f…`，uid 10362–10366）5 场景、`window-pair`（APK `4c60e9…`，uid 10360/10361）2 场景、`window-interrupt`（APK `a3d2d1…`，uid 10359）全部真机退出 0；1080×2400 实际 bounds、`run-as` 私有信箱 0700、锁屏/前台守卫；中断轮 Mac 实窗 READY 后 SIGKILL、手机重开仅查 unknown、原票重开写一次并 verified、唯一导出一致 | 合成画册/Mac 实窗；中断为进程 SIGKILL/重开模拟，非物理掉电或应用网络断网；`window-interrupt` 仅真机，未在 AVD 复跑 |
| 签名 AppView（真机续轮） | U `9b9260c` 两版签名材料；offline/equal 固定 `/tmp` 材料；equal-fresh 新独立签名轮 | `upgrade`（APK `3605f8…`）、`upgrade-revoke`（APK `353d2a…`）在 U 证书 2026-12-30 02:31:25 UTC 前真机通过（记录 host 18:44:30/18:47:44 UTC）；`offline`（APK `698542…`）通过；原 `equal` 因证书过期（至 05:20/05:21 UTC）被 `prepare_equal.py` 拒绝且未安装；`equal-fresh`（APK `b92542…`）用固定源码+新临时根/证书（18:53:26–次日 18:54:26 UTC）真机均分滑块/三次回读/重开通过 | 合成签名页与测试根；原 `equal` 拒绝记录单列，新轮不回填旧轮；未跑 `off`/`revoke`/`badpixel`/`focus`/`NSH_BUILD=2` 等真机模式 |

真机续轮（基于 `d744674`）已执行 P08 双窗口 UI（`window`、`window-refusal`、`window-pair`、`window-interrupt`）和签名 AppView 的 `offline`、`upgrade`、`upgrade-revoke`、`equal`（过期拒绝）、`equal-fresh`（独立新签名轮）；真机入口显式白名单，默认 AVD 检查保留在 `else` 分支，未授权序列号和 emulator 序列号在设备操作前拒绝。真机为 1080×2400，所有 UI 坐标取本包控件实际 bounds，`run-as` 私有信箱 0700，读 UI/点击前核对前台与 `showing=false`/`screenState=SCREEN_STATE_ON`；旧 `window.py`/`window_driver.py` 的 1080×1920 路径仅留给 AVD。真机未复跑原有 AVD 入口和未列出的 `off`/`revoke`/`badpixel`/`focus` 模式；未验证真实系统权限/目录授权、麦克风与扬声器录放、锁屏解锁、物理掉电、真实应用网络/外网、正式应用双端配对、真实模型现场生成及长期低内存稳定性。`window-interrupt` 的 Mac 侧 SIGKILL 与 Android 重开、历史 `restart`/`interrupt` 注入、`link-drop` 无线 ADB 重连均不能替代物理掉电或应用网络断网（未做真实断电模拟）。最终只读 `audit` 与 APK 摘要确认测试包与 `/data/local/tmp/pawko-*` 无残留、`local.pawko.travel` APK SHA-256 仍为 `40b737b9a06cf279428ebdf948448ab917406d74c9922c0f2bb3c7f4a699f2b4` 且权限/版本未变。后续收紧复跑中 `window` 与 `window-refusal` 再次通过；`window-pair` 复跑在 Mac 0.5 秒自动批准时序竞争下失败并保留失败样本（先前 `c0d41d3` 轮通过）；随后无线 ADB 设备离线（多次重连未恢复），`window-interrupt` 与签名 AppView 未能用最终收紧代码复跑，详见真机文档的“收紧后复跑、失败样本与设备离线”节。已按协调要求清理历史构建与临时目录（build 约 86→14 GiB，删除指定 `/private/tmp` 临时目录约 3.9 GiB，保留固定输入/离线缓存/NSH 源码/AVD 与已提交证据）。

## 构建、进程、依赖与 APK

- **原生离线**。R 用独立 git archive、Cargo 离线锁、NDK arm64、禁 wrapper 和增量、禁网及禁止常见 Java 工具的构建策略。三份 ELF 在模拟器 shell 通过 13 + 2 + 1 个独立测试，子进程另列。所选 Cargo 依赖树未匹配 jni/jni-sys/jvm-sys，ELF 依赖见记录。未生成 APK。早期 [NSH 离线引擎](ANDROID_OFFLINE_ENGINE_0DC.md)只检查挂载文本。完整测试驱动经 TLS 验证器带入 JNI，见[依赖对照](ANDROID_NATIVE_SESSION_HEADLESS.md)，未削弱 TLS。此处只覆盖指定入口和目标，未全机审计进程。
- **官方窗口例外**。W 先构建 Rust 原生示例，再使用官方 Android 后端 NSH 0.11.1、Rust 组件与系统 Activity。官方宿主含 JNI，应用私有映射实际观察到 ART 和 libnsh。DEX 与官方 AAR 固定 classes.jar 经 D8 转换的字节一致。NDK 产物 libnsh.so 与原生 phone PIE（以 libphone.so 打包）逐字节比对，后者只依赖 libc、libdl。Java/JNI 仅用于官方 SDK、系统入口、DEX 和临时签名工具，业务入口 Rust，无自写 Java。旧 Java 宿主和自有 JNI 回归不复跑。
- **测试 APK**。W 通过 APK v2、v3 验签；调试安装、禁止备份，权限声明 0，控件驱动应用进程并启动原生 phone 子进程。单轮 SHA-256 见日志，每轮临时密钥不同。宿主构建阶段 rust-objcopy 去调试符号两次警告，NDK 处理、验签与三场景通过。Mac 进程为本机 arm64。测试包与私有目录已回收。未测正式安装、真实平台授权、真实无线网络、真人录放、正式模型或双端真机；本轮不操作原播报。
