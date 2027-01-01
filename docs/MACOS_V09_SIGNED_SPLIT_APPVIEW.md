## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `a2d9e22c6aac72846891dc047b7eafc4447bd767`（2026-12-29 10:09:55 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# 隔离签名分账页的 Mac AppView 对照

本记录只针对测试构建，正式动态加载和个人输入跨端传输仍关闭。测试按 `c0d0609ef890afa8d994de798999c9b72d0ab82e` 的受控安装和 `600effc` 同版 `ExclusiveHost`、`begin_start`、`finish_start`、`page::dispatch_json` 建立独立合成用户和测试批准；不自动批准真实安装。每个进程最多创建一个受控视图，每次新建独立测试包、沙箱容器和安装；不执行跨版本升级，也不把旧票据换成新票据。共享层 `1f9d745` 已发现旧票据跨版本仍可能读写，因此跨版本数据交付和旧视图的升级后安全性未测、未放行。

## 固定旧受控页

受控包、公开根、验签提取 JS 和构建 JS 分别核对交接 SHA-256；官方 NSH 0.11.1 离线 CLI 验签报告 `com.example.pawko.planexperiment` 1.0.0 build 1 有效。运行期间 Rust 重新验证原包、安装绑定及能力，与测试包内对应的构建 JS 作字节和 SHA 对照，篡改包和错误摘要均拒绝，再把验证后提取的原始 source 交给 `Bundle::source`。这不是 AppView 直接加载 `.nshpkg`，测试包所用的根和批准也不代表生产授权。旧交接材料的测试截止为 2026-12-29 10:01:29 北京时间，首次 AppView 验证在截止前完成。截止后离线 CLI 仍报告签名有效；核对官方实现发现它检查包签名时刻是否在证书窗口内，不检查测试要求的当前时刻截止，因此不能单凭 CLI 作时限判断。一次已过期复测进入了隔离编译但尚未加载页面，发现后只停止了本任务构建并保留日志；脚本现于构建前和运行前检查固定截止，Rust 在创建视图前再检查；脚本的过期拒绝已实测，Rust 分支尚未在到期后单独实测，使用的是本机时钟而非独立可信时间。随后使用固定 JS、官方测试签名程序和内存中的独立新根重新签发，在全新安装重新验签并通过同一 AppView 测试；新包 SHA-256 为 `6a87c58f638a96431388176815a71990ebc42883d32624f11d3a5bc051279128`，新公开根为 `f52b901bdfad72097d6a566de876e14eae559f953a13965b992f9a255d85e14f`，提取 JS 仍为 `ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa`。重新签发不覆盖旧材料和信任记录，密钥仅在签名进程内存；脚本记录其保守的测试截止并在截止后拒绝。

隔离 ad hoc 签名包仅含 App Sandbox 和用户选择只读 entitlement；测试没有打开文件选择器或拿到文件授权。启动前同进程验证无网络客户端 entitlement、到本机环回地址的连接被系统以 EPERM/EACCES 拒绝、测试容器外的合成哨兵不能打开、状态放在该测试包独立容器。此对照不证明全部可能的网络路径和任意代码安全，也不将测试身份当成系统用户身份。只向页面开放 `pawko.split.open` 和 `pawko.split.update`，JS 堆栈和视图设置有上限，每次验证页只有一个 AppView。

实际 Mac AppView 通过 Rust HostChannel 收到页面第一次 `open`，Rust `dispatch_json` 的返回为 10000/10000/10000 分，AppKit 控件树显示 `Ready` 和 Alice、Bob、Child 三个 100.00 元；Swift 在读到实际显示状态后，以该次 `begin_start` 的同一会话和 lease 调用 `finish_start(Healthy)`。随后测试驱动操作真实页面滑块，将对应的实际 `update` 回调保留在宿主，撤销写权限后释放该请求；旧回调被拒绝，显式测试恢复只重新授予读取和计算后回读到原始 10/10/10，未写入测试改值。关闭当前 AppView 会在宿主状态锁下失效该视图；尚未证明真实系统权限、真人操作、受保护安装或所有可能的跨进程故障。

首次离线无锁依赖解析因已撤下的 `pin-project-lite` 失败；改用与官方固定源相符的本地消费者锁并离线锁定。首次快照遗漏共用 `policy.rs` 和 `split.rs`，补齐后链接因缺少系统 sqlite3 而失败；另一次 model2 离线构建期间编辑运行中的 shell 脚本，导致下一条命令被截断为 `ffline` 而退出，未启动页面；保留对照并用稳定脚本在新目录重试。上述失败对照保留，修正后才通过。叠加 `sandbox-exec` 到已签名 App Sandbox 的空窗口进程会在启动时以 SIGTRAP 退出；本测试改为检查签名 entitlement 并在 App Sandbox 进程中直接做上述网络和外部读取拒绝断言，不声称双层系统沙箱通过。原生依赖编译时 `rust-objcopy` 缺少 LLVM 动态库并提示未剥离调试信息；早期测试链接还出现最低系统版本警告，设置独立构建的部署版本后该警告不再出现。只在本机系统验证，未证明旧版 macOS 可运行。

## 复测

使用独立的本机 Rust 工具链、只含公开依赖的隔离 Cargo 缓存、官方 NSH 0.11.1 源码及 CLI，并设置 `PAWKO_SIGNED_TEST_ROOT`、`PAWKO_SPLIT_CARGO_HOME`、`NSH_SOURCE`、`NSH_BIN`、`RUST_TOOLCHAIN_BIN`、`PAWKO_SIGNED_MATERIAL` 为对应绝对路径；重新生成独立受控测试根与包时设置 `PAWKO_SPLIT_CASE=fresh-controlled` 并指向旧组中固定摘要的 TSX 和已构建 JS；这不会使用过期的旧签名或旧根。模型两版分别设置 `PAWKO_SPLIT_CASE=model1` 或 `model2` 且使用该组独立材料，截止后需另行生成并交接新根和包。执行 `sh tools/test-mac-signed-split.sh`；固定提交源码通过只读 Git 快照提取，编译离线且禁用 wrapper、增量，测试包独立签名并隔离启动。结果须同时出现 `ISOLATION_PASS`、`SINGLE_VIEW_PASS`、`REAL_OPEN_AND_RENDER_PASS`、`SAME_SESSION_HEALTHY_RECEIPT_PASS`、`REAL_PENDING_REVOKE_PASS` 和 `APPVIEW_CLOSED`。保留失败日志，禁止联网补依赖或回拨时钟。

## 模型两版材料

`1f9d745e990900aab6b920be35963c0be09015eb` 的两包和独立测试根摘要分别为 `41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8`、`c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae`、`2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5`，已独立核对，官方 NSH CLI 在禁 IP 网络环境分别验签有效，身份为 `com.example.chat-split` build 1 和 2，证书至 2026-12-29 10:29:55 北京时间有效。两包仅用于各自独立测试安装；不与旧受控页混根或复用安装。build 1 在新的 Mac 沙箱安装中重新验签并比对提取字节，真实 AppView 显示 Ready 和三人各 100 元，同会话健康回执及真实滑块在途撤权拒绝通过；该安装预置了测试请求输入 10/10/10。build 2 在另一全新独立安装中显示 Ready 和 120/120/60 元，同会话健康回执及实际滑块在途撤权拒绝也通过；该安装为完成测试请求预置 10/10/5，因此不能计作未预置草稿的新装默认验证。其模型生成、手写转译、Headless 三次拖动和升级后 5/6/7 保留等属于原交接证据，不自动成为 Mac AppView 或双端结果。

相册 `1fa23984e73c74c45d36aebc3e9d697c980d3cdb` 的当次 `ReadPermit` 还没有 Mac 宿主调用方；现有旧 C 接口只做内存渲染，不读回文件或实施撤权交付。真实系统授权、真人操作、真实录放和双端真机均未测。

共用 `5dfe8ed` 的持久隔离要求宿主持有同锁、确认旧进程停止、维护受认证的阻断和独立防回滚状态，再分别执行确认、启用及启动；Mac 尚无该接口接线，本次测试内存标记不等于持久故障隔离。共用 `04271ff` 的加密存档、重启接手、组合故障及初始化隔离是共享层夹具和本机子进程证据，不是 Mac 宿主 P04/P10 通过；原生 Mac 尚无相册任务恢复、系统撤权和真实输出接线，真实断网及双端联测未验。
