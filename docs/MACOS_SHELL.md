# macOS 产品壳

`mac/Main.swift` 在同一进程内提供三个入口：A 系统菜单栏 `NSStatusItem` 展开面板、B 主窗口、C 伴随侧栏。A/B/C 读取同一份任务、选中项、对话和语音状态；收起窗口只隐藏窗口，静音只改变语音状态，不改变任务代次或暂停任务。业务任务与对话仍由 NSH 页面承载，Rust 路由与权限逻辑不变。

## 构建与测试

NSH 静态宿主使用固定的官方 NSH 0.11.1 源码与 CLI。设置 `NSH_SOURCE`、`NSH_BIN`、离线 `CARGO_HOME` 后运行：

```sh
just build-pawko-main
just build-pawko-companion
just mac-shell-test
just window-test
just native-test
```

`just mac-shell-test` 使用合成任务、合成渐变封面、合成 `fixture-device` 和本地窗口，不调用模型、麦克风、网络或真实账号；它还会运行 `shared/album-ui`、`shared/task-ui`、`shared/conversation-ui` 的 NSH 页面测试。`--shots` 只在显式传入时调用系统窗口截图。`window-test` 使用受控窗口检查系统取窗授权与单次使用边界。`native-test` 跑共享相册 Rust 库测试。

本轮定向断言覆盖：

- B 相册只保留一个可见的“确认导出”：共享页保留 `shell_confirm` 抑制分支但不渲染按钮，`test-confirm-entries` 断言可见入口为 1；底栏经 Rust `pawko_nsh_confirm` 复用 `album.intent` 的校验与 `nsh-action` 输出，不发射通用 `action` 绕过。
- A 菜单选中项使用首页 `page 0`，徽标计数与任务分组都从同一个 `taskGroup` 判定。`test-menu-select` 在菜单任务宿主中按 accessibilityLabel 定位第 N 行，用 `NSEvent.mouseEvent` 合成鼠标按下/抬起并经 `NSApp.postEvent` 投递，由 NSH 视图自己的命中测试触发 `tasks.select`；断言 `click:1|posted:1|selected:1|page:0|menu:0`，并在同一次点击后校验 `test-selection` 与 `test-menu-payload` 的 `selected`/分组一致，不再直接调用 `tasksSelect`。
- 发布态默认语音为 `off`、计时为空、设备列表和在线数不显示；测试同时检查产品源码不含 `01:23`、`MacBook Pro`、`Redmi K30`、`Mac mini`、`2 台在线` 等编造值。
- 壳层回退任务行/详情/封面实际应用 13px 任务字、20px 照片字、53px 行高和 11px 封面圆角。
- A/B/C 共 3 个品牌 `PawkoCatAvatarView`；B 左下个人入口是中性 `PawkoUserAvatarView`（灰色圆底加人形图标），不是品牌猫、不是字面“我”占位；壳层可见视图没有带边框的 `NSButton`。
- 顶部图标按钮使用 29pt 圆形 `soft` 胶囊，按下切换到 `sel`；语音空闲使用 16px 圆角胶囊；共享相册、任务和会话按钮的 hover/active/selected 颜色改读共享主题令牌，不再写死状态色；NSH 组件测试断言计算值保持不变（hover `#ffffff12`、selected 底 `#ff99491f`、selected 边 `#ffae72`、主按钮 hover `#ffa45a`），按下态由源码断言覆盖。
- 首页与会话页实拍通过真实 NSH 页面采集，并由 `test-nsh-pages` 断言 `tasksSeen`/`albumSeen`/`chatSeen` 且容器已挂载，回退标记为 0；`test-page-layout` 断言首页为 292pt 任务栏 + 详情两栏，主对话页与任务记录/设备/自动化页不渲染任务栏、详情区占满整宽，任务记录/设备/自动化显示单列居中诚实空态。
- B 主窗口会话页输入栏复用 `PawkoInputBar`，固定在面板底部（左右 16、底 15）；`test-chat-input-layout` 断言输入行高 45、发送按钮 29×29 位于框内右侧且与输入框垂直居中、占位文字为「发消息给 Pawko」，采集前断言 A 菜单已隐藏。`test-input-focus` 用合成点击真实聚焦输入框，断言主窗与伴随侧栏输入框聚焦时描边为 `PawkoTheme.hot`、失焦恢复 `PawkoTheme.line`。

## 主题

共享主题文件 `shared/theme/mac.json` 提供 NSH 的深色令牌：`#202021` 纸面、`#242426` 主区、`#19191bd9` 侧栏、`#ffae72` 高亮、`#ff9b55` 主操作、`#60d5a0` 成功状态，以及 `hover`（`#ffffff12`）、`primary-hover`（`#ffa45a`）、`primary-pressed`（`#ff8a42`）。三个共享页（`shared/album-ui`、`shared/task-ui`、`shared/conversation-ui`）的 `nsh.json` 都通过 `"theme": "../theme/mac.json"` 引用同一份令牌，按钮状态用 NSH 工具类读取令牌：`hover:bg-hover`、`active:bg-sel`、`selected:bg-sel`、`selected:border-hot`、`group-selected:text-hot`、`hover:bg-primary-hover`、`active:bg-primary-pressed`；共享页源码不再写死状态色。`primary-hover` 按原型 `.primary:hover` 的 `brightness(1.055)` 作用在当前基色 `#ff9b55` 上计算为 `#ffa45a`；原型 `:active` 只做 `scale(.976)`、没有按下色，`primary-pressed` 沿用壳层既有 `#ff8a42`。Swift 壳层 `mac/PawkoTheme.swift` 提供品牌 19px、导航与任务标题 13px、照片标题 20px、任务行 53px、封面圆角 11px；其 `accent`（`#ff9b55`）对应 `shared/theme/mac.json` 的 `primary` / `accent1`（JSON 的 `accent` 是 `#ff99491f`，等于 Swift 的 `sel`），其余 `primaryHover`/`primaryPressed`/`hot`/`line`/`hover`/`sel`/`soft` 七项与 JSON 对应值逐值一致。

猫头像由 `PawkoCatAvatarView` 用代码绘制，几何与配色对齐 Android `shell-art.ts` 的 `drawBrandFace` / `FACE_PATHS`：双耳带粉色内耳、额头纹、深色眼鼻、奶油色口鼻、胡须、腮红、蓝围巾、左爪肉垫、身体与尾巴，背景为 35×35、13px 圆角的 `#ffdda5`。腮红使用原型值 `#f0794b`（独立绘制常量 `PawkoCatArt.blush`，不再借用 `PawkoTheme.brand`）；背景沿用 Android 的 `#ffdda5`，与原型 CSS `#ffdea4` 有单色阶差。`PawkoTheme.brand` 已删除（此前仅用于腮红，现无引用）。B 左栏品牌、A/C 顶部品牌都使用同一品牌猫；B 左下个人入口改用 `PawkoUserAvatarView`，不暗示已登录真实账户。壳层顶部图标按钮使用圆形 `soft` 胶囊和 `hover`/按下 `sel` 状态；语音空闲显示带灰色波形与“语音空闲”的 16px 圆角胶囊，主操作按钮保留橙色 `accent`/`hover`/按下加深。

Mac 壳只有深色：`mac/Main.swift` 固定 `.darkAqua`，`mac/nsh-host/lib.rs`、`tasks.rs`、`conversation.rs` 的 `AppView` 固定 `Appearance::Dark`。`shared/theme/mac.json` 的 `light` 与 `dark` 是同一套深色令牌的镜像（NSH theme override 需要该结构），共享页通过 `nsh.json` 的 `theme` 字段读取这份令牌，不再按深色壳硬编码；当前不声明支持浅色主题，浅色未接线。

这些字体、行高和圆角继续接入壳层自己渲染的回退元素：任务列表回退按钮、详情标题、封面图。`shared/task-ui`、`shared/album-ui`、`shared/conversation-ui` 的整体排版、行高和内容结构仍由共享页面自身决定，属于第二阶段；本轮只把共享页面的裸控件补成有底色、圆角、选中/hover/active 态的卡片、缩略图块和会话胶囊，不改行为、不加演示数据。共享相册页保留宿主拥有确认动作时的重复按钮抑制。

## 主窗口列结构

- 首页（page 0）：左侧 292pt 任务栏（`shelf`）与右侧详情（相册）两栏，`detailContainer.leading` 挂在 `shelf.trailing`。
- 主对话（page 1）：隐藏任务栏，`detailContainer` 占满整宽，承载真实 NSH 会话页与底部 `PawkoInputBar`。
- 任务记录（page 2）、设备（page 4）、自动化（page 5）、我的（page 6）：隐藏任务栏，显示单列居中诚实空态（最大宽 720、上下 20、左右 ≥20），文案分别为「暂无成果与运行日志」「暂无设备」「暂无自动化规则」「暂无账户资料」；当前没有真实成果/运行日志/设备/自动化数据源，不造数据。原型任务记录页还有「成果与文件 / 运行日志」切换，属于第二阶段。

## 导出与菜单

- 相册的确认导出只由 B 底栏提供。Mac 宿主在 `album.snapshot` 中注入 `shell_confirm: true`，共享相册页据此不渲染自己的“确认导出”；底栏调用 Rust `pawko_nsh_confirm`，由同一份 `payload` 校验生成 `confirm|...` 并经 `nsh-action` 发出。NSH 不可用时回退相册详情不提供确认导出，保持失败关闭。
- A 菜单的任务选中项固定写入首页 `page 0`，并切回首页显示；菜单列表的分组和首页徽标都从 `taskGroup(card)` 派生。等待确认同时检查标题、正文和动作，正在做同时检查标题和“暂停任务”动作。`test-menu-select` 通过合成 `NSEvent` 经 `NSApp.postEvent` 由 NSH 自己的命中测试触发 `tasks.select`，并在点击后校验选中态与菜单 payload 分组同源。
- 三个壳层入口中实际有两个输入框（B 主对话页、C 伴随侧栏），共用 `PawkoInputBar`；A 菜单面板按原型没有 `.inputrow`。`PawkoMainWindow` 与 `PawkoFloatingPanel` 覆写 `makeFirstResponder` 并回调 `syncInputFocus`，聚焦时边框切换为 `PawkoTheme.hot`，失焦恢复 `PawkoTheme.line`（对应原型 `.inputrow:focus-within`）；`test-input-focus` 用合成点击真实聚焦输入框并断言 `main:0:1:1|companion:0:1:1`。

## 语音与设备

当前分支没有接入真实音频采集/播放或 Rust 语音控制状态。发布态语音默认为 `off`、计时为空、控制禁用，界面显示“语音空闲”；`voiceAction` 只向宿主发出 `mute`/`resume`/`end`/`interrupt`/`enable` 事件，不乐观改成正在听或已静音，等待宿主 `voice`/`voicecontrols` 状态更新。关闭窗口、隐藏 C 或发出静音事件都不会改变任务代次或暂停任务。

设备清单和在线数没有 Rust 宿主真实状态来源，本轮不显示编造的设备或在线数；设备页入口仍在导航中，设备状态接入属于后续工作。导航列表已移除与左下 profile 重复的“我的”行。

## 边界

本轮只补正式壳层、壳层必需的共享主题、头像/按钮样式、相册确认去重、主窗口列结构、菜单真实点击覆盖和输入栏聚焦态，没有重做 `shared/task-ui`、`shared/conversation-ui`、`shared/album-ui` 的整体视觉，也没有改个人生成页。设计图中任务卡图标/副标题/进度环/单项暂停、消息气泡/消息头像/引用卡/进度卡、相册真实照片缩略图/封面叠字/缩略图勾选徽标仍由共享页面后续实现；当前相册缩略图块是带编号的占位块，选中态用橙边和勾表示。主窗口已按原型分列：首页两栏，主对话页单列全宽，任务记录/设备/自动化页单列空态；主对话页顶栏标题仍为「主对话」（原型为「对话」），任务记录页尚无「成果与文件 / 运行日志」切换与真实数据源，属于第二阶段。个人入口在接入真实账户前只显示中性占位，不显示真实姓名或首字。

未验证项：真实系统目录授权、正式鉴权、真实照片、真实麦克风与扬声器、真实模型、双端真机、多显示器/全屏、系统菜单栏在真实桌面会话中的交互、共享页面的第二阶段视觉。上述项目不能用合成截图或本地测试代替。
