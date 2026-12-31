# Android NSH v0.8：隔离探针与待验收

记录日期：2026-12-28。此记录不是产品验收通过；原有 42 项用例未重新执行，第三方插件仍属二期。下方早期探针结果与后续隔离宿主联测分开记录；双端接力和个人应用仍未接通。

## 早期探针：输入与环境

- 官方 [longbridge/nsh v0.11.1](https://github.com/longbridge/nsh/releases/tag/v0.11.1)，CLI 显示 `nsh 0.11.1 (9b9260c)`；官方 Android release AAR SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`，发行 zip SHA-256 `9102f125ad1effbe613f8ba07bb566d066819c179c7f1775907211337ca4e2c8`，已用随发行物提供的 SHA-256 文件校验。ABI 包含 arm64-v8a、armeabi-v7a、x86_64。
- Android SDK platform 35、build-tools 35.0.0、NDK 27.1.12297006，Rust 1.99.1；隔离模拟器 Android 15、API 35、arm64，独立应用 ID `local.pawko.nshprobe`，无手机连接。模拟器与构建输出均在本工作区 `build/`。
- 共享输入：`37cb29043547e58d6a69a1ab0d856b499cf16908` 的 `shared/album` 和 `shared/album-ui`，含 `1ed4dcb` 的策略原文；不合并分支。共用相册页离线构建成功，共享 Rust 4 项测试通过，Rust 库 Android arm64 交叉编译成功；共享相册页面在隔离 NshView 中出现「旅行相册」首帧，`album.snapshot` 固定返回 null、没有执行器，这不表示页面已接入业务。
- 同事的固定计数样例 `com.example.pawkotest` 1.0.0 build 1：包 SHA-256 `0c469e2022f08cfea37e0b15a29f616e1a32bb33b40d80a5df9ac76fb5e9d39b`，测试根公钥 SHA-256 `b0a37baa0dc0edbb341a7e185a9b058dfa5d418d793b1b407c1c531c59bb1f7d`。测试根只用于隔离探针，不是产品信任根。

## 早期探针观察

1. 独立 APK 中官方 `NshTrust.openPackage` 接受固定有效包；官方 `NshView` 在显示后的无障碍树出现 `[0][Tap]`，注入一次测试点击后出现 `[1][Tap]`，随后销毁视图，`send` 返回 false。固定样例不是相册页或真实业务。
2. 无效根被拒；`01 02 03` 包被拒，原因为 `bad magic`；对有效包最后一字节翻转后被拒，原因为 `the signature does not verify`。`setGrantedCapabilities` 对无效 JSON 返回 false、对 `{}` 返回 true，`setLimits(16,512,1000,100,1000)` 可调用；尚未证明实际能力被拒或限额被触发。
3. Android 独立 JNI 测试桥链接上述共享 Rust 库：测试身份的默认拒绝、测试授权后选择、旧 revision 拒绝、撤权拒绝、切换身份旧会话失效、旧身份 snapshot 拒绝、关闭后拒绝均通过。另对 `1ed4dcb` 策略原文交叉编译并运行原有 Rust 单测 1 项通过。这些都是固定数据模拟，非 Android 正式身份、系统授权、运行中视图撤权或真实写入。
4. 原有 `make android` 构建通过，输出 `local.pawko.travel` 0.3.0 APK，签名验证 v3 通过；该包未安装，也未包含本探针或正式 NSH 接入。`make test` 的 D01–D08 本次通过；它使用 JVM 临时身份与内存传输，不能算 Android 或双端真机结果，也不是全部 42 项验收。
5. 拟定接口的 Android `AlbumGuardImpl` 在隔离模拟器通过：选择第二张与确认得到 apply，已确认任务返回 duplicate，旧视图、旧 term、旧 revision、错误设备、撤权和越界封面返回 deny。它调用共享 Rust `decide` 和 `recheck`，`export.write` 与 `export.copy` 恒为 deny；已在模拟器以完成状态、测试摘要和目录标识验证未支持的 copy 被拒。后续 copy 必须使用宿主提供的目标目录标识并重查目录权限。此时 `AlbumGuard` 是探针构建时生成的临时接口桩，尚须与事项 96 的正式提交核对；测试调用者自行提供 allowed 和会话等数据，不是实际授权。JNI 返回值仅为测试时点的候选决策，不能当作后续执行授权。桥没有接入 `PawkoActivity`、页面或 `Engine`，正式产品构建没有启用它，保留原有可信界面。需要在可信会话和系统权限基础上与共享 Engine 持同一锁完成授权复核和副作用提交。
6. 官方 `NshTrust.openPackage` 文档说明接受包时持久推进最高 build。失败后版本回退、新增权限拒绝、丢失信任记录和重开路径未实测，不能通过删除记录绕过防回退；共用 trust `dda089e` 尚未接入。

## 早期探针复测

先使用官方 release zip 和其 `.sha256` 校验文件下载并校验，再解压；准备同事交接的上述固定样例与测试根，测试脚本会核对 AAR、样例和根摘要。先用 Android avdmanager 建立独立 `build/nsh-avd/pawko_nsh_test.avd`，从该工作区启动名称 `pawko_nsh_test` 的模拟器，指定独立 serial；脚本核对模拟器名和路径，拒绝真实设备。脚本会安装并卸载仅供测试的 `local.pawko.nshprobe`。

```sh
NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" \
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \
NSH_FIXTURE=/tmp/pawko-nsh-v08-exchange.2P0kbKov/signed \
NSH_SERIAL=emulator-5598 sh tools/nsh-android-probe.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-android-policy-probe.sh
```

需本仓库可读取上述共享提交、Rust Android target 和已缓存 Cargo 依赖；构建脚本将提交快照提取到 `build/shared-37cb290`，不修改他人工作区。固定样例交接目录是临时输入；失效时需要重新取得相同摘要的文件。未提交任何测试根私钥、包、音频或模型。

## 早期探针时的未完成及验收边界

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


## c41c279 隔离 Android 宿主增量

从正式共享提交 `c41c279e70feec3f16222474fd75d0516c43be10` 只读导出 `core`、`shared/album` 与唯一相册页；测试 APK 使用独立包标识 `local.pawko.nshhost`、Android 15 API 35 arm64 模拟器及测试账户和生成的两张图片。实际 `PawkoActivity`、`NshView`、JNI、共享 Rust `decide/recheck` 和 `authorize_write/recheck` 及共享 Engine 在该隔离 APK 内运行；没有合并共享分支或安装到真机。原来的 `make android` 本次构建和 v3 验签通过，但默认 APK 不包含 NSH 接入，不能当成此隔离 APK。

NSH 页面获显式权限上限仅 `album.snapshot`、`album.intent`，资源限额已配置；没有开放网络和文件能力。选择已选中本机相册后，页面读取 Engine 实际状态，第二张封面由页面点击提交；再次确认以旧版本重发被拒，内部执行记录写入 1 次，结果文件回读中第一个图片标记为第二张，提取的图片字节与第二张测试 PNG 一致；两张测试 PNG 的内容不同。模拟器以生成的有效 PNG 再次打开原生预览成功；第一次预览试跑失败，原因是测试用 PNG 的 IDAT CRC 错误，已改为 Android Bitmap 生成有效 PNG 后复测通过。另一相册撤权后，旧版本提交被拒且内部新写入为 0；尚未验证从旧 NSH 页实际发出撤权后的请求。

相册旧的 MediaStore 另存入口已在显示层隐藏，并在操作入口及执行前拒绝相册、未知任务和失效会话，拒绝发生在结果读取、MediaStore 查询和创建之前。隔离模拟器对已完成相册的旧入口、旧回调、撤权和旧会话执行测试：按目标名称查询包含 pending 的记录数保持不变，预置测试文件内容不变；确认相册原生预览仍可用。在同一隔离模拟器中，清单和本人记录各用合成测试数据调用实际另存执行路径一次，逐字节回读一致；清单重复另存未新增记录且内容不变，原有哨兵仍未变化。测试直接调用执行路径，没有覆盖用户点击确认。当前显示层仍按标题识别相册卡片；执行前另有任务类型检查，已向共享端请求暴露卡片任务类型以移除标题依赖。`export.copy` 在 JNI 一律拒绝，待共享目标目录、发起视图与版本绑定修复后再测试；不使用真实用户目录。

相册页初次接入时将权限上限设为空对象，页面反馈「相册暂不可用」；定位为该页面声明的两个 host 方法未被宿主上限允许，改为只允许这两个方法后，以上完整流程通过。有效固定签名样例和篡改包探针仍通过。模拟测试不能证明真机权限行为、跨设备接力或全部 N01–N08，不能从隔离测试宣称正式产品发布就绪。

复测（共享提交需在本地 Git 对象库可读；AAR 和 CLI 同上）：

```sh
NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" \
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \
NSH_SERIAL=emulator-5598 sh tools/nsh-android-host-test.sh
```

尚未验证：Mac 与 Android 配对接力、真实 Android 手机、真实录放与系统权限、后台/锁屏回归、真实模型、个人应用 N01–N08。测试仅以反射把独立测试 Engine 装入真实 Activity，尚未通过登录界面建立身份；输出回读的是受控私有存档，不是用户目录。当前 NSH 页面未提供图片预览数据，避免在未建立对应授权时读取图片。

## cebf314 只读共享输入及补测

后续隔离 APK 使用共享提交 `cebf314a29a046bc3defa9d77bed46cb78db90ba`（包含 `71bfd0b` 的一次性另存接口）及 NSH 0.11.1；Android 不把 Mac 文件路径、设备号或 inode 当作 Android 目录授权，`export.copy` 和 `AlbumGuard.copy` 仍拒绝。旧 MediaStore 相册另存继续在执行前拒绝。页面“另存副本”只对 `Desk.Card.taskKind` 明确为清单的任务显示；通过 Android 模拟器对照相册/清单标题互换及未知类型，显示结果按类型而非文案。旧共享版本缺少字段时安全隐藏。

在独立 Android 15 模拟器实际点击清单与本人记录的确认弹窗：取消均新增 0 条，确认均新增 1 条，并逐字节回读一致；清单的已有同名副本重复执行不新增且不改写。原测试哨兵内容与包含 pending 的记录计数不受相册旧回调、撤权或失效会话影响。测试生成的 MediaStore 内容在测试后删除，不涉及真实手机或用户目录。

同一次模拟器测试分别执行两种接力。两份 Engine 在模拟器进程内以测试消息传输时，断开后重连、重复交接消息，原端写入 0 次、目标端写入 1 次；目标产物首图字节匹配第二张测试图片，指定暂停时并行清单继续推进。另运行独立 Mac JVM Engine 测试进程及模拟器端 Engine，通过专用 loopback 端口 42785 和 ADB reverse 配对、交接、断线重连；Mac JVM 原端记录写入 0 次，Android 模拟器目标写入 1 次并回读第二张图片字节。该 JVM 测试进程不是 Mac 原生客户端；仍未验证两个真实设备或 Mac 原生 NSH 界面。测试不使用或修改 42616。

复测命令与上节相同；当前脚本固定读取 `cebf314`，在开始前检查独立模拟器、AAR 摘要和测试端口，结束后关闭测试进程、移除该次 ADB reverse、卸载独立包。初始化身份由仪器测试注入，尚未覆盖实际登录界面和 Android 真机。

## 原签名分账样例的 Android 模拟器实测

独立 Android 15 API 35 arm64 模拟器、测试包 `local.pawko.nshsplit`，官方 NSH 0.11.1 release AAR，独立测试信任库。来自制包者独立消息的 SHA-256 与本机计算逐项一致：build 1 `8ad6c2945879189efc15970ac1f170b99175db250c288ef64ecc5f7bab63be51`，build 2 `909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7`，测试根 `8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1`。两个原 `.nshpkg` 由 `NshTrust.openPackage` 验签并直接交给 `NshView.runPackage`，没有重签或根据源码重建。构建、安装及第一个 host-call 均未连接桌面服务；测试 APK 清单无任何权限，未注册宿主调用，授权上限 `{}`，禁用图片磁盘缓存，并设置 16 MB 内存、512 KB 栈、1000 ms 加载、100 ms 调用、1000 节点上限。限额本身是否有效触发未测试。

| 模拟器操作 | 实际显示金额（元，成人 A / 成人 B / 儿童） | 总额 |
| --- | --- | --- |
| build 1 首帧 | 100 / 100 / 100 | 300 |
| 拖动成人 A | 200 / 50 / 50 | 300 |
| 拖动成人 B | 133.34 / 133.33 / 33.33 | 300 |
| 拖动儿童 | 100 / 100 / 100 | 300 |
| 点击 Reset half shares | 120 / 120 / 60 | 300 |
| 点击 Add ten | 124 / 124 / 62 | 310 |
| 加载原 build 2 并确认页面标识为 revision 2 | 124 / 124 / 62 | 310 |
| force-stop 测试应用并重新启动进程、重新验签 build 2 | 124 / 124 / 62 | 310 |

上述是 Android 原生触摸事件与无障碍树的观察，保留范围是该测试应用私有 `split-storage` 目录中的数据；重启进程有效，脚本结束卸载测试包会删除该存储。没有连接实际个人应用账户、Mac 服务或同步设备，未验证跨账户缓存隔离、正式信任库和手机真机。页面、计算和保存为人工编写；仅 Reset half shares 控件由本地模型生成，不能视为整个个人应用由模型生成。一次复测中 build 1 验签 5 ms、首帧 297 ms；build 2 验签 6 ms、首帧 57 ms；进程重启后验签 0 ms、首帧 320 ms，均为该次模拟器测量，不含生成或构建时间。早期两次拖动失败因将无障碍控件的拇指边界误认为整条轨道，修正为从拇指中心拖动后通过。

复测需要同一独立交接目录中的原包和测试根，脚本在加载前强制核对上述摘要：

```sh
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \\
NSH_SPLIT=/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction \\
NSH_SERIAL=emulator-5598 sh tools/nsh-android-split-test.sh
```

这是固定样例与模拟器证据，不代表 N01–N08 已通过；真实模型现场生成、真正的个人应用持久化与跨端启用、撤权、回退、真实音频和 Android 真机仍待独立验收。

## 同一测试宿主的身份切换与反向接力

`nsh-android-split-test.sh` 在同一个 `local.pawko.nshsplit` 安装和同一测试进程中，由测试宿主分配两套独立 trust/store 目录。A 保存 310 元、124/124/62；切到 B 首次打开仍是 300 元、120/120/60，B 保存 320 元、128/128/64。随后各自切回并重开，A 和 B 分别保持各自金额；销毁旧视图后其 `send` 返回 false。这是测试宿主控制的身份与存储映射，未覆盖正式 Pawko 登录、系统级账号和所有缓存；图片磁盘缓存被禁用。样例未调用宿主接口，不能据此证明个人应用在途宿主调用会因撤权而失败。权限上限和资源限额已设定，但网络、文件、进程及限额触发的对抗测试未执行。

相册页面在派发意图前后增加会话存活检查，Engine 持锁时重查页面、身份和任务；响应与关闭也串行化。隔离测试使旧页面回调等待 Engine 锁，关闭视图后释放锁，旧调用返回拒绝且封面仍为第一张；这项是相册回调，不替代个人应用回调验收。

独立网络接力测试追加反向：Android 模拟器 Engine 为原端，暂停并选第二张后交给 Mac JVM Engine 测试进程；Android 原端写入 0 次，Mac 测试目标写入 1 次，提取目标 HTML 中第二张 PNG 的摘要与 Android 输入匹配。测试也保留 Mac JVM 到 Android 的正向断线重连、目标写入 1 次和原端 0 次。二者均为合成数据和 JVM 测试端，不是 Mac 原生应用、两个物理设备或真实用户账户。复测仍使用上节 `tools/nsh-android-host-test.sh` 和 `tools/nsh-android-split-test.sh`。

## 个人应用在途宿主请求撤权探针

在同一独立 Android 15 模拟器新建测试包 `local.pawko.nshpersonal`，加载手写的最小 NSH TSX 测试模块。该模块通过真实 `host.call("fixture.write")` 发请求；宿主只注册这一方法，显式上限也只允许它，设置与分账样例相同的资源限额及无图片磁盘缓存。测试 APK 清单没有系统权限。测试动作只修改宿主内存中的合成计数器，测试身份和设备由宿主指定，页面没有授权入口。共享 Rust `Policy` 来自只读 `cebf314`，JNI 在提交前按用户、设备、动作与 permit 调用 `Policy::current`，宿主同锁串行化复核及计数器修改。

真实 NSH host 调用中：A 获授权执行一次，计数 1；第二次调用已到宿主但实际执行前暂停，撤权后放行，旧请求未执行，计数仍为 1；撤权后的新请求被拒；重新授权后旧 permit 仍被拒，新的请求执行一次，A 计数为 2。随后在另一个 A 请求到达后切换为 B 并销毁旧视图：该旧请求未执行，A 仍为 2、B 为 0；B 默认未授权的新请求被拒，明确授权后新请求执行一次，B 为 1。不同用户、设备和动作的复核均拒绝，旧视图 `send` 返回 false。此项分别证明隔离宿主拒绝、共享 Rust scoped permit 复核和视图销毁后的现象；不代表正式 Pawko 登录、正式个人应用接入、OS 系统权限或独立第三方原生组件已验收。

首次测试用屏幕坐标点击未触发最小模块按钮，报告 `host call not received`；改为对该按钮执行 Android 无障碍点击动作后，逐次确认 host handler 实际接收并完成上述测试。用户数据不参与。复测：

```sh
NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" \\
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \\
NSH_SERIAL=emulator-5598 sh tools/nsh-android-personal-policy-test.sh
```

后续 Rust 测试脚本直接调用 `~/.cargo/bin/cargo`，清空本进程的 Rust wrapper 设置并禁用增量，target 仅位于本工作区 `build/`，不改全局配置或清理共享缓存。原两个分账签名包与测试根未修改。

## Mac 原生客户端双向联测准备及窗口阻塞

从 `f8febf79a44d3cc5477d777831296f786adbe1df` 导出独立构建快照；官方 NSH 源码为干净的 `9b9260cd8ce04e797729e424c6188f79715bce85`，官方 CLI 发布包已按上文摘要校验。Mac AppView 与独立 `Pawko.app` 构建、签名验证通过，包标识 `local.pawko.nshcrosstest`；数据目录和 Cargo 缓存/target 均在本工作区 `build/`，模型端口显式设为 0。使用独立 Cargo 和 Rust 编译进程，未启用 mbx。

启动前 42615 无监听；在专用模拟器安装独立测试 APK、建立仅供测试的 42615 loopback reverse，并启动独立 Mac 测试进程。计算机使用清单可见测试包正在运行，但按该包标识及应用完整路径读取原生窗口均返回 `cgWindowNotFound`；因此未能执行登录、配对、授权和原生客户端双向接力，未尝试更改系统权限或通过其他方式冒充 UI。测试后只关闭本次启动的进程、移除本次 reverse 并卸载独立测试包，42615 未再监听。原生 Mac 客户端到 Android 模拟器的双向接力及双端真机仍未验收；上文 Mac JVM 测试不能替代。

## 无网络权限的版本重开与防回退

在没有网络权限、没有连接桌面服务的同一隔离测试应用中，先用原 build 1、build 2 签名包完成升级并保存 310 元的输入；保留同一 NshTrust 信任记录，随后尝试打开 build 1，实际拒绝原因是 build 1 低于此前接受的 build 2。拒绝后重新验签打开 build 2，输入仍为 124/124/62；force-stop 测试进程后，在重新加载 build 2 之前先尝试 build 1，仍被拒，随后 build 2 与原输入可正常重开。没有删除或重置信任记录。

包是预置在测试 APK 内的原始文件，本项不证明已下载模块缓存、构建端断线后的本地改名、待构建草稿、重连唯一启用或正式个人应用的恢复机制；测试中也没有更改模拟器网络设置。

Mac 同事提供 `6cee720e76a11b408ec0b855a3cc8a6bf795063e` 的窗口就绪检查后，按其针对自身 PID 的方法重试，未改变系统权限。第二次直接启动测试 jpackage 时确认 42615 未监听、模型端口为 0；启动后约 34.37 秒，计算机使用工具按唯一测试包标识仍返回 `cgWindowNotFound`。该 PID 在约 158.25 秒的操作系统窗口元数据中有 layer 0、onscreen=true、990×795 主窗及两个不可见内部窗口，但随后计算机使用工具仍无法定位；针对该 PID 和主窗的另一原生观察工具因无法取得稳定进程启动时间而拒绝观察。由此只能确认操作系统报告存在可见主窗，尚无法读取登录控件或验证登录，不能把它计为 Mac 原生客户端联测。没有读取其他窗口内容。

## Android 测试导入的私有缓存与离线参数

本次在同一独立 Android 15 API 35 arm64 模拟器中构建 `local.pawko.nshsplit` 测试宿主；它没有任何 Android 权限，APK 清单中没有预置 `.nshpkg` 文件。测试通过 ADB instrumentation 将前述已独立核对摘要的原始 build 2 测试包字节注入宿主，不是下载，也不经过桌面构建服务。宿主先写入应用私有临时候选文件，用官方 NSH 0.11.1 `NshTrust.openPackage` 和独立测试根验签，确认 build 2 后原子移到应用私有 `files/imported-module/verified.nshpkg`，缓存字节的 SHA-256 仍为 `909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7`。这是测试宿主的导入验证，不代表正式 Pawko 已实现个人应用安装。

测试直接从私有缓存重新验签并打开原包，将页面本来支持的成人 A 权重拖动作为本地参数配置：原显示为 120/120/60 元，调整后为 218.18/54.55/27.27 元，总额仍为 300 元。force-stop 后不再提供模块包，只重新提供相同的公开测试根；两次新进程均从私有缓存验签、打开并恢复 218.18/54.55/27.27。信任目录和缓存均未清除；测试包仍留在该独立模拟器，以保留信任和缓存证据。本项验证本地配置与重复打开，不是改名，也不是构建请求或激活去重。

共享提交 `356559679f5ccc4bcad9f7fc8606b98854ce5449` 的离线草稿与 `resume` 实现在 Python/SQLite，当前 Android 宿主没有可调用该共享实现的接口，模拟器也未发现 Python 解释器。为避免另写一套生成、签名或启用框架，本次没有声称新增 TSX 的待构建草稿、恢复后唯一启用或手机独立生成/构建通过；这些仍需 Android 共用接口及真实构建端后复测。未进行真实下载、跨端同步或真机测试。

复测命令如下：脚本要求该独立测试包尚未安装，避免覆盖或清除已有信任；成功后故意保留测试包与其数据，重复执行需要另备全新的隔离模拟器，而不是清除当前信任记录。

```sh
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \\
NSH_SPLIT=/tmp/pawko-nsh-v08-exchange.2P0kbKov/split-interaction \\
NSH_SERIAL=emulator-5598 sh tools/nsh-android-offline-import-test.sh
```
