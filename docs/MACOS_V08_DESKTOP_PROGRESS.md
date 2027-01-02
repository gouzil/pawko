## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `228206f29912ed920e6b28f5065a76b39372ab0d`（2026-12-29 14:01:50 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 说明：采用 v07 版本（含“旧版历史对照”抬头）；下方旧宿主命令已停用，现行验收与索引见 [MACOS_V09_NATIVE_TASK_VIEW.md](MACOS_V09_NATIVE_TASK_VIEW.md)。

# macOS 三入口隔离回归

> 旧版历史对照。现行 AppKit、NSH 与 Rust 验收、失败和复测见 [v0.9 三入口 M01–M06 索引](MACOS_V09_NATIVE_TASK_VIEW.md)。下方旧宿主命令已停用。

在独立源副本、构建目录、应用标识和测试身份中，以 NSH 0.11.1 官方源码及 CLI、原生 rustup、独立 Cargo target、关闭 rustc 包装器构建。`tools/test-nsh-mac.sh` 构建测试包并运行真实 AppKit 窗口及内置 NSH 相册控件；关闭模型，使用合成数据，不请求麦克风或屏幕权限，不启动配对。测试包成功后以同一隔离数据新开进程解锁；正式配置另行构建和签名检查，未启动。

本轮修复任务重排后按任务身份保留选中，任务消失时回退首项；登出清空输入不再为下一身份启动草稿保存；主窗口显示与菜单和侧栏相同的语音会话操作，过期的静音或继续意图不反向执行。相册选择、提交和授权仍走既有 Engine 与 Rust gate，正式动态加载关闭。

| 项目 | 构建及隔离验证 | 真人与双端缺口 |
| --- | --- | --- |
| M01 | 正式配置和测试包构建；测试窗口验证首页无输入框、宽窄切换、任务重排、切页、过期页面和任务消失；实际测试包收起后重开。 | 人工布局、辅助技术、不同系统和分辨率未验；非相册界面仍是原生回退，不是完整统一 NSH。 |
| M02 | 测试包由 NSH 选第二张，收起 B，在 A 重复确认，重开 B；实际加密结果回读且只写一次。 | 真人图片和本轮双端真机未测。 |
| M03 | 合成对话拆任务，C 切换主子草稿、检查原话和模拟语音归属；更换隔离身份后无前身份会话，再解锁及另起进程恢复。 | 未测真实语音、双端会话；主对话尚非统一 NSH 页面。 |
| M04 | 仅测试中模拟已开启状态：B 静音后 A 显示继续、C 显示静音，B 结束后 C 控件禁用；纯状态断言拒绝过期按钮意图。 | 未开麦或播放；真实收音、继续、资源释放及其他应用切换未测。 |
| M05 | 既有合成任务和共享控制路径保留；未在本轮重新验证真实声学打断。 | 缺访谈和地图执行器；真实打断、定向暂停及设备回执未测。 |
| M06 | 隔离 AppKit C 按需打开关闭、主子草稿切换通过；未调用屏幕采集。 | 人工并排、焦点、遮挡、多桌面和全屏未测，未修改或核验系统授权。 |

复现时参考 `MACOS_NSH_V08_ACCEPTANCE.md` 的固定源码与 CLI，设置 `NSH_SOURCE`、`NSH_BIN`、独立 `CARGO_HOME` 和 `CARGO_TARGET_DIR`，以原生 rustup 的 cargo/rustc 并清空 `RUSTC_WRAPPER`、`RUSTC_WORKSPACE_WRAPPER`、`CARGO_BUILD_RUSTC_WRAPPER`，在独立检出运行 `sh tools/test-nsh-mac.sh`。同一独立目录执行 `java -Djava.awt.headless=true -cp build/classes:build/resources pawko.DesktopSessionTest` 检查隔离存档和过期语音意图；`make mac` 通过专用 `PAWKO_MAC_DEST`、`PAWKO_MAC_IDENTIFIER`、`PAWKO_MAC_DATA_HOME` 和 `PAWKO_MAC_DISABLE_MODEL=1` 单独构建正式配置。

侧栏保持打开时，用户从侧栏打开主窗口或菜单栏打开 Pawko，会先由侧栏回传当前草稿并让出编辑权，再启用主窗口输入；在主窗口再次打开伴随侧栏可交回侧栏。回调带独立交接序号，过期交接不会重新启用主窗；失效会话的输入不会投到当前会话。隔离打包窗口测试覆盖 C→B→C 子任务草稿及关闭侧栏、身份切换、另起进程恢复；它不代表多进程崩溃或系统强制退出时未持久化的最后输入一定可恢复。

后续补充：切换主对话与子任务时也先等待当前侧栏交回草稿；重复显示已在编辑的侧栏不会用旧快照覆盖它。隔离测试将合成子任务的最后一次编辑与切换请求连续排队，检查最终草稿在切换身份、解锁和新进程中保持；过期或被取消的交接通过序号忽略。

## 内置 NSH 主对话增量

可信内置 NSH 页面展示主对话及任务原话、历史和主子会话切换；输入保留 AppKit 控件以支持原生输入法和焦点，首页不常驻输入。会话列表和历史来自既有 Java 存档，页面意图须同时通过 Rust 快照代次和宿主当前会话检查；编辑权交接、草稿及发送继续复用原有路径。Android 可复用的任务页面与 Rust 意图协议见 `shared/task-ui/README.md`，没有 Android 接入实证。

使用官方 NSH 0.11.1，原生 rustup 1.98.1 和工作区独立 Cargo target，清空三项 Rust 包装器变量，执行 `sh tools/test-nsh-mac.sh`。首轮因旧状态静态库与新宿主静态库工具链不同而链接失败；以同一 rustc 重建 `build/libdesktop_state.a` 后测试包通过。测试驱动实际控件选中相册第二张、A 重复确认一次写入与回读，验证旧页面撤权拒绝、NSH 会话切换、主对话及两个子任务草稿、发送按钮重复触发仅一条、切换隔离身份与新进程解锁恢复；主窗口与侧栏使用合成输入，语音状态仍为模拟。独立新进程恢复的断言检查草稿和原话；中文输入法、键盘焦点、真人录放及双端会话仍未验证。此测试包不证明正式包不含测试入口或个人应用请求队列接入；后者尚未接线，动态加载与个人输入传输仍关闭。

随后使用同一原生工具链和独立应用标识、输出与数据目录构建正式配置；`codesign --verify --deep --strict` 通过，检查正式 `PawkoMain` 未含本轮两个测试选择器，正式 JAR 未含 `DesktopNativeTest` 或 `CooperativeMacTest`，配置未启用 `pawko.testing`。这只是针对所列入口的检查，不代表所有测试代码均已穷举；正式包未启动，中文输入法仍未实测。

`f397c3c` 共享个人应用对话队列的独立源码快照，以隔离 Cargo 缓存和本工作区 target 执行 `cargo test --offline --locked --manifest-path <snapshot>/personal/shared/Cargo.toml conversation_queue_recovers_without_duplicate_or_cross_identity -- --nocapture` 通过。该共享层测试覆盖重复入队、撤权和切身份拒绝、进程重开、防重复领取及失败回调的 `chat_claimed`；其中回调和身份均为测试夹具，不是 Mac 提交控件接线、真实模型、实际批准或平台受保护安装记录的证明。当前 Mac 主对话发送仍走 `Desk.type`，尚无用户明确选择个人应用创建或改版、对应授权和 `ExclusiveHost` 生命周期接线；禁止凭此启用生成、个人输入传输或动态加载。

同一隔离源码和 target 执行宿主 `cargo test --offline --locked --manifest-path build/nsh-host-source/Cargo.toml --features task-list,chat-ui --lib`：3 项通过，覆盖主子会话旧代次与未知身份、任务意图旧代次及相册意图拒绝；这是 Rust 单元测试，不等同跨进程或真人操作。
