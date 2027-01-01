# v07 → main 移植证据（2027-01-02）

## 基线与范围

- 基线：`origin/main` = `51bf51e4849811c5ad19387e94220ad77870f530`。
- 来源：`origin/gouzil/pawko-mac-desktop-v07` = `2ff43d1473473a37264e9c8a76b71224c7e983ce`，仅用 `git show` / `git diff` 只读获取，未 merge / rebase / cherry-pick。
- 分支：`gouzil/pawko-v07-port`。
- 工具链：无 Java 的 PATH（`command -v java javac jar` 均为空）、隔离的 `CARGO_HOME`、`NSH_BIN` / `NSH_SOURCE` 指向 v08 工作区的只读构建产物。

## 移植清单

- 证据文档：v07 在 `09849b529d8a` 之后新增的 25 份 `docs/MACOS_V09_*.md`，以及 v07 版 `docs/MACOS_V08_DESKTOP_PROGRESS.md`。正文逐字保留，每份开头加 `## 来源`（提交、日期、历史快照声明；8 份注明 `28f824f` 之后的更新）。
- Rust 宿主：`mac/nsh-host/desktop_view.rs`、`desktop_chat.rs`、`upgrade_bridge.rs`、`desktop_fixture.rs`、`desktop_chat_fixture.rs`、`services_fixture.rs`、`interaction_fixture.rs`、`album_control_fixture.rs`、`album_entries_fixture.rs`、`upgrade_fixture.rs`、`shared/services-ui/{App.tsx,nsh.json}`、`test/mac-interaction/{App.tsx,nsh.json}`。
- 并集文件：`mac/nsh-host/lib.rs`（保留 main 的 theme / `Appearance` / `confirm_message` / `pawko_nsh_confirm` / `shell_confirm`，加入 v07 的 desktop 模块、`private_view_dir`、`album.choose_photos`、`supports_photo_picker`）、`conversation.rs`（加入 `@` 拆出任务选择与 `private_view_dir`）、`tasks.rs`（`private_view_dir`）、`shared/album-ui/App.tsx`+`nsh.json`（保留 main 样式，加入选图能力）、`shared/conversation-ui/App.tsx`（保留 main 样式，加入拆出任务按钮）、`tools/build-nsh-macos.sh`（保留 main 的 theme/nsh-core/trust 构建，加入 desktop/services/interaction 阶段与测试模式）、`mac/nsh-host/Cargo.lock`（离线生成并集锁文件）。
- 测试与工具：`tools/test-mac-v07-host.sh`、`test/mac-v07-host/{host_test.py,probe.swift}`、`tools/test-mac-native-session.sh`、`test/mac-native-session/{session.rs,fd.rs}`、`test/mac-core-contract/run.sh`；`justfile` 新增 `mac-v07-host-test`、`mac-native-session-test`、`mac-core-contract-test`，未改现有配方名。
- 现版壳最小改动（`mac/Main.swift`）：新增 `pawko_desktop_task_read` / `pawko_desktop_task_invalidate` / `pawko_desktop_chat` 声明；启动时读取任务快照并发出 `desktop-task`，监听 `NSWorkspace.sessionDidResignActiveNotification` 调用 `desktopTaskInvalidate()` 后重读；`desktop-task`、`desktop-invalidate`、`desktop-chat` 命令；测试构建（`PAWKO_TESTING && PAWKO_DESKTOP_TEST`）下的 `test-desktop-*` 钩子；`present` 状态下的任务卡投影到主窗列表/详情与菜单任务视图，其他状态清空，生产环境始终 `locked`，不影响外部卡片协议；相册页 `choose` 回调在壳内以 `nshReply(..., false)` 拒绝，避免未实现系统选图授权时挂起。`shared/conversation-ui/App.tsx` 保持 main 原样未改（`conversation.rs` 保留 `@` 选择并集解析）。

## 现版壳如何调用“可信解锁会话 / 受保护只读任务快照”

- 只读任务快照：壳通过 C ABI `pawko_desktop_task_read(out, capacity)` 读取 JSON（`{"state","generation","tasks":[{"id","term","revision","status","progress","cover","count"}]}`），`present` 时投影到三处共享的任务视图；撤权/锁定/失效时调用 `pawko_desktop_task_invalidate()` 清空策略、任务与已知 scope 并重新读取。生产 `NativeSource` 始终返回 `Locked`，因此现版产品壳只显示锁定态；`PAWKO_DESKTOP_VIEW_TEST` 测试静态库通过 v07 的只读合成 fixture 验证 `present/empty/locked/denied/unavailable` 及锁定、撤权、过期回调、存储不可用等拒绝路径。
- 可信解锁会话：v07 生产路径本身只有拒绝桩（`desktop_chat.rs`：`pawko_desktop_chat` 返回 0，`invalidate` 空操作；注释明确尚无受信任平台登录、密钥托管或独立发布锚点），会话只在 `desktop_chat_fixture.rs` 的 `MockSession`/`Policy` 中存在。移植保留该边界：生产壳调用 `desktop-chat` 一律被拒绝；测试静态库验证同一任务状态、跨进程重开、旧/迟到回调拒绝、撤权、其他用户、锁定、过期、冻结写入与溢出拒绝。真实平台解锁会话仍是未实现缺口（与 v07 相同）。
- 升级桥：`upgrade_bridge.rs` 只在测试静态库构建时追加到 `pawko_album::supervisor`，未暴露给现版壳，也无新增运行测试；属于编译验证通过但未在现版壳运行的部分。

## 丢弃清单

- 旧 AppKit 宿主与入口：`mac/Companion.swift`、`mac/NativeAlbum.swift`、`mac/NativeEntrypoint.swift`、旧 `mac/Main.swift`、`Makefile`、`tools/mac.sh`、`tools/build-mac-native.sh`（任务禁止，且已被现版产品壳取代）。
- 旧界面/旧测试驱动：`test/mac-album-task/*`、`test/mac-interaction/{App.swift,host.rs,run.sh,Cargo.lock,README.md}`（只取 NSH 测试 bundle 的 `App.tsx`/`nsh.json`）、`test/mac-m03-restart.py`、`test/mac-n08/*`、`test/mac-p08-window/*`、`test/mac-panel-sandbox/*`、`test/mac-split-signed/*`、`test/mac-version-fence/*`、`tools/{build-mac-p08-window.sh,test-mac-fault.sh,test-mac-n08.sh,test-mac-native.sh,test-mac-panel-sandbox.sh,test-mac-signed-split.sh,test-mac-version-fence.sh,verify-mac-p08.py}`（依赖旧 AppKit 应用、旧协议、固定旧提交或禁止脚本）。
- Java：`test/DesktopFaultTest.java` 及任何 Java/JVM/JNI 文件均未带入。

## 历史快照与现版证据的区分

- `docs/MACOS_V09_*.md` 是 v07 旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照；本次未在现版产品壳重跑这些历史用例，不能代表现版产品壳已通过。
- 本次新增的可复现证据仅限 `tools/test-mac-v07-host.sh`、`tools/test-mac-native-session.sh`、`test/mac-core-contract/run.sh` 与 `just mac-shell-test` / `window-test` / `native-test` 在现版 main 壳上的运行结果。

## 验证命令与结果（无 Java PATH）

| 命令 | 结果 |
|---|---|
| `just build-pawko-main` | 退出 0 |
| `just build-pawko-companion` | 退出 0 |
| `just mac-shell-test` | 退出 0；`MAC_SHELL_TEST_OK`、`MAC_COMPANION_TEST_OK`；shared/album-ui 6/6、task-ui 2/2、conversation-ui 1/1 |
| `just window-test` | 退出 0；A04 PASS |
| `just native-test` | 退出 0；178 单测 + 6 流程 + 1 fd + 4 文档测试（与 main 基线一致） |
| `just mac-v07-host-test` | 退出 0；`V07_HOST_TEST_OK` |
| `just mac-native-session-test` | 退出 0；4 session/policy + 1 fd |
| `just mac-core-contract-test` | 退出 0；6 项精确测试通过 |

- 首败：分支验证首次 `just native-test` 退出 2，`shared/album/src/memory/durable/tests/control/process.rs:255` 子进程锁 `WouldBlock` 失败（本分支未改 `shared/album`，main 基线同命令通过）；重跑及最终验证均通过。
- 生产二进制卫生：`build/PawkoMain`、`build/PawkoCompanion` 的 `strings` 无 `^test-` 选择器，无 fixture 令牌，无 JVM/JNI 符号或链接库；生产静态库仅导出 `pawko_desktop_task_read`、`pawko_desktop_task_invalidate`、`pawko_desktop_chat` 三个 desktop 符号，无写入/导出符号；快照 JSON 仅含只读字段。
- 扫描：改动与新增文档未发现新增的本机用户目录绝对路径（`justfile` 原有工具链路径除外），无凭据、模型权重、构建产物、Java 文件。

## 新增测试覆盖路径

- `test/mac-v07-host/host_test.py`：
  - 真实宿主路径：通过 `build/PawkoMainDesktopTest` 的 stdin 协议驱动现版壳，覆盖 0–11 合成任务场景（同一任务状态、重复读取 generation 递增、锁定、无权、存储不可用/损坏/版本变化、空清单）、`desktop-invalidate`、真实 `NSWorkspace.sessionDidResignActiveNotification` 观察者、任务卡投影到列表/详情/菜单、只读字段断言。
  - 真实宿主路径（生产）：`build/PawkoMain` 初始 `locked`、`desktop-chat` 拒绝、`desktop-invalidate` 后保持锁定、`strings`/`nm` 卫生检查。
  - 真实宿主路径（FFI）：`build/desktop-probe` 链接测试静态库，经 Unix socket broker 驱动 `pawko_desktop_chat` 与 `pawko_desktop_chat_test`，覆盖创建/重开同一状态、旧/迟到回调拒绝、撤权、其他用户、冻结写入拒绝、溢出拒绝、锁定/过期/仅任务授权拒绝。
  - 直接调用函数：`pawko_desktop_test_case`、`pawko_desktop_test_reads`、`pawko_desktop_chat_test`、`pawko_desktop_task_read`、`pawko_desktop_task_invalidate`。
- `test/mac-native-session/session.rs`：直接编译当前 `session.rs`/`policy.rs`，覆盖过期、撤权、旧版本回调零 IO。
- `test/mac-native-session/fd.rs`：直接编译当前 `ffi.rs`，覆盖默认构建 fd 导入不读取/不解引用。
- `test/mac-core-contract/run.sh`：直接运行当前 `shared/album` 6 项既有契约测试。

## 未验项

- 真实平台可信解锁会话、系统授权、密钥托管、抗回滚与真实发现源未实现（v07 亦为缺口）；生产壳只验证锁定与拒绝。
- 升级桥、`services_fixture`、`interaction_fixture`、`album_control_fixture`、`album_entries_fixture` 仅编译进测试静态库，未在现版壳运行。
- 历史 `MACOS_V09_*.md` 中描述的旧 AppKit 用例未在现版壳重跑；文档正文引用的旧测试路径未移植，保持原文。
- `shared/services-ui` 页面未接入现版壳入口（仅作为测试 bundle 编译）。
