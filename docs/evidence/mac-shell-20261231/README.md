# Mac 壳层合成实拍

截图由 `python3 tools/test-mac-shell.py build/PawkoMainTest --shots docs/evidence/mac-shell-20261231` 采集。输入是本地合成任务、合成渐变封面、合成对话和 `fixture-device`，不读取真实账号、照片、麦克风、扬声器或模型。

- `B-main.png`：主窗口三栏壳层、品牌猫头像、中性用户占位、卡片任务行、圆角封面、11px 缩略图块和唯一底栏“确认导出”；顶部图标/语音空闲胶囊显示真实空闲态。
- `A-menu.png`：菜单栏展开面板；品牌猫头像、圆形图标按钮、全宽语音空闲胶囊、首页分组/选中卡片和 `NSStatusItem` 锚定由 `mac-shell-test` 断言，不显示在线数。
- `C-companion.png`：伴随侧栏壳层、品牌猫头像、语音空闲胶囊、待确认数、会话胶囊和 NSH 对话容器；不显示设备清单或在线数。
- `B-tasks.png`：真实 NSH 任务列表与真实 NSH 任务详情（非壳层回退）；`test-nsh-pages` 断言任务列表和详情均已挂载。
- `B-conversation.png`：真实 NSH 会话页（主对话、会话胶囊和文本历史）；输入栏复用 `PawkoInputBar` 固定在面板底部（左右 16、底 15、高 45、圆角 14、描边 line），发送按钮 29×29 圆形在框内右侧，占位「发消息给 Pawko」；`test-nsh-pages` 断言会话页已挂载，`test-chat-input-layout` 断言按钮位于输入框内右侧并与输入框垂直居中。

## 对照图 3/4/5

逐元素按钮/头像核对见 `button-avatar-audit.md`。

| 图 | 已对齐 | 仍存在的差异 |
| --- | --- | --- |
| 图 3 B 主窗口 | 深色纸面/主区/侧栏、三栏骨架、按 Android `FACE_PATHS` 绘制的品牌猫头像、中性用户占位、圆形顶部图标、语音空闲胶囊、卡片任务行、圆角封面、11px 缩略图块、底栏单一橙色“确认导出”、无假设备/在线数/计时 | 任务行仍无设计图的图标块、副标题、进度环和单项暂停；相册缩略图块是带编号的占位块，不是真实照片缩略图，缺少封面叠字/缩略图带右侧“第 N 张”和图片内勾选徽标；共享页面标题层级仍偏大；设备列表本轮隐藏，等待真实宿主状态 |
| B 主窗口·主对话页（`B-conversation.png`） | 真实 NSH 会话页；输入栏复用 `PawkoInputBar` 固定在面板底部（左右 16、底 15、高 45、圆角 14、描边 line），发送按钮 29×29 圆形在框内右侧，占位「发消息给 Pawko」；`test-chat-input-layout` 断言按钮位于输入框内右侧并与输入框垂直居中，采集前断言 A 菜单已隐藏 | 原型主对话页是单列全宽 `.chatpane`，当前仍保留任务列表中间列（等你确认 / 正在做）；共享会话页仍是文本历史，没有消息气泡、消息猫头像、相册引用卡和进度卡；`PawkoInputBar` 未实现原型 `:focus-within` 的橙色描边高亮 |
| 图 4 A 菜单栏 | `NSStatusItem` 展开面板、品牌猫头像、圆形 header 图标、全宽语音空闲胶囊、首页等待确认/正在做分组、选中卡片、打开首页入口；菜单选中与分组同源 | 任务行仍无图标/描述/单项暂停；没有真实在线数；真实桌面菜单栏交互和跨空间行为未验 |
| 图 5 C 伴随侧栏 | 深色面板、品牌猫头像、圆形 header 图标、全宽语音空闲胶囊、待确认数、主对话容器、会话胶囊、输入框和橙色发送按钮 | 共享对话页仍是文本历史，没有消息气泡、消息猫头像、相册引用卡和进度卡；没有真实语音/设备状态 |

## 验证边界

测试构建带 `PAWKO_TESTING`，正式 `PawkoMain`/`PawkoCompanion` 不含这些测试命令。`mac-shell-test` 断言唯一确认入口经 Rust `album.intent`、A 菜单使用首页选择且徽标/分组同源、默认无编造设备与计时、壳层回退元素使用主题令牌、3 个品牌猫头像 + 1 个中性用户头像且无字面“我”占位、壳层可见视图无带边框 `NSButton`、顶部图标/语音胶囊使用主题底并具有按下态；`test-nsh-pages` 断言任务列表、任务详情、会话页和相册页由真实 NSH 容器挂载；`test-chat-input-layout` 断言会话页输入行高 45、发送按钮 29×29 位于框内右侧且与输入框垂直居中、占位文字为「发消息给 Pawko」。共享页 NSH 测试覆盖选中、hover、禁用和按下意图；NSH headless 不暴露瞬时 `active:` 的 `viewStyle`，`active:` 样式由源码断言覆盖。

Mac 壳只有深色：`mac/Main.swift` 固定 `.darkAqua`，NSH 宿主固定 `Appearance::Dark`；`shared/theme/mac.json` 的 `light`/`dark` 是同一套深色令牌镜像，共享页颜色按深色壳硬编码，浅色未接线。

真实系统目录授权、正式鉴权、真实照片、真实麦克风/扬声器、模型、双端真机、多显示器/全屏和共享页面第二阶段视觉均未验证。

## 本轮复测

无 Java PATH（`command -v java`、`javac`、`jar` 均为空）下运行 `just build-pawko-main`、`just build-pawko-companion`、`just mac-shell-test`、`just window-test`、`just native-test` 均退出 0；`mac-shell-test` 内含主窗口/伴随测试与 `shared/album-ui` 5 项、`shared/task-ui` 2 项、`shared/conversation-ui` 1 项 NSH 测试，`native-test` 为 178 项单元 + 6 项流程 + 1 项 fd + 4 项 doctest。`build/PawkoMain` 与 `build/PawkoCompanion` 均为 arm64 Mach-O，`test-*` 选择器计数为 0，未链接 JVM/JNI。开发期首次单跑 `tools/test-mac-shell.py` 时，新断言因 `NSTextField.placeholderString` 在设置 `placeholderAttributedString` 后为空而失败（报告 `visible:1|placeholder:|...|button:...,35.5`）；改为读取 `placeholderAttributedString` 并让 `PawkoInputBar` 的发送按钮忽略 `NSButton` alignment inset 后，发送按钮实测为 29×29，随后五条命令全量通过。
