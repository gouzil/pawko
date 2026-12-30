# N06 Android 受保护改版后热吊销

Android 基线 `9d00b51db95c`。复用 `93179d5` 的[受保护改版](ANDROID_N01_UPGRADE_RECOVERY.md)和[运行中停用](ANDROID_N06_HOT_REVOCATION.md)。个人固定 `7f64e0f65e78` 的 `personal/evidence/task-645686726445/RESULTS.md` 提供对应 Headless 对照。Android 两案分别从空安装开始，组内同一 APK 和安装完成首版确认、手填、拖动、模拟独立批准新版、显式启用与两版 NSH 实窗。

临时构建树复用 `ca6ab0fa5c62` 的受保护交接夹具，覆入固定个人提交的三份 Rust 宿主文件及 NSH 停用适配器。模拟批准绑定签名包、对话请求和安装，保留原确认与启动门。当前时效内用原测试签包器签发同源码两版及仅列一个包身份的清单，序号为 2。两个目标分别为已退出的首版、正在显示的第二版。宿主按钮模拟清单交付，签名、清单持久化、实际 Android 窗口、进程退出与真实回调使用实际接口。

只吊销首版的那组在清单生效后从实窗发一次新拖动，核对 v2 一次写入与冷开零补写。吊销当前版的那组先保留真实拖动请求，再交付清单。调用个人宿主原栅栏和 NSH 停用适配器，释放锁后更换为可信停用面。分别验证原在途请求、旧控件位置的新系统手势和测试驱动将实际旧载荷交给原宿主入口的迟到重放。冷开用原保护接口分别尝试 v1、v2 的重开和启动，并核对信任下限、当前记录、激活摘要、Head 和草稿。

仅吊销首版时，冷开走原 v2 启动路径，测试驱动核对本次换 PID 前后的快照。停用案的快照用于检查拒绝前后均未动草稿和当前记录。

## 复跑

按[离线现签](ANDROID_N01_N02_SIGNED.md#离线复跑)取得全新公开交接目录 `$work/public`，按[专属 AVD](ANDROID_P06_RESTART.md#复跑)核对工作区路径、端口、只读启动参数和包缺席。

```sh
set -e
for mode in after-upgrade-base after-upgrade-current off; do
  NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
    NSH_N06_HOT="$mode" NSH_TRAVEL_HANDOFF="$work/public" \
    sh tools/nsh-android-signed-appview-test.sh
done
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N06_PROBE=1 \
  NSH_N06_HOT=after-current NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
```

`off` 和 `after-current` 分别是原正常受保护改版和首版运行中停用回归，证据与改版后双案分列。所有包都是临时调试夹具。正式权限、清单分发、生产入口及真机未验。

## 首败

组合构建首次退出 101，Rust `E0063` 指出原 N06 冷开组件在同时启用受保护首发配置时缺少 `first_context`。隔离构造处补齐空上下文，原 Android 正式入口和个人 Rust 逻辑未改。

## AVD 实窗

仅吊销首版案。首版已保存 300 元、零车费和比例 8／10／10，累计 10 写。第二版经独立模拟批准和显式启用后，开页回读相同金额及比例，儿童卡片前移。显式应用半份得到 120／120／60 元，再拖动儿童后为 10／10／7、111.11／111.11／77.78 元，累计 13 写。

在 v2 的 PID `13061` 接受仅列 v1 的清单。v1 复验显示 `Revoked`，v2 仍为当前可信页。系统拖成人 A 产生一条回执、一笔写入，比例为 9／10／7，金额为 103.85／115.38／80.77 元，合计 300 元。强停换至 PID `13527` 后，v1 仍吊销，v2 同一 APK 健康回读，累计 14 写，零补写。两版各有一次原始激活，当前记录仍为 v2，Head 已发布记录仍为六条。该案退出 0。

吊销当前第二版案。另一套安装同样在 v2 窗口取得 300 元、零车费、10／10／7 和累计 13 写。PID `15241` 保留成人 B 真实拖动发出的 `HostCall`。签名清单只列 v2，接收后原业务面仍在时先核对到旧票被拒。随后同 PID 显示「分账页已停用」，原发送端关闭。交付在途回调报 `page package revoked`，从原控件坐标发起系统新手势没有业务回执，迟到载荷的测试重放同样拒绝。三步新增写入为 0。

强停换至 PID `15870`。v2 的原重开和启动入口都返回 `revoked: package …`，v1 的两次入口均返回 `current attestation mismatch`，安装信任库另对 v1 返回 `Rollback`，接受下限为 2。窗口只显示停用，旧页零新启动、零回调。草稿标题、输入、累计 13 写、两版各一条激活、当前 v2 包和 Head 全目录摘要均保持。该案退出 0。

正常改版回归退出 0，两版各启用一次，末次重开保留 11 写。首版运行中停用回归退出 0，保留吊销前 4 写，换 PID 后新增启动、回调和写入均为 0。这两项只作为原路径回归。

## 构建、签名与 APK

两案在专属只读 Android 15 API 35 arm64 AVD 上使用 `com.example.pawkosplitrustfirst`。固定 NSH SDK 0.11.1（`9b9260c`）、Rust 1.99.1、NDK 27.1.12297006、build-tools 35.0.0。NSH 与 Rust 在离线缓存中构建，采样仅覆盖本轮进程树。Java／JNI 限官方 NSH Android SDK、系统入口、D8 和签名工具。

每案沿用同源码离线现签，官方 CLI 验签并比对签名包文件与 NSH 身份摘要，按宿主和 AVD 实际时钟核对证书窗口。单包 APK v2／v3 验签，核对 APK、DEX、NSH 外层 bundle 和 arm64 原生库摘要。APK 仅含官方 AAR 经 D8 的 DEX 与 NDK 剥离后的原生库代码，原生链接为系统库，权限申请零项。保留现签宿主 `rust-objcopy` 缺 `libLLVM.dylib` 的调试信息剥离告警和测试夹具的构建告警。[脱敏轨迹](ANDROID_N06_UPGRADE_HOT.trace.txt)

确认专包与临时目录已清，再关闭本轮专属实例，保留固定输入、原 AVD 和离线缓存。
