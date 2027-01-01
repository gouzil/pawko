# Mac 壳层按钮与头像逐元素对照

基于本轮重新采集的 `A-menu.png`、`B-main.png`、`C-companion.png`、`B-tasks.png`、`B-conversation.png`，对照图 3/4/5。归属分为壳层自有与共享页面内部；共享页面只补裸控件样式与主题令牌接入，不重做整体视觉。

| 入口/元素 | 设计图对应物 | 当前实拍 | 仍存在差异 | 归属 |
| --- | --- | --- | --- | --- |
| B 左栏品牌猫头像（30pt） | 图 3：橙色圆角方形猫脸，双耳、胡须、微笑、蓝围巾 | 按 Android `drawBrandFace` / `FACE_PATHS` 同几何同配色绘制：`#ffdda5` 35×35 圆角 13 底、双耳粉色内耳、额头纹、深色眼鼻、奶油口鼻、胡须、腮红 `#f0794b`（与原型一致，独立绘制常量 `PawkoCatArt.blush`）、蓝围巾、左爪肉垫、身体与尾巴 | 沿用 Android 背景 `#ffdda5`（原型 CSS 为 `#ffdea4`，单色阶差）；小尺寸光栅化存在细微抗锯齿差异。`PawkoTheme.brand` 已删除（现无引用） | 壳层自有 `PawkoCatAvatarView` |
| A/C header 品牌猫头像（25pt） | 图 4/5：同一橙色猫脸缩小版 | 与 B 品牌头像共用 `PawkoCatAvatarView`，同一套 `FACE_PATHS` | 同 B 品牌头像的单色阶与缩放差异 | 壳层自有 `PawkoCatAvatarView` |
| B 左下个人头像（26pt） | 图 3：左下个人入口头像（原型为带“林”字的用户首字） | 改为中性 `PawkoUserAvatarView`：灰色圆底 + 人形图标，不再是品牌猫或字面“我” | 当前没有真实账户数据，不显示真实首字；接入账户后再显示用户首字 | 壳层自有 `PawkoNavView` |
| A/B 顶部对话图标按钮 | 图 3/4：对话气泡图标按钮 | `ellipsis.bubble` + 29pt 圆形 `soft` 胶囊，带 hover/pressed | 静态设计图更接近裸图标，本轮按反馈补胶囊底；SF Symbol 线条与设计略有差异 | 壳层自有 `pawkoIconButton` |
| A/C header 展开按钮 | 图 4/5：对角展开双箭头 | `arrow.up.left.and.arrow.down.right` + 圆形 `soft` 胶囊，带 hover/pressed | SF Symbol 箭头线宽与设计图标略有差异 | 壳层自有 `pawkoIconButton` |
| B 顶部右侧伴随按钮 | 图 3：右上通知铃铛图标 | `sidebar.right` + 圆形 `soft` 胶囊，带 hover/pressed，行为是打开伴随侧栏 | 设计图对应物是通知铃铛；当前功能为伴随侧栏，语义和图标不同，通知功能未实现 | 壳层自有 `PawkoTopBarView` |
| A/C header 关闭按钮 | 图 4/5：右上关闭 X | `xmark` + 圆形 `soft` 胶囊，带 hover/pressed | 设计图静态态更接近无底 X | 壳层自有 `pawkoIconButton` |
| A/B/C 语音空闲胶囊 | 图 3/4/5：圆角语音状态胶囊 | 16px 圆角 `soft` 底、1px 描边、灰色波形 + “语音空闲”；无编造计时 | 设计图活跃态含橙色波形、计时、静音/停止；当前音频与 Rust 语音控制未接线，仅显示真实空闲态 | 壳层自有 `PawkoVoiceBar` |
| A 菜单任务行（5 项） | 图 4：卡片行、图标块、标题/副标题、箭头或暂停 | 真实 NSH 任务列表：圆角卡片、13px 标题、分组标题、选中橙边、hover/active、右箭头；`test-menu-select` 用合成 `NSEvent` 经 `NSApp.postEvent` 由 NSH 命中测试触发选中，选中态与分组同源 | 无 30px 图标块、副标题、进度环和单项暂停 | 共享页面 `shared/task-ui` |
| B 首页任务列表（`B-main.png`） | 图 3：任务列表卡片、卡内进度/暂停 | 真实 NSH 任务列表：圆角卡片、13px 标题、分组标题、选中橙边、hover/active、右箭头 | 任务行仍无图标块、副标题、进度环和单项暂停 | 共享页面 `shared/task-ui` |
| B 首页任务详情（`B-main.png`） | 图 3：任务详情、卡内进度/暂停 | 真实 NSH 任务详情（访谈录音转写），标题、正文和文字操作按钮 | 详情只有标题、正文和一个文字操作按钮，非设计图的卡内暂停图标 | 共享页面 `shared/task-ui` |
| B 任务详情操作“暂停任务” | 图 3：任务卡内暂停图标 | 圆角卡片式文字按钮，带 hover/active | 仍是文字按钮，不是设计图的卡内暂停图标 | 共享页面 `shared/task-ui` |
| B 任务记录页（`B-tasks.png`） | 图 3/原型 `settings()`：单列 `.pad.centered`，含「成果与文件 / 运行日志」切换与记录/日志列表 | 单列全宽、无任务栏、720px 居中列、诚实空态「暂无成果与运行日志」；`test-page-layout` 断言 `shelf:0|full:1|empty:暂无成果与运行日志|list:0|tasks:0|detailTasks:0` | 无「成果与文件 / 运行日志」切换与真实记录/日志数据；当前没有真实数据源，不造数据，属于第二阶段 | 壳层自有空态（`Main.swift`） |
| B 相册封面缩略图块（12 项） | 图 3：横向缩略图带、圆角、选中橙边与勾 | 56×40、11px 圆角、底色/描边、hover/active、选中橙边与勾；不再是系统描边按钮网格 | 带编号的占位块，不是真实照片缩略图；无右侧“第 N 张”文字、封面叠字和图片内角标 | 共享页面 `shared/album-ui` |
| B 当前封面预览 | 图 3：圆角照片封面，带标题叠字 | 11px 圆角裁切，显示合成渐变封面 | 无标题/副标题叠字；证据使用合成图，真实照片未验 | 共享页面 `shared/album-ui` |
| B 底栏“补充要求” | 图 3：气泡图标 + 文字 | 透明按钮、图标 + 文字，带 hover/pressed | 间距与设计图略有差异 | 壳层自有 `PawkoBottomBar` |
| B 底栏“确认导出” | 图 3：橙色主按钮、深色勾 + 文字 | 橙色 `accent` 主按钮、深色勾 + 文字、hover/按下加深；唯一入口经 Rust `album.intent` | 尺寸与设计图略有差异；真实导出链路未验 | 壳层自有 `PawkoBottomBar` |
| B 左栏导航行（首页/主对话/任务记录/设备/自动化） | 图 3：圆角行、图标 + 13px 标签、选中橙色 | 圆角行、13px 标签、选中橙底/橙字、hover；已移除重复的“我的”行 | 设计图的“我的设备”列表与在线点因无真实 Rust 状态继续隐藏 | 壳层自有 `PawkoNavView` |
| B 左下个人入口整行 | 图 3：头像 + “我的” + 齿轮 | 中性用户头像 + “我的” + 齿轮，整行带 hover/pressed | 无真实用户名/账号首字 | 壳层自有 `PawkoNavView` |
| A 菜单“打开首页” | 图 4：右下文字 + 右箭头 | 文字 + 右箭头，带 hover/pressed | 页脚内边距与设计图略有差异 | 壳层自有 `PawkoMenuContentView` |
| C header“待确认 2” | 图 5：右上小字待确认数 | 文字按钮，带 hover/pressed；无待确认时隐藏 | 证据中的 2 是合成任务数，真实任务数未验 | 壳层自有 `PawkoCompanionContentView` |
| C 对话 header“拆分任务” | 图 5：加号 + 文字 | 加号 + 文字，带 hover/pressed | 图标线宽略有差异 | 壳层自有 `PawkoCompanionContentView` |
| C 搜索图标按钮 | 图 5：放大镜图标 | `magnifyingglass` + 圆形 `soft` 胶囊，带 hover/pressed | 静态设计图更接近裸图标 | 壳层自有 `pawkoIconButton` |
| C 会话按钮（主对话/旅行相册） | 图 5 无独立会话 chip 行 | 圆角胶囊、底色/描边、选中橙边、hover/active；`B-conversation.png` 已实拍真实 NSH 会话页 | 共享页面仍保留独立会话行；设计图将对话直接铺在消息区 | 共享页面 `shared/conversation-ui` |
| B 会话页（`B-conversation.png`） | 图 5：标题、消息气泡、消息旁猫头像、引用卡、进度卡 | 真实 NSH 会话页：标题、“语音属于主对话”、会话胶囊和文本历史；底部输入栏为壳层 `PawkoInputBar`（本轮已改为同一行、按钮在框内右侧） | 仍无消息气泡、消息猫头像、相册引用卡和进度卡，属于共享页面第二阶段 | 共享页面 `shared/conversation-ui` |
| B 会话页输入栏（`B-conversation.png`） | 原型 `.inputrow`：同一行、高 45、圆角 14、soft 底、1px line 描边、聚焦 `:focus-within` 橙边、左右 16 / 底 15；发送按钮 29×29 圆形在框内右侧；占位「发消息给 Pawko」 | 复用 `PawkoInputBar` 固定在面板底部，输入框与 29×29 圆形发送按钮同一行，按钮在框内右侧；`test-chat-input-layout` 断言按钮 maxX/minY 在输入框内、与输入框垂直居中，且占位为「发消息给 Pawko」；`test-input-focus` 断言聚焦描边 `hot`、失焦恢复 `line` | 真实发送链路未验；`active` 按下态由源码断言覆盖 | 壳层自有 `PawkoInputBar` |
| B 会话页列结构（`B-conversation.png`） | 原型主对话页为单列全宽 `.chatpane`，无任务列表中间列；顶栏标题「对话」 | 已改为单列全宽（无任务栏/中间任务列表），`test-page-layout` 断言 `page:1|shelf:0|full:1|list:0` | 顶栏标题仍为「主对话」（原型为「对话」）；共享会话页第二阶段视觉未做 | 壳层自有（`Main.swift` shelf / `detailContainer`） |
| C 输入栏发送按钮 | 图 5：橙色圆形按钮 + 深色上箭头 | 29×29 橙色圆形（修正 `NSButton` alignment inset 导致的高度偏差）、深色上箭头、hover/pressed；输入框聚焦描边 `hot`、失焦 `line`（`test-input-focus` 断言） | SF Symbol 箭头线宽与设计略有差异 | 壳层自有 `PawkoInputBar` |
| C 消息旁猫头像（设计有、实拍无） | 图 5：消息旁橙色猫头像 | 未渲染，共享对话页仍输出纯文本历史 | 无消息气泡、消息头像、相册引用卡和进度卡，属于第二阶段 | 共享页面 `shared/conversation-ui` |

## 主题令牌、点击与焦点覆盖

- 三个共享页（`shared/album-ui`、`shared/task-ui`、`shared/conversation-ui`）的 `nsh.json` 通过 `"theme": "../theme/mac.json"` 读取共享主题；按钮状态改用 `hover:bg-hover`、`active:bg-sel`、`selected:bg-sel`、`selected:border-hot`、`group-selected:text-hot`、`hover:bg-primary-hover`、`active:bg-primary-pressed`，源码不再写死状态 hex。`shared/theme/mac.json` 的 `light` 与 `dark` 同步补入 `hover`（`#ffffff12`）、`primary-hover`（`#ffa45a`）、`primary-pressed`（`#ff8a42`）。共享页 NSH 测试断言 hover/selected 计算值保持 `#ffffff12`/`#ff99491f`/`#ffae72`（主按钮 hover 为 `#ffa45aff`），按下态由源码断言覆盖。
- 主按钮 hover `#ffa45a` 按原型 `.primary:hover` 的 `brightness(1.055)` 作用在当前基色 `#ff9b55` 上计算；原型 `:active` 只做 `scale(.976)`、没有按下色，`primary-pressed` 沿用壳层既有 `#ff8a42`。
- 菜单选中测试已从直接调用 `tasksSelect` 改为真实 NSH 点击：在 `PAWKO_TESTING` 构建中定位菜单任务宿主第 N 行的 `accessibilityFrame`，用 `NSEvent.mouseEvent` 合成按下/抬起经 `NSApp.postEvent` 投递，由 NSH 自己的命中测试触发 `tasks.select`；断言 `click:1|posted:1|selected:1|page:0|menu:0`，并在点击后校验 `test-selection` 与 `test-menu-payload` 的 `selected`/分组同源。
- 壳层实际有两个输入框（B 主对话页、C 伴随侧栏），共用 `PawkoInputBar`；A 菜单面板按原型没有 `.inputrow`。`PawkoMainWindow`/`PawkoFloatingPanel` 覆写 `makeFirstResponder` 回调 `syncInputFocus`，聚焦描边为 `PawkoTheme.hot`、失焦为 `PawkoTheme.line`；`test-input-focus` 断言 `main:0:1:1|companion:0:1:1`。
- Mac 壳只有深色（`.darkAqua` / `Appearance::Dark`）；`shared/theme/mac.json` 的 `light`/`dark` 是同一套深色令牌镜像，共享页读取这份令牌，浅色未接线。
- 仍未验证：真实系统目录授权、正式鉴权、真实照片、真实麦克风与扬声器、真实模型、双端真机、多显示器/全屏、系统菜单栏在真实桌面会话中的交互、共享页面第二阶段视觉。
