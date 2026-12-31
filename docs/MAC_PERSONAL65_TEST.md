# Mac 受控页：共享授权故障对照

本地测试构建使用共享 Rust 提交 `65c49a7ecba2a1e3335a2d6fde7d4d6f61588967` 和手写 NSH 0.11.1 页面，不加载生成包；测试数据及两个宿主进程均隔离。正式动态加载仍关闭。

运行 `tools/export-personal65-test-source.sh <不存在的目录>` 导出固定输入，再设置 `PAWKO_PERSONAL_SOURCE=<目录>/personal`、官方 0.11.1 `NSH_SOURCE` 和 `NSH_BIN`、独立 `CARGO_HOME` 与 `CARGO_TARGET_DIR`，以原生 rustup cargo/rustc 且清空 `RUSTC_WRAPPER`、`RUSTC_WORKSPACE_WRAPPER`、`CARGO_BUILD_RUSTC_WRAPPER` 运行 `sh tools/test-nsh-personal65-mac.sh`。脚本校验固定输入哈希，构建隔离测试包并运行实际 AppView 控件。

实测两个合作进程均停写后，成功撤权、身份切换使旧回调被共享授权拒绝，重新授权不复活旧票据；原输入保留。另一组先持久化阻断标记，再通过测试数据库写锁造成撤权事务失败：发起进程退出后，对端恢复写入和旧回调被拒绝，重开也拒绝；独立批准的显式恢复及重新授权后输入保留。测试没有修改原始记录或使用真实数据。

此对照依赖测试主管协调两个合作进程停写；未证明任意其他进程受到约束。标记本身无法落盘时，本对照不能阻止未知进程继续使用旧许可，须由宿主外部独占写入并在错误或状态不明时停写。测试安装和恢复批准只是隔离夹具，不证明系统保护、身份认证或动态包安全。
