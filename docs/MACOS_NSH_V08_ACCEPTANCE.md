# macOS NSH v0.8 隔离验收记录

本记录区分可信内置相册与动态包。Mac 的相册 TSX 随宿主编译，AppView 只提供 `album.snapshot` 和 `album.intent`；任务、版本、身份和授权来自 Java Engine，写入前由共享 Rust gate 复核。Swift 窗口和菜单栏、侧栏仍是原生宿主；相册以外的页面目前沿用原生回退，不代表全部统一 NSH 界面完成。动态包路径保持关闭。

## 构建及复现

需要 macOS、JDK 17、Swift、Rust、官方 longbridge/nsh v0.11.1 的 `nsh` 二进制和源码（源码 Git HEAD 必须为 `9b9260cd8ce04e797729e424c6188f79715bce85`，检出无改动）。使用官方发布的校验文件核对 CLI 后，在独立副本和隔离 Cargo 缓存执行：

```sh
export NSH_SOURCE=/absolute/path/to/clean-official-nsh-source
export NSH_BIN=/absolute/path/to/verified-nsh
export CARGO_HOME=/absolute/path/to/isolated-cargo-cache
export CARGO_TARGET_DIR=/absolute/path/to/isolated-rust-target
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= CARGO_BUILD_RUSTC_WRAPPER=
# 首次可显式下载锁定的 Rust 依赖；只构建仓库内手写的可信相册页。
cargo fetch --locked --manifest-path shared/album/Cargo.toml
PAWKO_FETCH_RUST_DEPS=1 sh tools/build-nsh-macos.sh
make mac
sh tools/test-nsh-mac.sh
```

脚本使用临时目录、独立标识和独立数据，关闭模型端口；测试夹具仅在测试进程使用。测试将通过自身进程的无障碍动作按下 NSH 页面第二张封面，检查真实 Engine 结果、菜单栏重复确认、一次写入和回读，检查页面完成状态、窄屏、侧栏草稿和模拟语音归属。它不会打开麦克风，也不是人工语音或双端真机测试。正式打包实例可通过 `PAWKO_MAC_DEST`、`PAWKO_MAC_IDENTIFIER`、`PAWKO_MAC_DATA_HOME` 和 `PAWKO_MAC_DISABLE_MODEL=1` 给 `make mac` 传入独立目录和标识，使用自己的测试身份首次创建保险库；不要复用已有身份或现场目录。

双端联测需另行准备隔离的 Mac 与 Android 身份、输入副本及独立网络环境。当前现有配对协议的 Mac 直连监听固定为 42615，没有本项新增的端口覆盖能力；只有确认隔离环境该端口不与现场冲突时，才在设备页点“配对”，输入隔离网络地址并在 Android 按提示核对配对码。相册任务卡保留“交接”，另一端在待接收任务点“接手”并确认素材及写入授权，观察实际任务状态、回执及结果回读；反向使用对应端任务卡。不可把独立 JVM 引擎验证当成此打包界面的双端验证。模型端口默认 42616，测试包关闭模型，且不连接或重启现场服务。

## 结果与边界

| 条目 | 构建 / 隔离模拟 | 真实录放 | 双端实机 |
| --- | --- | --- | --- |
| M01 主窗口和任务 | NSH 相册页面及原生宿主构建；隔离包测封面选择、状态和窄屏。其他页面仍为原生回退。 | 未测 | 未测 |
| M02 菜单栏 | 测第二张封面、重复确认一次实际写入与文件回读。 | 不适用 | 未测 |
| M03 主子会话 | 独立草稿、原话、锁定后恢复及模拟语音归属通过；未证明完整 NSH 对话界面。 | 未测 | 未测 |
| M04 持续语音 | 状态和归属仅有隔离模拟，未验证真实采集与播报。 | 未测 | 未测 |
| M05 打断与任务回执 | 共享任务控制回归为模拟；访谈、地图执行器缺失，不宣称其已停。 | 未测 | 未测 |
| M06 伴随侧栏 | 隔离原生侧栏草稿切换通过；人工切桌面未测。 | 未测 | 未测 |

先前独立 JVM 的跨进程接力测试不是本 AppView 的双端实测。当前测试不证明不同系统版本、尺寸和辅助技术的完整适配，也未调用真实模型。

## 动态包隔离

官方 NSH 0.11.1 CLI 对隔离测试根下 `com.example.pawko.splitfixture` 1.0.0 build 1 和 build 2 的原包验签均返回 valid；原包与测试根 SHA-256 分别为 `8ad6c2945879189efc15970ac1f170b99175db250c288ef64ecc5f7bab63be51`、`909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7`、`8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1`，与独立交接摘要一致。CLI 报告的包内部摘要不同于上述完整文件摘要。

AppView 有逐视图 `Limits` 和宿主能力接口；本内置相册使用显式限制和两项 host 能力。分账原包尚未在正式应用通过受保护安装记录、逐视图撤权和隔离检查，也未加载、展示或操作；金额拖动、重置、升级保留输入和重启恢复均未测。无法证实动态包加载边界时不启用，不使用解包重编替代原包验签运行。两份信任记录同时回退还需要独立可信版本依据。


独立 Mac 命令行信任进程另以 `dda089e` 的 `personal/trust/src/lib.rs` 原样快照（SHA-256 `0a92db5bfa3cb4eef39623df3f301bb681095fe11363d9cc4d242ef0133eec56`）和固定官方 `nsh-package` 源码验证两个原包。测试专用空信任库显式加入公开测试根，批准的能力为无文件读写、无网络地址、无进程执行、无剪贴板、选择器、外链或状态栏；验证升级至 build 2 后重新打开拒绝 build 1，缺少状态文件拒绝打开。这个测试不执行包内代码，信任库也不用于正式应用；它不能证明操作系统沙箱、视图权限实际执行、资源上限、撤权与加载之间的串行边界。复现需在本地取得上述两个原包和测试根，在已准备独立 Cargo 缓存的环境运行：

```sh
export PAWKO_SIGNED_FIXTURES=/absolute/path/to/isolated-split-fixtures
sh tools/test-nsh-trust-mac.sh
```

正式宿主仍未连接受保护安装记录与共享信任接口，因此正式应用内验签、原包加载和运行均未验证。测试中删除的是临时测试信任状态文件，不操作正式信任库。


### 隔离打包宿主执行前决策

测试专用 `trust-audit` 构建把上述共用 trust 接入打包的原生宿主进程，正式构建不编入该预检入口，动态加载保持关闭。隔离信任库先由测试初始化并接受 build 2；打包宿主仅调用 `open_store(Existing)` 和 `verify`，不调用 `accept`、`Bundle::from_package` 或 `AppView::load`。原包 build 2 验签与能力匹配后仍明确返回拒绝执行；错误身份、能力不符、build 1 回退、篡改包、缺失备份均拒绝，前后比较信任状态及模拟输入摘要一致。复现 `sh tools/test-nsh-host-preflight.sh`，环境和固定包目录同上；只启动独立包的原生窗口进程，不启动配对监听。

另用手写内置测试页面创建带独立能力上限的真实 AppView：页面声明两个 host 调用，宿主只授予报告调用；被拒绝调用在页面中返回拒绝，允许的报告调用到达宿主。此验证只覆盖 host 调用权限，不证明文件、网络、进程或系统沙箱。测试 AppView 显式设置 16 MiB JS 堆、2 MiB 栈、1000 节点、10000 操作和 1000 画布操作限额；一次受控大分配尝试未能在超时内报告结果，不能视为内存限额验证通过。真实动态包的逐项权限、资源超限处置和 OS 隔离仍未证明，分账包从未运行；受保护安装记录、撤权与启用的串行化也尚未接入正式宿主。

### 结构化分账原包预检

独立核对完整文件 SHA-256：build 1 `21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8`、build 2 `e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156`、公开测试根 `dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca`，与独立交接值逐项一致。官方 NSH 0.11.1 命令行验证两份原包均有效，应用 ID 为 `com.example.pawko.planexperiment`、版本 1.0.0、build 分别为 1 和 2；声明的文件读写、网络、进程、剪贴板、选择器、外链及状态栏权限均为空或关闭。

独立测试包使用各自的新信任库：在测试 floor 1 下，对 build 1、build 2 原包均通过共享 trust 的签名、身份、版本和能力检查后拒绝执行；在测试 floor 2 下拒绝 build 1 回退、错误身份、能力不符、篡改和缺失备份。每次预检前后，信任状态及模拟输入摘要保持一致；预检本身不接受版本。受控 AppView 使用隔离临时数据目录并关闭磁盘缓存，只执行手写权限探针。测试根未加入正式环境，未解包重编或运行两份原包；结构化计划默认份额、TS 计算、生成部分和改版保存均未在 Mac 宿主执行。

设置上文的独立构建环境和 `PAWKO_SIGNED_FIXTURES` 指向结构化分账测试目录后，以 `PAWKO_TRUST_TEST_KIND=plan sh tools/test-nsh-host-preflight.sh` 复现；省略该变量运行原先的 split 测试，二者使用独立临时信任库。此项不开放正式动态加载。

### 宿主调用版原包预检

独立来源 `1190124d5dda6a93bd1f563bd46f8e6cf3e1b160` 的记录给出 build 1 SHA-256 `09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6`、build 2 `171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb`、测试根 `f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85`；本机计算逐项一致。官方 CLI 验签两版均有效，应用 ID `com.example.pawko.planexperiment`、版本 1.0.0、build 1 和 2；签名声明包含且仅包含 host 调用 `pawko.split.open`、`pawko.split.update`，文件、网络、进程等能力为空或关闭。

使用另一组全新测试信任库及独立临时数据，对原包按 floor 1、floor 2 重复执行隔离打包宿主预检：各版本验签成功后仍拒绝执行，旧版、错误身份/能力、篡改及缺失状态被拒绝，信任状态和模拟输入未变化。设置 `PAWKO_TRUST_TEST_KIND=host-plan` 与对应 `PAWKO_SIGNED_FIXTURES`，运行 `sh tools/test-nsh-host-preflight.sh` 复现。该步骤从未运行原包或其生成内容，不代表已接入 Rust 业务页面或开启正式动态加载。

可信内置受控页面调用同版共享 Rust 分账接口的独立打包宿主回归另见 `MACOS_PERSONAL_HOST_TEST.md`；该结果与原包预检、生成页面运行和正式动态加载分开记录。
