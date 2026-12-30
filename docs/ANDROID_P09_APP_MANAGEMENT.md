# P09 Android 受保护应用停用与再启用

Android 基线 `717c17340d72`。受保护改版与回调夹具沿用 [原 Android 改版后运行中吊销](ANDROID_N06_UPGRADE_HOT.md)。个人固定输入为 `15eca78825c745b0ae390bc9236a227ca64041f9` 的 `personal/evidence/task-3c50ec05437d/RESULTS.md`、Rust 宿主及管理适配器。

只在临时构建树提取个人 Rust。Android 可信外层 NSH 管理控件调用固定的 `SelectedApp` 与管理适配器动作，选择范围为安装内已核对的 v2、授权页及改版请求。业务页保留原 NSH HostChannel。独立的管理按钮承载停用与再启用。入参、包摘要、Head 和权限范围由宿主绑定。应用数据留在同一隔离 APK 的私有安装目录。

停用由原事务持久记录并退役业务授予。收到成功回执后摘除两个业务处理器并关闭内页，留存的真实更新按原票与原载荷核对。迟到对照由驱动提交同一载荷走 Rust 守卫。启动仍走原签名、受保护 Head、版本和启动健康检查。独立点击模拟授权并打开时宿主才在当前会话签发新业务票。冷开先核对停用和权限状态，恢复宿主会话沿用原清除旧票和授予的规则。

## 复跑

按[原离线现签步骤](ANDROID_N01_N02_SIGNED.md#离线复跑)准备私有 `$work/public`，使用[专属 AVD](ANDROID_P06_RESTART.md#复跑)的只读 Android 15 arm64 实例。管理与 N06 吊销模式用原 N06 签包器对固定源码另签两版及测试吊销清单。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_P09_MANAGEMENT=1 NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_N06_HOT=after-upgrade-current NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N06_PROBE=1 \
  NSH_N06_HOT=after-current NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
```

## 首败

隔离首轮编译退出 101。Rust 报 `E0603` 和 `E0277`，分别因现有模块可见性过窄和清单摘要取用的函数返回字节数组。此次未装 APK。修正限于隔离接线，原管理动作和权限规则沿用固定个人提交。

第二轮完成停用、重复、回调拒绝、冷开和零授权再启用。随后显式授权的 v2 回读了原草稿，但驱动未等到原有帧与像素健康回执，退出 1。健康监听只在 View 首次 attach 时登记，而管理页的 NSH View 已经 attach。修正测试监听的登记入口，既有同窗口、帧提交和像素条件保持。

第三轮在首版录入时，ADB 读取输入法状态退出 255。驱动中止，未到达本轮管理段。对该状态查询增加一次有界重读，已发出的键入保持单次。

## 实窗结果

最终主案从 2026-12-30 23:46:44 UTC 运行至 23:49:42 UTC，退出 0。一次安装的首版实际键入 300 元和零车费并拖动。独立模拟批准并启用第二版后，实际打开 v2，保留旧输入。点击应用新版比例后拖动儿童，保存比例 10／10／7，草稿累计 13 写。之后 APK 路径及内容摘要在各次换 PID 时均复核一致。

| 实窗与宿主事件 | PID | 状态、回执及持久记录 |
| --- | --- | --- |
| 首次停用及重复点击 | `9664` | 成人 B 的手势产生一条已收到、未派发的 HostCall。点击停用，管理页显示影响范围、保留安装与草稿、在途待核对。两条业务处理器已摘除，真实保留回调和同载荷迟到测试各被拒绝，累计 13 写。重复停用仍为代次 1。 |
| 停用后强停重开 | `10245` | Rust 拒绝启动授权，管理页显示停用。业务页、回执及新增启动均为零，累计启动 3、草稿 13 写。 |
| 显式再启用 | `10245` → `10528` | 宿主复核当前包、原授权页与请求绑定的受保护 Head。保留 v2，解除停用。此次及再次换 PID 后均为零业务授权、零新增启动、零补写。 |
| 模拟授权并打开，然后实际拖动 | `10528` | 独立按钮授予当前会话 6 个业务范围并按原入口启动。实际帧与像素健康通过，只读回原草稿。成人 A 拖动产生一条更新回执，写入从 13 到 14，103.85、115.38、80.77 元合计 300 元。 |
| 再换 PID 重开 | `10776` | 冷开先显示缺授权态，显式模拟授权后只收到一条 open，比例 9／10／7 和草稿 14 写保持。 |
| 当前包吊销后拒绝再启用 | `10776` → `11203` | 实窗再次停用至代次 2，宿主接收并验签序号 2 的吊销清单。再启用报当前包吊销。换 PID 后仍停用，新增业务启动和写入为零，累计启动 5、草稿 14 写。 |

两版激活各一次，原 Head 摘要和当前安装记录始终保持。真实 Android 证据包括控件点击、拖动回调、帧与像素健康、强停及新 PID。批准、新权限授予及清单送达是隔离模拟。迟到测试将真实手势的原载荷重新交给旧票守卫。

三项原路径回归均退出 0。正常受保护改版两版各启用一次，末次冷开维持 11 写。改版后当前包热吊销保留 13 写，旧版运行中包吊销保留 4 写，两者冷开均零新增启动、回调和写入。

## 离线构建及审计

使用固定 NSH Android SDK 0.11.1（`9b9260c`）、API 35、NDK 27.1.12297006 和 build-tools 35.0.0。包内固定源码经本轮 N06 测试签包器现签，宿主和 AVD 在 23:47:17 UTC 均落入本轮测试证书有效区间 2026-12-30 23:45:49 UTC 至 2026-12-31 00:46:49 UTC。官方验证与设备内签名路径均通过。

APK v2／v3 签名通过，权限申请零项，只有一份官方 AAR 经 D8 的 DEX 和一份 NDK 剥离后的 arm64 `libnsh.so`。进程依赖、APK、bundle、DEX、原生库及证书摘要见[脱敏轨迹](ANDROID_P09_APP_MANAGEMENT.trace.txt)。系统加载日志确认测试 PID 加载 APK 内 `libnsh.so`。包为非调试 APK，进程映射未取得。JNI 来自官方 NSH SDK，Java 进程用于打包、D8 和签名工具。保留宿主调试信息剥离缺 `libLLVM.dylib` 的告警，后续 NDK 剥离、APK 安装和实窗执行通过。

测试专包已卸载，自建构建与设备 UI 临时目录已清，只关闭本轮拥有的只读 AVD 实例。固定输入、原 AVD 和缓存保留。

正式管理入口、系统许可、真实数据、其他应用并行、故障启动恢复、卸载及真机未验。
