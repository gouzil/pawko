# N01 Android 空安装受保护首发与改版

Android 基线 `f64b8a8b8849`。个人实验接口固定 `ca6ab0fa5c629dfb0adc177b17061932a2bb2070`，对照同对象的 `personal/evidence/task-824e719fbdc2/RESULTS.md`。旧 [travel](ANDROID_N01_N02_SIGNED.md) 首轮对话请求经普通候选入口报 `conversation build authority unavailable`。原 travel 的独立预建候选成功仍单列。

隔离 Android 新入口复用同一对合成对话、个人 Rust 的领用、首装发布、只读回执、显式确认、激活、受保护启动和改版。测试文件 Head 和批准租约取自同一固定个人实验的原适配器，接到 Android 应用私有目录。它模拟可信安装记录和独立批准，尚无平台抗回滚保护。首装初始化由系统触摸触发，落设备自己的空信任库及零号初始化记录，既无当前版本也无任何目标应用接受下限。用于持久化空测试状态的临时初始化签名在本机生成，不参与页面包签名或批准。页面签名包只使用本轮提供的公开测试根作验证。

Android AppView 使用实际已验签的 NSH 包。合成对话在手机侧由独立测试宿主入队、领取和绑定候选。正常分账、草稿读写和启动确认沿用 travel 的 Rust HostChannel、Android 当前 AppView 布局／帧提交及 PixelCopy 检查。应用隔离宿主不会运行生成模型。手机模拟批准来自独立点击，和包一同到达的材料只用于验证源、能力、签名和构建身份，用不到发送端批准状态、数据库、密钥及输入。

## 复跑

从 Android 工作区根目录按[专属只读 AVD 步骤](ANDROID_P06_RESTART.md#复跑)核对实例归属与只读参数。接线验证使用[现有离线重签流程](ANDROID_N01_N02_SIGNED.md#离线复跑)，提供全新 `$work/public`。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
```

首条使用独立 APK ID `com.example.pawkosplitrustfirst`，第二条独立安装旧 travel 包回归。首次接线编译保留 `E0433`，原适配器保留的 `upgrade::receipt` 和 `live` 模块路径并不在 Android 消费端，改为引用同一固定归档生成的模块。个人共用层与 Android 正式入口未改。

现场原包由个人交接提交 `62472a113b832f3505740f452db23b872e1b4e2e` 生成。其 `personal/evidence/task-0b5af6d72603/RESULTS.md` 记录上一轮，复跑产生一套新证书及同轮原包。下面从 Android 工作区的本地对象库提取必要文件到私有副本，使用已有离线缓存和固定构建镜像。

```bash
work=$(mktemp -d /private/tmp/pawko-first-android.XXXXXXXX)
pin=62472a113b832f3505740f452db23b872e1b4e2e
repo="$work/live-source"
mkdir -m 700 "$work/live"
git init -q "$repo"
objects=$(git rev-parse --path-format=absolute --git-common-dir)/objects
printf '%s\n' "$objects" > "$repo/.git/objects/info/alternates"
git archive "$pin" personal/shared/src/experimental_activation.rs \
  personal/evidence/task-824e719fbdc2/{install.rs,wire.py} \
  personal/evidence/task-0b5af6d72603/public.py \
  personal/evidence/task-9db13283055d/{run.sh,wire.py,generate.py,build.sh,live.rs} \
  personal/{offline_real_worker.py,plan_probe.py,compile_chat_plan.py,plan_host_compile.py,plan_compile.py,plan_runtime.ts} \
  | tar -xf - -C "$repo"
PAWKO_CARGO_HOME="$PWD/build/pawko-native-929-cargo" \
  bash "$repo/personal/evidence/task-9db13283055d/run.sh" \
  "$work/live/private-evidence" --protected-first "$work/live/public"
(cd "$work/live/public" && shasum -a 256 -c SHA256SUMS)
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_TRAVEL_HANDOFF="$work/live/public" sh tools/nsh-android-signed-appview-test.sh
```

新清单的两包、版本、能力、根及证书窗口和原六文件 SHA-256 一起核对。官方 CLI 使用当轮公开根验签，Android 取宿主和设备当前时间校验证书窗口。解析新清单时以固定交接参考的 JS 和能力摘要作约束，允许每次现场运行产生不同包、公开根和签名时间。证书过期后重新跑完整发端流程。

## 接线对照与首败

旧离线重签材料的受保护接线通过。尚未批准、已发布批准但未确认和首版启用后尚未打开，三阶段窗口均无内页或分账回执。改版使用同一次安装与同一 APK，首版两次开页及新版两次开页使用不同 PID。输入 300 元和零车费后首版重开保持 8 次写入。改版首开保存原输入，儿童卡提前，显式应用半份得到 120／120／60 元。拖动后守恒，末次重开保持 11 次写入。原 travel 独立候选回归也通过，末次重开保持 12 次写入。两条对照均退出 0。

最早窗口轮发现初始化审计早于原版本表的延迟创建，改用现有受保护版本入口读取空库，再核对零版本。其后普通候选拒绝确实使宿主停用，隔离探针用原恢复和新票复核其他负例，不再把旧宿主的拒绝当成缺批准的证据。首版第一次冷开又被 `startup owner stale` 正确拒绝，分账回调票改用原启动租约对应的对话页和请求。 [脱敏接线轨迹](ANDROID_N01_PROTECTED_FIRST.trace.txt)

## 本机现场签名批次

从个人固定对象导出的脚本在本机运行两次合成对话生成，首版两答一纠错、改版首答通过。权重从已有离线 MiniCPM-o 4.5 Q4_0 缓存读取。原模型进程只使用专属回环端口，NSH 检查与构建在原无网络缓存容器。个人 Rust 隔离宿主两版各启用一次，每版都通过首次开页和换进程健康重开。交接导出对比启用行、原签包和公开副本，确认同一轮的两份整包摘要。

| 版次 | 本机模型 | TSX 转译 | 本机 NSH 检查与构建 | 本机签名与宿主验签 | 本机 Headless 操作／重开 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 47.045 秒 | 56 ms | 403 ms | 11 ms | 1357／51 ms |
| 2 | 23.667 秒 | 57 ms | 250 ms | 11 ms | 705／50 ms |

本轮公用包文件 SHA-256 如下，签发于 UTC 21:40:04 和 21:40:30。2026-12-30 UTC 21:39:04 至 22:40:04 有效，接收端脚本和 Android 当前时钟均在其内。

| 内层版本 | 发端实际启用与交接公开包 SHA-256 |
| --- | --- |
| 1 | `76c3e86a573292ae6b860b949104ad76fbab1f6ac3219a90995c143f8e3db1ef` |
| 2 | `6c6f067210bff723e44951a42be955afeff4aa2a6f26bf1806fcb0e36521d609` |

## Android 现场原包实窗

最终受保护轮只安装一次。APK SHA-256 为 `50ac2b7ed9f28cce9d73697a8f77ddf577ac907e8115e6600242d7520e2f651c`。初始 PID 10264 只有隔离宿主页面。首版 PID 10811、11376 以及新版 PID 11645、11870 的已安装 APK 文件摘要一致。Rust 启动许可返回的内层包与输入字节一致，四次开页中实际采用的整包 SHA-256 分别与上表两行相同。四次均从验签包加载源码，并收到同一内页的健康回执。

| 阶段 | Android 实窗和 Rust 核对 |
| --- | --- |
| 初始与领取 | 手动初始化，Head 0、无目标版本下限、零候选、零启用和启动。对话只领取一次，重复派发为零。普通对话预览拒绝，缺本机批准也拒绝。 |
| 手机模拟首批批准 | 宿主以本机请求和公开签包构造一条独立批准，绑定安装、请求、包、源码及能力摘要。批准被接受但未确认时只有候选，启动和启用均为零。 |
| 确认、启用、首版开页 | 独立只读核对批准回执后显式确认，首版只启用一次。换进程实际加载首版，默认 300 元、零车费、零写入。键入总额、车费后换 PID 重开仍为 300 元、零车费，8 次写入保持。 |
| 同 APK 改版 | 另一次手机模拟批准绑定首版包摘要，只启用新版一次。首次开页保留金额与零车费，儿童卡前移，仍为三等份。显式应用儿童半份得 120／120／60 元。拖动得 111.11／111.11／77.78 元。 |
| 新版换 PID 重开 | 仍为 300 元、零车费、比例 10／10／7，只收到打开回执。草稿累计 11 次写入，启用总数始终为 2。 |

Android 实窗命令从 UTC 21:40:57 至 21:42:46，退出 0。包含系统点击和 UI 树断言的初始化、领取、批准和确认各约 4.5 秒。四次强停后到健康帧及界面核对完成分别为 3103、3060、3144、3096 ms。这些是驱动端观察到的耗时，发端模型、构建和签名另计。

同一批原包又用独立 travel 安装运行预建候选对照，复跑时去掉 `NSH_N01_FIRST=1`，保留 `NSH_TRAVEL_HANDOFF="$work/live/public"`。其独立 APK 摘要为 `06eab029c1fab19831229a25b84b0fc0b21af73e5a9ab783997bdc293a1e18c4`。普通候选升级保持 300 元和零车费，应用半份和拖动守恒，最终重开保持 12 次写入。该轮退出 0。两份 APK 对照采用同一对内层原包，安装与授权状态相互独立。

## 构建审计与未验范围

发端对进程映射、依赖、动态链接、符号和产物的 Java／JVM／JNI 扫描均无命中。Android 离线构建使用 NSH 0.11.1、Build Tools 35.0.0 和 NDK 27.1.12297006。APK 为单签名者 v2/v3，零请求权限，执行内容只含官方 AAR 经 D8 生成的 DEX 和 arm64 Rust 宿主库，逐字节匹配打包输入。动态链接只依赖 Android 系统库。Java 用于官方 SDK、D8 和 APK 签名工具，JNI 来自原 SDK 宿主。轨迹保留独立 APK 签名证书、内层公开根、能力及应用版本摘要。

结束核对两个测试包、设备 UI 临时目录及九次试跑构建目录均已清除。发端进程和专属只读 AVD 已退出，私有源码副本、签包材料和自建日志已清。保留脱敏记录、原 AVD、固定输入和离线缓存。

验证边界是本机现场生成与签名、原包的六文件交接、专属 AVD 端的受保护首发和实际加载。公开目录未包含签名私钥、发端批准、数据库或输入。发送端到接收端的请求绑定由两端固定合成流程与隔离宿主核对。正式主对话界面、跨端身份与平台批准、正式构建交付凭据、平台可信 Head 与抗回滚、手机独立模型生成和真机未验。
