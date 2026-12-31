# N01／N02 Android 旅行分账签名页

事项 99，Android 基线 `eb77820a458d`。对照事项 77 e1279 归档的 PRD v0.9 第 21 章。N01 要求从主对话创建并在两端打开，分别记录生成、构建、验签和加载。N02 要求手填总额 300 元、车费零、应用儿童半份建议得 120／120／60 元，拖动后守恒，改版和重开保留输入。设备范围为原专属 Android 15 API 35 arm64 只读 AVD，临时 APK `com.example.pawkosplitrusttravel`。

此前 [N08 Equal weights](ANDROID_N08_MODEL_EQUAL.md) 使用另一对原签名模块验证升级和均分滑杆，[签名五轮](ANDROID_SIGNED_AVD_FIVE.md) 记录离线、过期拒绝、新签成功、在途更新和撤权。两者与本轮旅行分账分别统计。

## 来源与验签

个人工作区固定 `1c7e129fe64752220a0205d02c6e4a30261571b9` 的 `personal/evidence/task-9db13283055d/RESULTS.md` 记录真实模型的两次结构输出。只读 Git 对象 `6a87eae56ce4996c3bf22d82186f81567d4ade77` 的交接脚本重新校验原输出，经原受限生成器重建 TSX／JS。模型给出成员、权重和布局，控件及回调由生成器实现，金额和持久化由 Rust 执行。交接不启动模型。本次使用同源码新签的版本/build 1 和 2、同一新发行证书和测试根。源码、能力、签名时间、证书窗口、包文件及 APK 摘要见[脱敏轨迹](ANDROID_N01_N02_SIGNED.trace.txt)。

两版能力相同，仅有 `pawko.split.open` 和 `pawko.split.update`；联网、文件、进程等能力为空。官方 NSH CLI 独立验签，检查本轮公开根。CLI 显示的是包内身份摘要，清单另记整个文件的 SHA-256。安装前取宿主及 AVD 当前时间，Rust 通过个人信任库在候选预览、恢复、版本打开及启动时再验签和检查有效期。Android 安装的是固定测试宿主 APK，内嵌两份候选 `.nshpkg`。宿主由已验签包建立 `Bundle::from_package`，并校验签名内 JS 的摘要。包内字节码对应其他运行时，本轮 Android AppView 执行签名内的已验源码。外层测试 UI 随 APK 编译，内层页面运行本次两版签名材料。

## 离线复跑

在 Android 工作区根目录，使用本地 Git 对象库、已有 NSH 0.11.1（`9b9260c`）、离线 Cargo 缓存、已固定的合成输入和已有容器镜像。按[专属 AVD 启动说明](ANDROID_P06_RESTART.md)核对实例归属、只读／禁快照及端口占用。下面在私有 Git 副本提取交接脚本，所用对象仅来自本仓库。

```sh
work=$(mktemp -d /private/tmp/pawko-n01n02-android.XXXXXXXX)
pin=6a87eae56ce4996c3bf22d82186f81567d4ade77
handoff=personal/evidence/task-7584ee6e8fef
objects=$(git rev-parse --path-format=absolute --git-common-dir)/objects
git init -q "$work/repo"
printf '%s\n' "$objects" > "$work/repo/.git/objects/info/alternates"
git archive "$pin" "$handoff" | tar -xf - -C "$work/repo"
PAWKO_CARGO_HOME="$PWD/build/pawko-native-929-cargo" \
  bash "$work/repo/$handoff/run.sh" "$work/public"
(cd "$work/public" && shasum -a 256 -c SHA256SUMS)
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
```

脚本检查专属 AVD 的名称、工作区路径、API、ABI、只读启动标记及空测试包，退出回收该轮安装和脚本临时目录。交接材料必须在本轮证书窗口内使用。另一轮用交接入口生成新根及新签名，且重新记摘要。只回收自己创建的 `work` 和专属实例。

## 首次失败

前两次 APK 安装和双包官方验签通过，内层 AppView 的 Rust 工厂失败，窗口等待超时。第二次的定向进程日志定位到 `conversation build authority unavailable`。固定个人层将受保护的对话任务与独立预建候选分开，旧 Android 入口将对话请求传给普通预览被正确拒绝。最终使用个人侧已有的独立预建候选约定验证签名页。首次激活按个人固定夹具在无草稿的安装中建立待处理请求，v2 由现有独立候选接口单独预览及批准。预览、批准、启动健康和时效检查仍经原 Rust 守卫。


第三次初版已挂载，驱动的 APK 路径匹配漏了包名中的点。第四次通过键盘输入、进程切换和新版布局核对，当按钮及其子文本有同名标签时，驱动拒绝对不唯一的匹配点按。改为用按钮的独立无障碍描述定位。第五次完整通过，双向拖动后刚好回到 10／10／5。最终轮用非默认的末次比例核对重开。

## 构建、进程与 APK

两版源文件复建和签包使用禁外网的离线构建与缓存。签包宿主的 `rust-objcopy` 因缺 `libLLVM.dylib` 未剥离调试信息，签包进程、文件摘要和官方验签仍通过。Android 使用 Rust 1.99.1、NDK 27.1.12297006、NSH SDK 0.11.1 和 Android build-tools 35.0.0，目标 ABI 为 arm64-v8a。Cargo、链接器、NSH、Android 平台打包和 ADB 驱动均在本轮进程采样范围内。

Java 只用在官方 NSH Android SDK 启动层及 D8 和签名工具，Android 侧的 JNI 来自对应的官方 NSH Android 集成。自写业务与宿主验证皆为 Rust，界面为 NSH。APK 的 DEX 来自校验过的官方 AAR，执行物清单只含 `classes.dex` 和 `lib/arm64-v8a/libnsh.so`；逐字节与打包输入比对，通过 APK v2/v3 签名检查，应用权限请求为零。原生库动态依赖为 Android 系统库。签名根、证书时间和两个包文件与 APK 签名各自独立记录；隔离包的占位 ID 警告保留。

## 最终实窗

一次安装、四个 PID，宿主 APK 文件 SHA-256 全程一致。每次打开均通过当前 AppView 布局、帧与 PixelCopy 的健康检查。驱动用 Android `input` 系统点击、文字输入及滑动，逐项核对实际 UI 层级和同一 PID 的 Rust 回执。SQLite 的排他宿主在写后经既有接口回读草稿；隔离库触发器独立统计增、改、删，重开时同时核对回读值与计数。显示顺序独立于稳定的输入 ID 顺序 `adult1/adult2/child`。

| 阶段 | UI 与 Rust 回读 | 累计草稿写入 |
| --- | --- | ---: |
| v1 首开后系统键入 | 首屏默认值产生零写入。实际把总额键入 275、再键入 300；车费先键入 1 再键入 0，最终均分各 100 元。每个编辑回执的三份金额加车费等于对应总额 | 8 |
| 待处理重开、预览及批准 | 无候选时保持 v1；随后显式预览本轮签名 v2 并在隔离宿主批准，候选 1、激活 1，重复激活返回 false | 8 |
| v2 首开 | 儿童卡片移到两位成人前，仍为 300 元和零车费，各 100 元 | 8 |
| 点应用新版比例 | 权重 10／10／5，显示 120／120／60 元 | 9 |
| 儿童滑杆两次系统拖动 | 两次手势分别产生两次和一次成功更新。页面逐次与末回执一致，各回执总和均为 300 元。最终权重 10／10／6，金额 115.39／115.38／69.23 元 | 12 |
| 强停和换 PID 重开 | 300 元、零车费、儿童在前及非默认的 10／10／6 均保留。仅 `open`，无 `update` 回执和新增草稿写入 | 12 |

运行退出 0，测试宿主、设备端 UI 临时目录和本轮自建 AVD 进程已回收。保留固定输入、已有缓存和 AVD 数据。模拟批准和预建签名候选仅覆盖 Android 签名加载及持久化环节。N01 的手机主对话生成、受保护构建交付、两端同步打开、正式包与真机仍未验。
