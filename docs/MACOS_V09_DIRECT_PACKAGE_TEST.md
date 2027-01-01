## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `b119575f2101d32b4ec95644853eb1c372c7a36d`（2026-12-29 10:51:20 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac NSH 原包路径隔离验证

测试宿主使用官方 NSH 0.11.1（源码 `9b9260cd8ce04e797729e424c6188f79715bce85`）和个人应用 `2cc404c27de77d43d5e37f5f142570b38fe910d0`。源材料是现场模型结构经手写转译的合成分账页；原来的测试证书已过期，测试脚本以新的独立临时测试根重签两版，私钥不落盘。仅在本轮测试构建启用，正式动态加载仍关闭。

宿主对同一原包字节先进行个人信任层验签、当前系统时间、应用身份、版本、测试批准能力和安装绑定检查，经 `begin_start` 后再次验签；NSH 引擎与个人信任层的 `nsh-package` 来自不同 Cargo 源，因此引擎使用其自身类型对相同字节再次验签。引擎的 `VerifiedPackage` 传给 `Bundle::from_package`，设置经测试批准的能力后交给实际 `AppView`；测试断言 Bundle 带正确签名包版本。此前的对照使用的是 `Bundle::source`，这里不以提取出的 JS 创建 Bundle；原包不含资源，无法据此推断有资源的原包如何安全装载。

在隔离签名测试包中，两次运行分别确认无法访问包外合成哨兵和网络。升级安装使用预置合成权重 5/6/7：v1 实际首屏 83.33、100、116.67 元，真实 Ready 后同一会话 `finish_start`；停止并移除 v1 后同进程加载 v2，继承相同数值并完成同会话健康回执；v1 旧读写计算票据和排队 HostCall 被拒绝、零写。随后真实 v2 滑块触发一次写入，回读结果与页面一致，为 70.59、105.88、123.53 元。独立新装 v2 没有预置草稿，真实首屏为 120、120、60 元；真实滑块请求到达后、交付 Rust 前在同一锁内撤销合成写权限，旧请求被拒绝，数据库仍无草稿和写入。

篡改新包在加载前拒绝；旧版两包分别先用其独立根检查官方签名，再因证书已过期被个人信任层按当前时间拒绝，均未创建对应视图。测试批准不是系统授权，时间依赖系统时钟，非可信防回滚。两版顺序加载发生于同一测试进程，并非跨进程升级；调用和撤权均为合成测试，未使用真人录放、真机或双端。系统用户授权、受保护安装状态、平台级资源限制及生产加载仍未验证。

复测先准备官方 NSH 源码和二进制、仅含公共依赖的独立离线 Cargo 缓存及固定模型测试材料，再在私有测试目录执行：

```sh
PAWKO_DIRECT_PACKAGE_TEST=1 \
PAWKO_VERSION_TEST_ROOT=/absolute/private/test-root \
PAWKO_SPLIT_CARGO_HOME=/absolute/private/offline-cargo \
PAWKO_VERSION_SOURCE=/absolute/read-only/model-material \
NSH_SOURCE=/absolute/official-nsh-source NSH_BIN=/absolute/official-nsh \
RUST_TOOLCHAIN_BIN=/absolute/native-rustup-bin \
sh tools/test-mac-version-fence.sh
```

脚本检查模型材料固定摘要、NSH 版本和独立根，按包逐次离线验签，成功后检查各个脱敏信号。构建禁用编译包装器和增量并使用独立 target；测试包为沙箱签名且不申请系统权限。脚本的测试输出目录由运行者在核对证据后清理；不要清理其他工作区、旧测试根或系统共享缓存。

2026-12-29 的干净完整重跑退出码为 0，两个测试包均输出 `TAMPER_AND_EXPIRED_REJECTED_BEFORE_LOAD` 与 `ISOLATION_PASS`；升级包输出 `V1_READY_HEALTH_PASS`、`V2_INHERITED_HEALTH_PASS`、`OLD_QUEUED_AND_TICKETS_DENIED_ZERO_WRITES`、`V2_REAL_CONTROL_SINGLE_WRITE_PASS`、`APPVIEW_CLOSED`，新装包输出 `FRESH_NO_DRAFT_BEFORE_OPEN`、`FRESH_NO_DRAFT_DEFAULT_PASS`、`FRESH_HEALTH_PASS`、`INFLIGHT_REVOKED_ZERO_WRITES`。该轮 v1、v2 与测试根 SHA-256 分别为 `2a24925d6f329af0fedf7ec677e3b2069e9a89b1c932a52c480cd69606a87e83`、`4bd9761779bff72fae47f586863261bd969a39513326f79c5baac9bdb3fa3f0e`、`0bbf855963040eda4726d993632ee0e8d0581c263e91503b806cfa33a26d381c`；每轮新生成的根和包摘要不同。首次编译发现两个不同来源的 `nsh-package` 类型不能直接互换，改为对同一字节分别验签后重跑通过。构建中 `rust-objcopy` 因缺少 `libLLVM.dylib` 发出调试信息剥离警告，构建和测试仍成功；首轮续跑有 sandbox extension 签发警告，干净重跑未出现该警告，无法从这些结果推断真实文件选择器授权正常。

本轮测试结束后仅清理本轮私有构建和合成测试数据。四个唯一测试包标识对应的 App Sandbox 容器尝试删除时系统返回操作不允许，可能仍有残留；未修改系统权限，也未清理其他容器或缓存。
