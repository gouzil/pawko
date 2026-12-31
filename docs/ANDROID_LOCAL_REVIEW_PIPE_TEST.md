# Android 独立进程复核放行验证

在专用 Android 15 arm64 模拟器 `pawko_nsh_test`、NSH 0.11.1 官方 AAR、共享相册 Engine `40bdac93b76855c8d12205d1cea523c19b46de38` 下，测试控制器通过 `run-as` 标准输入向隔离测试应用私有 FIFO 传值；目录权限 0700、FIFO 0600。每个场景单独安装测试包并创建合成账户和相册，正常打开 NSH 页面并选第二张，等待窗口内唯一确认控件。没有启动 Mac、配对、网络观察或使用端口 42615、42616。FIFO 测试使用本地任务，因此无需真实配对及在线检查；任务、term、版本、视图、复核状态、封面、执行权、授权、导出能力、按钮定位和最终 Engine/Rust 检查与接力门控共用。

| 场景 | 观察 |
| --- | --- |
| 未放行到超时 | 0 点击、0 写入 |
| 错轮 | 0 点击、0 写入 |
| 写端关闭且无内容 | 0 点击、0 写入 |
| 等待中撤权后放行 | 0 点击、0 写入 |
| 等待中切换焦点后放行 | 0 点击、0 写入 |
| 本轮有效放行 | 唯一真实 NSH 控件点击 1 次，写入 1 次，结果首图回读等于选中的第二张 |

有效场景在同一 FIFO 写入两份放行值，读取端只消费第一行；完成后再次调用同一门控并断言点击和写入仍为 1。这不声称第二次独立 FIFO 写入被读到，也不代表真实连接恢复。撤权和切换由测试进程在等待时执行，测试授权和合成素材仅属于独立安装。

复测：`NSH_SERIAL=emulator-5598 NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh" RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER= sh tools/nsh-android-local-gate-test.sh`，应见六条 `local_gate` 和 `LOCAL_GATE_PROCESS_PASS`。构建使用原生 rustup 绝对路径、独立 target、禁用 wrapper；测试过程仅卸载自己创建的测试包。`python3 -B tools/nsh-android-cross-run.py --self-test` 为独立事件回放。

普通 `tools/android.sh` 编译输入只包含 `core/*.java` 和 `android/*.java`。在独立目录按同样源文件编译 dex 并用 Android build-tools 35.0.0 `dexdump` 检查，未发现 `CrossProbe`、`ReviewGate`、`LinkObservation`；正式 manifest 也没有测试 instrumentation。此项是干净普通源构建的 dex 边界检查，不是已安装或发布包的二进制验收。

尚待交接 Mac 测试入口并接通控制器的双端信号、真实断线和恢复、确认前源端零写与本轮释放，不能以本地测试伪造连接事件。双端断线恢复、真机、正式动态加载和个人输入跨设备传输均未验证。
