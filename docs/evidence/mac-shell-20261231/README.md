# Mac 壳层合成实拍

截图由 `python3 tools/test-mac-shell.py build/PawkoMainTest --shots docs/evidence/mac-shell-20261231` 采集。输入是本地合成任务、合成渐变封面、合成对话和 `fixture-device`，不读取真实账号、照片、麦克风、扬声器或模型。

- `B-main.png`：主窗口首页两栏壳层（292pt 任务栏 + 相册详情）、品牌猫头像、中性用户占位、卡片任务行、圆角封面、11px 缩略图块和唯一底栏“确认导出”；顶部图标/语音空闲胶囊显示真实空闲态；主操作按钮使用 `accent`/`primaryHover`/`primaryPressed` 令牌。
- `A-menu.png`：菜单栏展开面板；品牌猫头像、圆形图标按钮、全宽语音空闲胶囊、首页分组/选中卡片和 `NSStatusItem` 锚定由 `mac-shell-test` 断言，不显示在线数；`test-menu-select` 通过合成 `NSEvent` 经 `NSApp.postEvent` 由 NSH 自己的命中测试触发选中。
- `C-companion.png`：伴随侧栏壳层、品牌猫头像、语音空闲胶囊、待确认数、会话胶囊和 NSH 对话容器；输入框聚焦时描边为 `PawkoTheme.hot`；不显示设备清单或在线数。
- `B-tasks.png`：任务记录页（page 2）单列诚实空态：任务栏隐藏、详情区占满整宽，720px 居中列显示「暂无成果与运行日志」；不渲染任务列表/任务详情，不造数据。`test-page-layout` 断言 `shelf:0|full:1|empty:暂无成果与运行日志|tasks:0|detailTasks:0`，`test-nsh-pages` 断言无任务/相册 NSH 容器挂载。
- `B-conversation.png`：主对话页（page 1）单列全宽（无任务栏/中间任务列表）的真实 NSH 会话页（主对话、会话胶囊和文本历史）；输入栏复用 `PawkoInputBar` 固定在面板底部（左右 16、底 15、高 45、圆角 14、描边 line），发送按钮 29×29 圆形在框内右侧，占位「发消息给 Pawko」；`test-page-layout` 断言 `shelf:0|full:1`，`test-nsh-pages` 断言会话页已挂载，`test-chat-input-layout` 断言按钮位于输入框内右侧并与输入框垂直居中，`test-primary-style` 断言主按钮 base/hover/pressed 令牌，`test-input-focus` 断言主窗/伴随输入框聚焦橙边与失焦恢复。

## 对照图 3/4/5

逐元素按钮/头像核对见 `button-avatar-audit.md`。

| 图 | 已对齐 | 仍存在的差异 |
| --- | --- | --- |
| 图 3 B 主窗口 | 深色纸面/主区/侧栏、首页两栏骨架（292pt 任务栏 + 详情）、按 Android `FACE_PATHS` 绘制的品牌猫头像、中性用户占位、圆形顶部图标、语音空闲胶囊、卡片任务行、圆角封面、11px 缩略图块、底栏单一橙色“确认导出”、无假设备/在线数/计时；主操作按钮 hover/按下使用主题令牌 | 任务行仍无设计图的图标块、副标题、进度环和单项暂停；相册缩略图块是带编号的占位块，不是真实照片缩略图，缺少封面叠字/缩略图带右侧“第 N 张”和图片内勾选徽标；共享页面标题层级仍偏大；设备列表本轮隐藏，等待真实宿主状态 |
| B 主窗口·主对话页（`B-conversation.png`） | 单列全宽（无任务栏/中间任务列表），与原型 `.chatpane` 列结构一致；真实 NSH 会话页；输入栏复用 `PawkoInputBar` 固定在面板底部（左右 16、底 15、高 45、圆角 14、描边 line），发送按钮 29×29 圆形在框内右侧，占位「发消息给 Pawko」；`test-page-layout` 断言 `shelf:0|full:1`；`test-chat-input-layout` 断言按钮位于输入框内右侧并与输入框垂直居中；`test-input-focus` 断言输入框聚焦橙边与失焦恢复 | 顶栏标题仍为「主对话」（原型为「对话」）；共享会话页仍是文本历史，没有消息气泡、消息猫头像、相册引用卡和进度卡，属于第二阶段 |
| B 主窗口·任务记录页（`B-tasks.png`） | 单列全宽（无任务栏）、720px 居中列 `.pad.centered`、诚实空态「暂无成果与运行日志」；`test-page-layout` 断言 `shelf:0|full:1|empty:暂无成果与运行日志|list:0|tasks:0|detailTasks:0` | 原型有「成果与文件 / 运行日志」切换与真实记录/日志数据；当前无真实成果/运行日志数据源，不造数据，数据接入与切换属于第二阶段 |
| B 主窗口·设备页 / 自动化页 | 单列全宽（无任务栏）、720px 居中列、诚实空态「暂无设备」「暂无自动化规则」；`test-page-layout` 断言无任务宿主 | 原型含真实设备清单/在线点与自动化规则；当前无真实 Rust 宿主数据源，属于后续工作 |
| 图 4 A 菜单栏 | `NSStatusItem` 展开面板、品牌猫头像、圆形 header 图标、全宽语音空闲胶囊、首页等待确认/正在做分组、选中卡片、打开首页入口；`test-menu-select` 用合成 `NSEvent` 经 `NSApp.postEvent` 由 NSH 命中测试触发选中，断言 `click:1|posted:1|selected:1|page:0|menu:0`，选中态与分组同源 | 任务行仍无图标/描述/单项暂停；没有真实在线数；真实桌面菜单栏交互和跨空间行为未验 |
| 图 5 C 伴随侧栏 | 深色面板、品牌猫头像、圆形 header 图标、全宽语音空闲胶囊、待确认数、主对话容器、会话胶囊、输入框（聚焦橙边）和橙色发送按钮 | 共享对话页仍是文本历史，没有消息气泡、消息猫头像、相册引用卡和进度卡；没有真实语音/设备状态 |

## 验证边界

测试构建带 `PAWKO_TESTING`，正式 `PawkoMain`/`PawkoCompanion` 不含这些测试命令。`mac-shell-test` 断言唯一确认入口经 Rust `album.intent`、A 菜单真实 NSH 点击后使用首页选择且徽标/分组同源、默认无编造设备与计时、壳层回退元素使用主题令牌、3 个品牌猫头像 + 1 个中性用户头像且无字面“我”占位、壳层可见视图无带边框 `NSButton`、顶部图标/语音胶囊使用主题底并具有按下态、共享页状态色不写死 hex 且三个 `nsh.json` 引用同一份 `shared/theme/mac.json`、`light`/`dark` 令牌一致；`test-nsh-pages` 断言首页任务/相册与会话页由真实 NSH 容器挂载；`test-page-layout` 断言首页两栏、主对话单列全宽、任务记录/设备/自动化单列空态且非首页不渲染任务栏；`test-chat-input-layout` 断言会话页输入行高 45、发送按钮 29×29 位于框内右侧且与输入框垂直居中、占位文字为「发消息给 Pawko」；`test-primary-style` 断言主按钮 base/hover/pressed 令牌；`test-input-focus` 断言主窗与伴随侧栏输入框聚焦 `hot`、失焦恢复 `line`。共享页 NSH 测试覆盖选中、hover、禁用和主按钮 hover 计算值（album 6 项、task 2 项、conversation 1 项）；NSH headless 不暴露瞬时 `active:` 的 `viewStyle`，`active:` 样式由源码断言覆盖。

Mac 壳只有深色：`mac/Main.swift` 固定 `.darkAqua`，NSH 宿主固定 `Appearance::Dark`；`shared/theme/mac.json` 的 `light`/`dark` 是同一套深色令牌镜像，三个共享页通过 `nsh.json` 的 `theme` 字段读取这份令牌（不再写死状态色），浅色未接线。

真实系统目录授权、正式鉴权、真实照片、真实麦克风/扬声器、模型、双端真机、多显示器/全屏和共享页面第二阶段视觉均未验证。

## 本轮复测

无 Java PATH（`command -v java`、`javac`、`jar` 均为空）下运行 `just build-pawko-main`、`just build-pawko-companion`、`just mac-shell-test`、`just window-test`、`just native-test`；`build-pawko-main`、`build-pawko-companion`、`mac-shell-test`、`window-test` 均退出 0，`native-test` 首跑在 `supervisor::tests::business::upgrade::p09_same_album_upgrade_and_explicit_recovery` 命中既有 `WouldBlock`（`src/vault/p08/supervised.rs:9`，目录 `flock` 与并发 worker 竞争），单跑该项通过、重跑 `just native-test` 退出 0（178 项单元 + 6 项流程 + 1 项 fd + 4 项 doctest）。`mac-shell-test` 内含主窗口/伴随测试与 `shared/album-ui` 6 项、`shared/task-ui` 2 项、`shared/conversation-ui` 1 项 NSH 测试。`build/PawkoMain` 与 `build/PawkoCompanion` 均为 arm64 Mach-O，`test-*`/`test-report`/`PAWKO_TESTING` 选择器计数为 0，未链接 JVM/JNI。开发期首败：`shared/album-ui/nsh.json` 的 theme 路径初写 `../../theme/mac.json`，NSH 报 `No such file or directory`；改为 `../theme/mac.json` 后通过。另新增主按钮 hover 断言初写 `#ffa45a`，NSH 实际返回 `#ffa45aff`，已按计算值修正。
