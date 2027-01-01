## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `a3c3335aace5ed0aabc4cc881b73f3ed09fafef4`（2026-12-29 12:23:18 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac M03 主子对话，原生隔离复测

基线 55de4b0，共用 be0a77794e524e48b7279675fd4d941ef734896c，官方 NSH 0.11.1。复用 MainWindow、Companion、conversation-ui 和 Rust conversation.select。对话详情由内置 NSH 展示，AppKit 负责窗口、原生编辑框与发送。Rust 复用 Session::bind/recheck、Policy 和 Interview 的顺序、作用域及去重检查。主对话与子对话分别持有转写流和内存草稿，子对话以原消息 ID 回查主对话。拆出的是本地子对话，任务执行、调度、模型和导出都没有启动。正文、原话和草稿不进入 task.read 索引。测试提供方仅预授权 main、sub-1、sub-2，对话模块单独检查授权，索引单独可读时聊天仍锁定。

正式包启动及失效后锁定。测试包才可绑定模拟的 conversation.edit 与独立逐会话 transcript.read/write，使用进程内 Store。没有可信身份、受保护持久存储和防回滚依据时，正式入口拒绝展示或提交。测试身份切换、撤权和退出活动会话均由隔离驱动触发。B/C 共用同一个 Rust 当前会话，切换上下文会同时刷新两个编辑器，A 仍只显示只读任务状态。旧视图、旧代次、原会话已失效的转写票据均被拒绝。未验证跨进程恢复、系统锁屏全覆盖、真实麦克风、模型、系统授权、真人输入法或双端。

## 复测

使用官方 NSH 0.11.1 源码 9b9260cd8ce04e797729e424c6188f79715bce85、对应 CLI、已含锁定依赖的私有离线 Cargo 缓存、原生 Rust 和 Swift。TEST_ROOT 为本轮新建的私有目录。仓库根执行：

```sh
env -u JAVA_HOME -u JDK_HOME -u JAVA_TOOL_OPTIONS -u CLASSPATH -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER \
  PATH=/usr/bin:/bin:/usr/sbin:/sbin CARGO_NET_OFFLINE=true CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6 \
  PAWKO_NATIVE_BUILD_ROOT="$TEST_ROOT/runs" CARGO_HOME="$TEST_ROOT/cargo" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  sh tools/test-mac-native.sh
```

通过条件为测试脚本返回 0 且产生 NATIVE_M03_PASS 及前一轮三入口五状态、NSH 任务列表、锁定、窗口、相册内存渲染、系统面板取消及迟到回调拒绝、进程和目录检查标记。测试构建与正式构建各自重编，正式二进制扫描夹具标记，校验签名、运行时依赖和包内容。构建和测试进程执行限制、离线编译、受测子树采样联合核对，采样存在时间间隔。

## 测试范围

- 在打包测试应用首页检查无常驻输入框，通过原生导航打开对话。NSH 真实按钮从主对话两条不同原话各拆出一个子会话，反复点选主子会话。校验子会话引用、主对话和两份子草稿逐字恢复及跨会话追加隔离。原话为可读历史和子会话引用，全文检索未接。
- B、C 原生输入框使用合成字符串触发编辑委托，发送使用控件动作，检查收起、重开和切任务时的末次编辑。输入是自动化合成通知。没有联网发送、模型回执、真实语音或真人键盘输入。
- 主对话捕获转写票据，在查看第一个子任务时再交付合成转写，验证主对话收到一次，子任务没有收到。浏览切换独立于转写票据，切身份、撤权和锁定后重放迟到请求、排队选择、发送及草稿，核对旧内容清除。
- 初轮旧控件在页面刷新同期点击，停在第一个子任务而超时；再次复用更新前的控件时按压失败。测试改为页面更新后重新查找当前 NSH 控件并执行按压，保留失败对照，不据此宣称任意时序下控件操作均成功。


本地结果：最终代码在全新 target 离线从头构建两包，脚本返回 0，完整构建日志未命中 Java、JDK、JNI、Gradle 或警告。开发中将合成回调从夹具内固定主对话下标改成录入开始时捕获会话、完成时消费一次的宿主票据，沿用本轮私有 target 重编两包再跑同一检查通过。受测进程与构建沙箱禁用网络和工具链中的 Java 路径，未录放，正式写入保持关闭。增量复测中工具链的 rust-objcopy 报 libLLVM.dylib 缺失，影响符号剥离，签名检查与运行成功；干净复测显式禁用剥离。运行日志中的验收标记如下。

```text
NATIVE_M03_PASS: NSH split and switch, B/C drafts, transcript origin, stale events refused
NATIVE_TASK_VIEW_NSH_PASS: running and review projections rendered
NATIVE_TASK_VIEW_PASS: five states and stale projections across three entries
NATIVE_LOCKED_SESSION_PASS: main, menu, companion and synthetic invalidation
NATIVE_WINDOW_PASS: main, menu and companion
NATIVE_NSH_RENDER_PASS: second cover, both bindings, version and length boundary, confirmation denied
NATIVE_PANEL_CANCEL_PASS: NSH control opened system panel, cancellation completed
NATIVE_PANEL_STALE_PASS: simulated session and view callbacks denied
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
```

增量包额外用 codesign --verify --deep --strict 复核两份应用；otool -L 正式可执行列出 33 项直接依赖，Java/JVM/JNI/JLI 命中 0。两个包递归检查 .class、.jar、.jmod、.war、.aar 及对应运行时文件名命中 0。只用内置脚本，无相册写入或动态包能力。
