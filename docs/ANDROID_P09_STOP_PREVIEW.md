# P09 Android 停用后的卸载预览

Android 基线 `e2a0bb0b8f32`。参照本仓固定个人对象 `299549fa326c05e486f74fe01ab9c7a25e488a1c` 的 `personal/evidence/task-445a5916e7b0/RESULTS.md`。此前 [普通版卸载重装](ANDROID_P09_RETAINED_ORDINARY.md) 从运行中的应用发起预览，本轮补同一安装先主动停用后预览的路径。

普通分账仍使用 `cf56c9adb10e36307484cfbd1f02e6d6186beaf5` 的共享 Rust 和管理适配器。修复组只把个人提交中目标应用在途计数的补丁应用到临时普通适配器。外层 NSH 管理页从实际回执显示数量和待核对状态，ADB 驱动分别核对系统窗口、SDK 在途计数与 Rust 回执。包、批准、重装和草稿接口沿用原规则。

## 复跑

在 Android 工作区根目录，按[原离线现签步骤](ANDROID_N01_N02_SIGNED.md#离线复跑)提取 `6a87eae56ce4`，生成并校验私有 `$work/public`。组合入口复用 N06 签名夹具，另外为本轮普通首版、第二版及新增 `example.invalid` 联网声明的诊断候选现签。以[专属只读 AVD](ANDROID_P06_RESTART.md#复跑)逐案运行，同一案中保持原 APK 与安装数据。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_P09_RETAINED=ordinary NSH_P09_STOP_PREVIEW=baseline \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_P09_RETAINED=ordinary NSH_P09_STOP_PREVIEW=fixed \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_P09_RETAINED=ordinary NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
```

`baseline` 在记录漏报后预期退出 1。其余入口应退出 0。现签材料仅在本轮证书有效期内使用。

## 首败

首轮组合夹具编译发现旧版冷开构造缺少管理控制器字段，退出 101，未安装。补齐后，300 元、零车费和 9／10／10 的首版草稿保留 9 写。停用回执与 SDK 均确认一条在途调用，卸载预览回执却为 0。实际窗口有数据保留说明，缺少在途提示。驱动在确认卸载前以退出 1 保留此结果。

直接替换整个个人管理适配器会引用普通固定共享层未提供的受保护卸载接口，构建退出 101，未安装。改为仅应用该提交的六行预览计数变更。

## 实窗与计数

系统触摸、键入和拖动经定向 ADB 送入真实 Android NSH 窗口。管理按钮来自隔离宿主。准备一条在途调整时，夹具持有真实拖动产生的 SDK 调用，尚未交给分账处理器。释放在途调用及重放旧载荷是程序驱动，独立批准和业务授权是宿主模拟。

候选验签有效，宿主以 `capability approval mismatch` 在预览阶段拦截新增联网权限，未到达用户选择。候选登记、批准意图、启用、启动和草稿新增均为 0。原版窗口仍显示既有分账值。按既有路径换进程重新打开原签首版后，标题 `Synthetic`、300 元、零车费、9／10／10 和 9 写均保留。

| 阶段 | 修复组窗口与宿主记录 |
| --- | --- |
| 主动停用、预览、取消 | PID `6287`。原注册仍在，业务授权清为 0。SDK 与预览回执均为 1，实窗显示“受影响的在途分账操作 1 项，结果待核对”和本机数据保留说明。取消移除确认按钮，注册、回执和草稿均未变。 |
| 无在途对照、确认卸载 | 同一 PID 交付原调用和迟到回调，均被拒，累计 9 写。第二次预览的 SDK 与回执均为 0，实窗显示“当前没有待核对的在途分账操作”和同样的保留说明。显式确认只注销 1 次，产生卸载回执 2。 |
| 换进程核对 | PID `7087`，同一 APK、SQLite inode `385316`。状态仍为未安装，读回同一卸载回执。换 PID 后零启动、零写入，独立业务授权和重装许可均为 0。 |
| 原包重装 | 缺独立批准时宿主拒绝，注册仍为 0。模拟批准后复验原包，仅恢复一次注册，回执标为已恢复。重复重装沿用回执 2，原启用记录仍为 1，启动仍为 2，业务授权和新增草稿写入均为 0。 |
| 另行授权、拖动、冷开 | 另点授权后才打开原版并回读相同草稿。成人 A 一次拖动得到 8／10／10，85.72、107.14、107.14 元合计 300 元，写入从 9 到 10。PID `7893` 冷开未启动业务页。再次显式授权后只有 `open` 回执，累计 10 写、4 次启动、1 次注销及 1 次恢复注册。 |

修复组于 2026-12-31 00:27:11 UTC 开始，00:30:15 UTC 退出 0。PID `5403 → 6287 → 7087 → 7893` 均使用同一 APK 和 SQLite inode。原包 SHA-256 与卸载回执、恢复注册摘要一致，另行授权开页时夹具重新比较了原包字节。

## 构建与产物

官方 NSH Android SDK 0.11.1（固定源 `9b9260c`）、Android 15 API 35 arm64、NDK 27.1.12297006、build-tools 35.0.0。Rust 离线构建，当前测试根的官方验签通过。修复组证书窗口为 2026-12-31 00:26:20 至 01:27:20 UTC，安装前主机和 AVD 均读到 00:27:45 UTC。原包重装及重复核对分别在 00:29:33、00:29:43 UTC，均处于窗口内。

APK v2／v3 验签通过，无申请权限。唯一 DEX 由官方 AAR 经 D8 产生，唯一原生库为本轮 arm64 `libnsh.so`。这两份可执行内容与打包输入逐字节比较，系统加载器记录上述四个 PID 均加载该库。离线 Rust 依赖树包含官方 SDK 所需 JNI，ELF 依赖为 Android 系统库。采样到的 Java 和 keytool 用于 SDK 打包、DEX 与 APK 签名，无新增 Java。交接签包构建告警为 `rust-objcopy` 缺 `libLLVM.dylib` 未剥离调试信息，签包、验签和摘要检查通过。APK 占位命名告警保留。各案退出状态、签名和摘要见[脱敏轨迹](ANDROID_P09_STOP_PREVIEW.trace.txt)。

原普通保留数据卸载重装回归退出 0。该组继续拒绝未批准请求及另一份有效签名包，原包仅恢复一次注册，拖动从 9 到 10 写，冷开零补写。受保护矩阵已有独立证据，本轮未重跑。

已确认专包、五组主机构建目录和设备 UI 临时目录清除，只读 AVD 的本轮实例已退出。保留原 AVD、缓存、固定输入及既有 JNI 改动。未验正式平台批准、实际联网、系统级卸载、数据清除、提交后丢回执和真机。预览计数覆盖目标应用已绑定的分账调用。
