# Android 隔离配对输入准备与分账包核验

本记录不是双客户端联测通过记录。Android 使用本工作区 `build/nsh-avd/pawko_nsh_test.avd`、API 35、arm64 模拟器 `emulator-5598`，未使用真机、现场账号或 42616。

## 构建与私有流

2026-12-28 从 `975b2c94c97caa5719efa0db15bac235be7b90cf` 导出独立快照，官方 NSH 源码 HEAD `9b9260cd8ce04e797729e424c6188f79715bce85`、干净状态及 CLI `nsh 0.11.1 (9b9260c)`，官方 CLI 发布压缩包按随包 SHA-256 校验通过。按 `docs/MACOS_CROSS_UI_TEST.md` 以 `PAWKO_TEST_BUILD_ONLY=1` 构建成功；构建过程的 rust-objcopy 无法加载 libLLVM.dylib，产生剥离调试信息警告，但构建返回 0。使用原生 rustup 工具链、空 Rust 包装器变量、本工作区独立 Cargo 和 target。Android 官方 AAR SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`，`NSH_BUILD_ONLY=1 sh tools/nsh-android-host-test.sh` 构建成功，正常客户端在独立模拟器通过界面创建合成身份并进入主界面。

在单独测试标识 `local.pawko.crossprivate` 的可调试 APK 内，用 `run-as` 建立本轮目录和 FIFO，`stat` 分别观察 `700 directory` 和 `600 FIFO`。两条固定命令分别通过 `adb shell run-as ... cat` 和 `cat >` 将随机合成值作为标准流传递，主机内存比较一致，10 秒超时上限内两进程均退出 0；值未放入命令参数、环境或普通文件。测试目录和 FIFO 已由本轮操作移除，两个本轮安装的测试 APK 均已卸载。复测前确认独立模拟器且包未安装；使用上述测试构建的清单副本设置独立包名及 `android:debuggable=true`，安装后 `run-as` 用 `umask 077` 创建独立目录与 FIFO、校验模式，并通过不带终端的标准流用随机内存值测试，最后仅移除本轮目录并卸载本轮包。

这只证明私有流传输，尚未实现或测试从该 FIFO 到真实可见配对输入框、从 Android 确认窗口读取本端校验值、不同值拒绝以及端到端超时退出。不得把流测试计为真实配对：这些步骤完成前禁止传递真实临时码。Mac cross 进程尚未启动，`LOGIN_READY`、`MAIN_READY`、配对、两方向接力、断线和回执均未观察；42615 启动前无监听，也未建立 reverse。正式客户端、模拟器客户端双端联测与真机均未通过验收；既有 Mac 自检不在本轮重跑。

## 新宿主调用版签名分账包

`1190124` 的独立证据与本机计算一致：`host-plan-e51875c/plan-1.nshpkg` SHA-256 `09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6`，`plan-2.nshpkg` `171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb`，`root.pub` `f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85`。官方 `nsh verify` 分别返回 valid，ID `com.example.pawko.planexperiment`、版本 1.0.0、build 1 和 2、最低运行时 0.11.1；头部声明 host 精确为 `pawko.split.open` 和 `pawko.split.update`，其余文件、网络、进程、剪贴板等为空或 false。此检查未在 Android 加载包，未导入正式信任库，也未混用上一组根和数据。

从 `1190124` 只读导出共享 Rust 源码，用隔离 Cargo 和 target 在 `aarch64-linux-android` 目标执行 `cargo build --locked` 返回成功；该库构建不证明 JNI 最终链接、页面调用、系统能力限制或 SQLite 运行。先前空隔离 Cargo 离线构建报 `no matching package named rusqlite found`，随后仅向独立 Cargo 目录获取锁定依赖后构建成功。签名原包到 JNI、Rust 计算与持久化、升级继承、进程重启、切身份、撤权和在途请求仍未实测，旧 `56c030f` 手写 TS 结果不能代替。
