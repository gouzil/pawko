# Mac 相册任务隔离测试

此目录是测试专用宿主，不链接到正式 Pawko。它从固定共用提交 `9bd581f0a334292bac7debe464d2a833ea847aa9` 提取相册代码，以 `experimental-native-vault` 连接 `AlbumTask`、`NativeVault`、`AlbumRuntime`、`ReadPermit` 和 `deliver_result`；用官方 NSH 0.11.1 的真实 AppView 加载仓库中的可信相册页面，AppKit 测试窗口提供菜单确认入口。两张图片、身份、会话、密钥、授权和撤权全是测试夹具，不能作为系统身份、目录同意、钥匙串或防回滚依据。

测试页面发来的真实封面意图经同一个 Rust `Mutex` 校验任务、视图、版本和作用域，先模拟撤销 `cover.select` 并验证零输出，再重新授权以 `AlbumTask::select_cover` 持久化第二张。测试先用 `original-first` 回答封面，再在待确认时切换到 `date-first`，核对内存与加密任务存档中第二张封面、草稿、进度、待确认状态和授权未丢失。旧 Agent 的 Lease 实际尝试确认及继续渲染均被拒绝且零输出，新 Agent 读取到原有状态；另一条测试线程的三段合成访谈文本以有界同步跨越切换并完整结束。随后切换调度并拒绝旧 Lease，重新预览、核对加密任务存档的封面和渲染内容；等待 NSH 真实控件显示第二张，收起窗口，通过测试用 AppKit 状态栏菜单触发确认两次，第二次由宿主阻断，验证唯一加密输出。原始图像及目录不来自系统选择器，菜单是测试宿主中的实际菜单，不代表正式应用菜单已经接线。

另一个独立安装重复上述动作，在输出写入后、写入回执提交前让自己启动的测试进程正常退出；新进程重开加密存档、模拟新会话和权限，先验证撤销恢复权限及旧 Lease 无权读取，再由 `RuntimeAccess` 与当次 `ReadPermit` 只读核对原操作摘要、检查没有任何恢复写入。随后仅测试模式通过 `deliver_result` 和 `NativeVault::read_result` 核对受保护内容与第二张封面；模拟撤权后拒绝再次交付。它是本机进程退出及合成授权测试，不是系统撤权、断电或跨端故障。

## 复测

准备官方 NSH 固定源码和 CLI、独立的公共离线 Cargo 缓存及私有测试目录，然后执行：

```sh
PAWKO_ALBUM_TEST_ROOT=/absolute/private/test-root \
PAWKO_ALBUM_CARGO_HOME=/absolute/private/offline-cargo \
NSH_SOURCE=/absolute/official-nsh-source NSH_BIN=/absolute/official-nsh \
RUST_TOOLCHAIN_BIN=/absolute/native-rustup-bin \
sh test/mac-album-task/run.sh
```

构建固定使用本目录 `Cargo.lock`、原生 Rust、独立 target，禁用编译包装器和增量；命令通过 macOS `sandbox-exec` 拒绝网络和 Java 工具执行，检查签名和动态库依赖，不申请系统权限。脚本对正常与退出场景均检查 `P03_AGENT_SWITCH_INTERVIEW_PASS`，并依次检查 `NSH_B_SELECT_MENU_A_SINGLE_EXPORT_PASS`、`TEST_PROCESS_EXIT_AFTER_WRITE`、`READPERMIT_RECOVERY_AND_RESULT_PASS`。脚本不会自动删除输出，运行者核对日志后仅清理该次私有目录。

当前正式 Mac 构建仍固定旧版纯内存渲染，未把测试宿主或实验存档接入正式 App。系统身份和素材授权、受保护密钥与独立防回滚、实际相册文件交付、真实设备和双端仍未验证；正式相册写入与动态加载保持关闭。

2026-12-29 在独立私有目录干净构建、签名及全流程运行退出码为 0，三项信号均出现；`otool -L` 未发现 Java/JVM 动态库，网络与 Java 进程执行在测试进程的 sandbox profile 中被拒绝。首次离线构建因一个现有公共缓存缺少 `skrifa 0.50` 停止；将另一份已有公共缓存合入本轮私有缓存后继续，首次适配编译暴露 `AlbumRuntime::new` 返回 `Option` 的类型错误，修正后通过。`rust-objcopy` 因缺少 `libLLVM.dylib` 发出调试符号剥离警告，编译与测试仍成功；第一次续跑出现 sandbox extension 签发警告，干净全流程重跑未出现，不能据此声称真实文件选择权限已验证。

P03 中 Agent 实现为共用核心的两个内置规则实现，切换由隔离测试宿主执行；访谈是独立测试线程和合成文本，并非产品访谈执行器、模型、语音或真人录放。正式应用的 Agent 切换、平台授权、双端接力仍未验证，不能把该结果视为 P03 全项通过。

本轮 P03 干净离线构建与三阶段测试退出码为 0，正常和写后退出两轮均出现 `P03_AGENT_SWITCH_INTERVIEW_PASS`；正常轮另出现 `NSH_B_SELECT_MENU_A_SINGLE_EXPORT_PASS`，退出及重开轮分别出现 `TEST_PROCESS_EXIT_AFTER_WRITE` 和 `READPERMIT_RECOVERY_AND_RESULT_PASS`。编译时 `rust-objcopy` 仍报告缺少 `libLLVM.dylib` 的调试符号剥离警告，最终构建、签名及断言均成功。
