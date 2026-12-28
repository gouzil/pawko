# Android 相册断线复核测试准备

本次只更改 `androidTest/nshcross` 和测试控制器，不进入正式 APK。基于 `40bdac93b76855c8d12205d1cea523c19b46de38` 的 Android 测试构建，`reconnect=true` 时在目标相册待复核、第二张和零写断言后保持页面，记录本次任务 term、版本、视图及配对对象；以测试包私有 FIFO `release` 接收本轮 32 位十六进制标识。到期、不同轮、重复或重新检查失败时不点击。释放时重新检查当前设备执行权、同一任务和版本、封面、当前授权与导出能力、连接及唯一可用 NSH 按钮；实际业务提交仍由共享 Engine 和 Rust 再校验。控制器尚未将该模式接入真实联测，不能据此认为完整安全链已验证。

Android 观察先要求已认证 direct Socket、同一配对对象、直连 route、已确认 note 和非零同步时间；旧 Socket 消失、配对仍在、route 离线且 note 明确中断才报告 `ANDROID_LINK_DOWN`。恢复要求不同 Socket、同一配对对象、直连和已确认 note，且同步时间大于基线，才报告 `ANDROID_LINK_RESTORED`。它不操作系统网络；错过瞬时中断信号会超时停止，不将转发规则变化当作断线。状态机的输入是合成对象，尚未证明真实连接断开或恢复。

复测：在指定隔离 AVD 和官方 NSH 0.11.1 AAR、CLI 下运行 `NSH_SERIAL=emulator-5598 NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= sh tools/nsh-android-cross-control-test.sh`，检查 `REVIEW_GATE_SELFTEST_PASS` 和 `CROSS_CONTROL_PASS`；`python3 -B tools/nsh-android-cross-run.py --self-test` 回放错轮、超时、重复、乱序及双端交错。自检覆盖纯逻辑的拒绝和单次调用，不证明跨进程 FIFO 的时序或真实按钮在所有失败情形下不被点击。

等待 Mac 测试构建交接同轮源端零写、真实断开和重新认证后的同步信号及仅针对本轮 Socket 的中断方式。还须将控制器的信号来源、轮次和私有释放流接到实际运行，验证释放前两端零写及异常时无点击，再用全新任务联测；当前未启动新接力，双端断线恢复、真机、个人输入传输均未验证。没有独立执行 ACK 的交接完成摘要不得称为 ACK。
