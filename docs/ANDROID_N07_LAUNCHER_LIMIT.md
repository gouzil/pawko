# N07 Android 系统 Launcher 与 NSH 运行限额

Android 基线 `29cd4875c8d8`。`ca7d3c0fc089` 的[原 N07](ANDROID_N07_LIMIT.md)验证超限时外层 NSH 命令并行，[P06](ANDROID_P06_VOICE.md)验证关页后的系统启动器入口。本轮在专属只读 AVD 上将两者组合，Launcher 仍点原 `Interrupt`、`Mute`、`Emergency stop` 静态快捷方式，由未导出的系统 NativeActivity 接收。NSH 的单次 JS 调用预算保持 2,000 ms，`Limit.tsx` 只给原有脉冲加设备时间。

P06 清单的 AppActivity 使用 `noHistory`，切到 Launcher 会结束页面。Launcher 发出的快捷方式 Intent 带清理目标任务的标志。为测同页并行，临时 APK 保留 AppActivity 的历史，将原未导出 NativeActivity 放入独立任务。两者仍在同一进程，快捷方式的目标、处理函数、签名和授权规则沿用原入口。

准备阶段从系统 Launcher 长按并拖出原有的三个快捷方式，固定到只读 AVD 的空闲主屏格。测量从 NSH 页面系统点击触发 JS，首脉冲后按 Home，等同一截屏位置显示已校准的快捷方式，再实际点击。裁片未能确认时，驱动只重读 UI 树定位一次，并按实际时间记录。回页由驱动将原 Activity 置前，检查原 Activity 标识、PID、受控 AppView 和新的存活回调。测量过程不重建页面或进程。

时间统一使用设备 epoch 微秒。JS 起点用 guest 的 `Date.now()`，精度为毫秒。SDK 结束点用同 PID 的 2,000 ms 中断日志。设备日志夹住 Launcher 点击，应用另记 NativeActivity 收件、进入处理锁、合成回执及完成。以 JS 起点加 2,000 ms 与实际异常中较早的时刻判定限额内完成，以实际异常判定明确超时后开始，中间区间的结果单列。最后一条 JS 脉冲可以进一步核对回执后 guest 是否还在执行。单调时刻与清单进度由同一 Rust 探针记录。

## 复跑

按[原专属只读 AVD](ANDROID_P06_RESTART.md#复跑)核对 `pawko_nsh_test` 的路径、端口、只读启动参数及包缺席。

```sh
NSH_SERIAL=emulator-5598 NSH_N07_PROBE=launcher-no-history sh tools/nsh-native-p08-dual.sh window-voice
NSH_SERIAL=emulator-5598 NSH_N07_PROBE=launcher sh tools/nsh-native-p08-dual.sh window-voice
NSH_SERIAL=emulator-5598 NSH_N07_PROBE=1 sh tools/nsh-native-p08-dual.sh window-voice
NSH_SERIAL=emulator-5598 NSH_N07_PROBE=control-regression sh tools/nsh-native-p08-dual.sh window-voice
```

第一条保留原清单作失去页面的失败对照，后续命令各自装卸隔离 APK。第三、四条分别回归原 N07 及 P06 启动器三动作。

## 首败

原清单试验实测 Home 后 AppActivity 被系统结束，guest 在 JS 开始后约 670 ms 销毁。启动器此后仍把打断交给同 PID，但已没有该次 JS 调用，试验按失去页面退出 1。保留原生命周期、触摸、收件与回执证据。

原样复用抽屉时，实时裁片未匹配校准位置，驱动在长按前停止。首次主屏校准的菜单也缺少标签，未进入限额测量。保留历史后首个打断实际收件，但 Launcher 以 `0x1000c000` 在原任务启动 NativeActivity，guest 随之销毁。独立任务后该次 AppActivity 未销毁，驱动却因 `Hist  #0` 的两个空格漏读了历史。只修正该观察条件。

首次固定三个快捷方式后都收到同 PID 的真实点击与合成回执，三次回到原 Activity。Home 转场约 670 ms，原 350 ms 裁片确认窗口在转场结束前用完，转读 UI 树耗时使三次点击均落在 SDK 超时后。这一轮测到的是超时后处理，保留退出码 0 与时间线。

将裁片确认上限改为 950 ms，驱动仍在首次匹配时继续。之后打断在 JS 开始后 822 至 832 ms 点击，889 ms 进入宿主处理，909 ms 返回，guest 此后还有脉冲。该轮先读到回执，随即因 SDK 截断日志尚未出现而退出 1。驱动现于收件后有界等待本次 SDK 截断或 guest 终态，再收集同一时间线，无额外点击。

## 实窗结果

最终一轮从 2026-12-30 23:26:22 UTC 启动至 23:28:44 UTC 退出 0。一次安装中的三格均使用 PID `12281` 和原 AppActivity `19437c5`。三次实际 Launcher 点击、系统入口收件、处理及合成回执都在 JS 启动后 2,000 ms 内，每次处理完毕后仍有 guest 脉冲。SDK 的实际异常日志随后出现，guest 均未正常返回。

下表以各格 JS 入口为零点，单位为毫秒。停到后台一列取原 AppActivity 的 `onStop`，详细时钟和 SDK 截断行见[脱敏轨迹](ANDROID_N07_LAUNCHER_LIMIT.trace.txt)。

| 动作 | 停到后台 | 系统点击 | 收件 | 开始处理 | 合成回执 | 处理完毕 | 清单第 2 步 | 末脉冲 | SDK 截断记录 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 打断 | 742.1 | 848.4–858.3 | 894.9 | 895.0 | 928.2 | 939.3 | 0.8 | 2175.0 | 2198.7 |
| 静音 | 733.0 | 869.7–878.8 | 919.0 | 919.0 | 936.1／953.4 | 967.8 | 1.0 | 2170.0 | 2175.2 |
| 停止 | 723.7 | 844.5–853.6 | 889.4 | 889.4 | 906.2／924.1 | 937.7 | 0.9 | 2100.0 | 2168.2 |

打断只结束原合成播报，收音通道继续。静音和停止均先收到播端回执，再由收端回执完成。回原页读到相应会话状态，并通过新的 guest 回调检查受控页。每格随后显式推进清单至 3/3 并退出受控页。回页前后核对执行记录，原半句草稿保持、无重播或自动发送，原封面二仍待确认，相册任务摘要一致，导出为零。原 N07 正常对照及三格超限回归通过，P06 原启动器的三项独立回归通过。

## 构建与产物

使用已有官方 NSH Android SDK 0.11.1、固定共用提交 `023bf6d`、Android API 35 和 NDK 27.1.12297006。Cargo 与 NSH 构建从本地输入离线运行，产物以合成 guest 和测试外壳合装。每轮 APK 摘要、DEX 和原生库摘要、签名证书摘要、SDK 截断行与进程抽样见[脱敏轨迹](ANDROID_N07_LAUNCHER_LIMIT.trace.txt)。

APK 校验 v2、v3 均通过，安装权限零项。唯一 DEX 与官方 AAR 经 D8 后的字节一致，arm64 `libnsh.so` 与本轮 Rust 构建一致。ELF 只依赖 Android 系统库，进程映射实见 ART 和 `libnsh.so`。JNI 依赖来自官方 `nsh-platform-android`。Java 执行用于官方打包、D8 和签名工具。宿主 `rust-objcopy` 缺 `libLLVM.dylib` 的告警仍在，后续 NDK 剥离、安装和实窗执行通过。

运行结束核对专包已卸载、窗口临时目录和构建目录已清理，只关闭本轮专属只读 AVD 实例并移除本轮私有材料。原 AVD 与固定输入、缓存保留。

回执和清单输入为合成数据。重叠结论适用于本轮独立任务栈的隔离 APK。原清单的 Launcher 切页销毁及超时后的三格对照单列。正式入口、真实录放、权限变更及真机未验。
