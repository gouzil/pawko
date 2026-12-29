# Mac P06 交互切换隔离验证

本目录是独立测试宿主，不链接到正式 Pawko。它从共用固定提交 `84db04e3d90fddbb2ae715d55b2df0935d876a00` 使用 `Interaction` 的 `direct` 和 `guided` 内置实现、`StopTicket` 与 `Journal`，在官方 NSH 0.11.1 的测试页面显示切换状态，并使用 AppKit 测试状态栏菜单；身份、授权、收音、播报、停止回执和文本均为合成夹具，不调用麦克风或扬声器。

测试程序通过真实 NSH AppView 的按钮发起切换。Rust 宿主在同一锁内验证原输入、收音与播报票据立即失效；在真实页面上先观察“等待收音与播报停止后生效”，确认模拟收音停止后再观察“等待播报停止后生效”，确认模拟播报停止后才观察到 `guided` 生效，并验证同一停止票据不能重复确认。旧捕获、输入和播报标识在切换后拒绝重用，新标识只允许一次，同时检查同一资源忙时不重复启动。

测试关闭并移除 AppView、收起窗口后，程序依次调用测试 `NSStatusItem` 菜单中的打断、静音和停止动作，核对旧模拟播报不可复播、静音阻止新模拟收音、旧回调被拒、停止可重复且不会重启。菜单动作由测试程序触发，并非人工点击或正式菜单；打断和静音分别表示模拟播报及模拟收音结束，不能证明真实音频设备停止。独立夹具还检查在切换等待期间 `stop` 和 `revoke` 均能取消待激活实现，两种停止分别确认后保持停止；模拟日志结果未知时继续请求被阻断，但无条件停止仍可用。

测试 `Journal` 在本轮私有 0700 目录按完整作用域、事件种类和标识的摘要，以 `create_new` 原子领取并同步文件及目录；它是明文测试夹具，不是受保护生产存储。UI 测试进程在模拟设备停止后退出，新进程使用同一日志验证收音、输入及播报标识不能重复，另一测试作用域仍可独立领取；两个额外合成进程并发领取同一标识，断言恰有一个成功。该过程没有打开真实设备，不能证明系统级独占、真实音频资源释放、可信存储或防回滚。

## 复测

准备官方固定 NSH 源码和 CLI、独立公共离线 Cargo 缓存与私有测试目录：

```sh
PAWKO_INTERACTION_TEST_ROOT=/absolute/private/test-root \
PAWKO_INTERACTION_CARGO_HOME=/absolute/private/offline-cargo \
NSH_SOURCE=/absolute/official-nsh-source NSH_BIN=/absolute/official-nsh \
RUST_TOOLCHAIN_BIN=/absolute/native-rustup-bin \
sh test/mac-interaction/run.sh
```

脚本使用本目录锁文件、原生 Rust、独立 target，禁用编译包装器与增量，测试环境禁止网络及 Java 工具执行，并检查临时包签名和动态库依赖。成功依次输出 `P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS`、`P06_CLOSED_VIEW_SYSTEM_MENU_PASS`、`P06_JOURNAL_REOPEN_DEDUP_PASS` 和 `P06_JOURNAL_TWO_PROCESS_RACE_PASS`；检查结果后只清理本轮私有测试目录。实际系统授权、设备停止、真实录放、正式 NSH 页面与系统菜单接线、可信日志和双端均未验证，正式写入和动态加载仍关闭。

2026-12-29 首轮及固定锁文件后的独立干净重跑均退出码 0，四项信号全部出现。两次运行的 NSH 页面和菜单是测试控件，`rust-objcopy` 因本机缺少 `libLLVM.dylib` 报调试信息剥离警告，但编译、签名和测试均成功；该警告不代表音频能力或系统授权已验证。
