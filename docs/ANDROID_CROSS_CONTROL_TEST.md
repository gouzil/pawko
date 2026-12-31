# Android 配对控件私有流自检

2026-12-28 在工作区独立的 `pawko_nsh_test` Android 15 arm64 模拟器上执行 `tools/nsh-android-cross-control-test.sh`。设置 `NSH_SERIAL=emulator-5598`、官方 NSH 0.11.1 CLI 和 AAR 的绝对路径，使用原生 rustup 工具链、空 Rust 包装器变量和工作区构建目录；脚本核对模拟器身份及 AAR 摘要，仅安装独立可调试测试包，运行结束卸载该包。正常 APK 不包含 `CrossProbe`。

测试使用 `run-as` 建立本轮私有目录 0700 和 FIFO 0600；主机用无终端标准流发送随机合成值，进程内通过真实登录控件创建隔离身份、通过设备页打开真实配对表单、把该值填入实际配对码输入框并直接读回，随后取消，不发起网络配对。之后以合成值调用与真实配对相同的确认对话框逻辑，读取该对话框当前显示的本端值，比较不同的模拟对端值并点击“拒绝”，确认回调为 false。结果 `CROSS_CONTROL_PASS`，无值进入命令参数、普通文件、剪贴板、截图或测试输出。

首次运行先成功到达确认对话框，但因为先前已取消的表单窗口尚未从集合移除，测试误取旧窗口并以 `local confirmation display` 断言失败；改为等待“确认配对”按钮出现后重跑通过。自检不证明真实远端、真实 SAS、双客户端配对、接力、写入或回执；真实值必须从本次会话的 Android 确认对话框独立读取。

## 两轮实际客户端与只读断言

基于 `975b2c9` 的第一轮，Mac 输出 `LOGIN_READY`、`MAIN_READY`、`PAIR_CONFIRMED`、`MAC_HANDOFF_PENDING`、`REMOTE_COMPLETION_OBSERVED`，Android 输出配对确认。控制器按子串匹配时把 Android 信号错误归类为 Mac 名称，未可靠收集 Android 结果，因而停止该轮；不再重提原任务。第二轮使用全新合成身份和独立包、精确匹配修复后再试，同样看到双方配对、Mac 交接待接手和远端完成摘要，但 Android 目标回读信号未在 300 秒内到达，按超时停止；未发起反向交接。两轮目标状态、实际写入数、结果和封面均未知；Mac 完成摘要仅能表明 Mac 观察到对端完成摘要并断言本地零写，不能据此推断目标结果。两个独立测试包均已卸载，本轮 Mac 进程、42615 和 Android reverse 已回收。目标端测试包卸载后原加密状态已不可再独立读取。

只读检查 `cebf314` 与 `975b2c9` 的 grant 分支，在 step 等于 count 时会切为自动并进入执行；共享端已将其确定为默认复核需求缺陷，但本轮目标端缺少可读状态，不能把代码推测视为现场写入证明。`40bdac93b76855c8d12205d1cea523c19b46de38` 后续修复须由两端一致构建后另行验证。

新增测试包专用 `ReadEvidence` 在当前被授权的进程只读该任务的复核状态、审计写入数和可用结果，逐阶段发送无任务标识的脱敏结果；回执字段始终为 unknown，绝不从摘要推导 ACK。目标确认前断言待复核、第二张、零写；已完成或已有写入立即失败，不再补点确认。`tools/nsh-android-cross-control-test.sh` 在独立 Android 15 模拟器使用合成任务复测：待复核输出 `review / 0 / 回执未知`；另一个预先完成的合成任务输出 `done / 1 / 结果回读 true / 第二张 false / 回执未知`；缺失任务输出状态与写入 unknown。读取前后审计写数不变；三项脱敏结果及 `EVIDENCE_SELFTEST_PASS` 在进程退出和卸载之前由 instrumentation 输出。此前因测试 APK 缺少 Java 合成资源而报告 `CROSS_CONTROL_FAIL_SYNTHETIC_REVIEW IOException`，改用测试进程生成的两张合成 PNG 后通过。这是单端合成验证，不是双端现场数据。

`python3 tools/nsh-android-cross-run.py --self-test` 对信号来源、完整名称、前后缀、乱序、重复、拒绝、缺回执超时与错误合成摘要做脱敏回放；事件保留在当前进程的独立账本，Mac `REMOTE_COMPLETION_OBSERVED` 不等同 `EXEC_RECEIPT_OK`。`855b6aa` 的两个合成图片摘要和转移摘要接口已按约定接入控制器，摘要只用于比较公开合成图片。交接协议的转移与完成摘要不称为独立执行 ACK；远程控制命令的 ACK 单独处理，未观察到的独立执行回执记为缺口。Android 反向测试当前尚未接入系统选择器中的同一对合成图片，驱动在发现样例图片数量不是 2 时关闭该路径；不能用预置 12 张冒充同一对图片。断线重连与双端真机均未测。

## 同版修复及状态节点自检

`47844b3c5af533965a618aeee42a58b430a1febc` 包含 `40bdac93b76855c8d12205d1cea523c19b46de38` 与 `855b6aa`；Android 与 Mac 实际构建输入的 `core/Engine.java` SHA-256 均为 `d73a30ca70787d36de69150604633c2d139a528da224cecab895d31e1edf1133`。Mac 和 Android 使用的共享 Rust 相册及页面文件与 cebf314 相同。40bdac9 轮中 Android 在接手后输出 REVIEW、第二张、零写，Mac 输出同任务转移摘要；原驱动以单词完整匹配节点，未找到页面状态，300 秒截止，未点击确认，退出断言因并发超时未输出，写入后的结果未知。本轮已关闭且不重提。

`tools/nsh-android-page-test.sh` 在同版 Android 15 独立合成任务中验证原因为完整状态行：容器内匹配宿主设备的完整状态恰有一个；“确认导出”文本有两个节点，但仅一个是 enabled、clickable 的 `android.widget.Button` 且带该可访问名称，另一个是不可点击的 ViewGroup。驱动现在限定当前宿主会话、已选任务和实际相册容器，精确匹配该任务状态、第二张及零写，再仅允许一个具备角色、名称和可用性的按钮。合成页面实际选择第二张后正例通过而不点击确认；错误任务、已完成、无关文字、重复候选、不可用或错误角色的纯条件反例不通过。超时模拟后输出 `exit / review / 0 / 回执未知`，读数前后写入不变；驱动单方向截止设为 260 秒，为控制器 300 秒上限内留出退出断言余量。一次编译曾因局部异常变量重名失败，修正后通过。此自检不证明双端确认或结果。

Android 系统选择器当前仍在独立复测：可以进入系统选图及导航，但测试尚未同时确认两张图片、正常回调、应用 URI 读到的顺序和字节；反向接力因此不可用。Mac→Android 测试不依赖 Android 选图，使用独立前向模式，不等待反向的执行信号。`EXEC_RECEIPT_OK` 是 Mac 本地结果核对的历史信号名称，不代表交接独立 ACK。

## 摘要表示修正

后续一轮使用 40bdac9 / 47844b3：两端配对，Mac 输出同任务转移摘要；Android 在待复核、第二张、零写状态下由测试驱动操作唯一 NSH 确认按钮，目标实际完成一次写入且结果首图等于目标封面。测试随后输出 `second=false` 并停止，Mac 完成摘要未观察。只读排查确认该比较把 `Vault.hash` 的 Base64URL 与 Mac 信号的十六进制 SHA-256 直接作字符串比较，必然失败；该轮跨端字节对照无效，不能认定图像不同，也不能从源夹具反推已清理的目标结果。该任务未重提。

测试端现对原始图片字节计算小写十六进制 SHA-256，Vault 和协议保持原格式。独立 Android 合成自检验证同一图的 Base64URL 解码后与十六进制摘要一致、另一张图不匹配、空和畸形摘要拒绝；同一张真实结果的目标封面与首图正例输出 `readback=true second=true`，不同图为 false，无效摘要单列 invalid。页面角色、唯一性和错误任务反例及 260 秒内退出断言自检同时通过；这些为单端合成测试。

## 40bdac9 新身份前向复验

在单端摘要和页面自检通过后，新建独立 Mac 测试包 `47844b3` 和 Android 15 arm64 测试身份，重新检查 42615 与 reverse 空闲，使用测试驱动和一次性私有管道正常配对；不复用前次任务。Mac 正常选入两张合成 PNG，选择第二张，其原始字节 SHA-256 `10e36fdb36d3a16539a893d9c59466b541ea8a3b8ac14bc6ffc738eb1aded639`。Mac 输出 `MAC_HANDOFF_PENDING` 和同任务、term 递增且待发 grant 清除的 `TRANSFER_SUMMARY_OBSERVED`。Android 接手后只读断言为 REVIEW、第二张、目标写入 0；NSH 页面绑定当前任务的完整状态行和唯一可用确认按钮均核对后，由测试驱动点击一次。

Android 完成后及退出前分别输出 `done / writes=1 / readback=true / second=true / receipt=unknown`：实际结果首图回读等于目标封面，目标封面原始字节的十六进制 SHA-256 等于上述 Mac 源第二张。Mac 输出 `REMOTE_COMPLETION_OBSERVED`，表示观察到对端完成摘要并断言自身写入 0。交接无独立执行 ACK，不把完成摘要称作 ACK；PRD 如要求独立执行回执仍是缺口。该轮前向结果是 Mac 打包测试客户端与 Android 模拟器的实际界面及共享 Engine 路径，不是双端真机或断线重连验证；反向未在此轮发起。测试结束只回收本轮进程、测试包与 42615 reverse。

## 系统选择器与 Android→Mac 独立接力

在 Android 15 独立模拟器中，测试构建只读记录实际请求为 `ACTION_OPEN_DOCUMENT`、`image/*`、`EXTRA_ALLOW_MULTIPLE=true`，系统解析器为 `com.google.android.documentsui` 的 PickActivity。Android 官方文档将此动作定义为系统文件选择器，并说明多选使用 `EXTRA_ALLOW_MULTIPLE`：[Android Developers](https://developer.android.com/reference/androidx/documentfile/provider/DocumentFile)。早期长按/逐项点击曾打开 Google Photos 预览，或未取得多选状态，不能计为选中；测试停在选图，没有启动反向任务。

使用新建且核对恰好两张文件的隔离目录后，系统全选与确认自检通过：取消返回无导入；正常回调 `RESULT_OK`、ClipData 数量 2，应用通过所授 URI 按实际返回顺序读到的第一、第二张原始字节 SHA-256 分别为 `a1c86e89e64c30d8f0135d0206daf414ce3bbdbfe43395095c04f30651a1060b`、`10e36fdb36d3a16539a893d9c59466b541ea8a3b8ac14bc6ffc738eb1aded639`，未人工重排。仅测试 APK 记录 Intent 和回调计数，不记录 URI 或图片；正式包没有该钩子。`tools/nsh-android-picker-test.sh` 用 `NSH_SERIAL`、官方 CLI/AAR 及 `TEST_PHOTOS` 复测，校验本轮私有目录与结果，生成与 APK 和图片摘要绑定的成功证明；控制器拒绝没有匹配证明的反向运行。

仅接收 Mac 测试入口为 `c5449d5903e623ac8c5702ebd880cd4590f7c3d2`，其 `core/Engine.java` blob `dc7bc3d42f070d192916b6d789fc47ac2b5c9b05`、SHA-256 `d73a30ca70787d36de69150604633c2d139a528da224cecab895d31e1edf1133`，与 Android 编入的 `40bdac9` 完全相同。`PAWKO_TEST_BUILD_ONLY=1 sh tools/build-mac-cross-test.sh` 在独立只读快照和 Cargo target 构建，仅在系统选图自检通过后以全新身份使用 `tools/nsh-android-cross-run.py <Mac测试App> <合成图目录> --reverse`；`--forward` 是另一方向，不需重做。运行前脚本核验隔离模拟器、包未安装、42615 与 reverse 空闲、私有 FIFO 权限，以及 APK/两图的选图证明；匹配 `RECEIVER_READY` 后才允许 Android 发起。

反向新轮实际配对并通过正常界面选入上述两图，Android 源任务选择第二张且交接前零写。Mac 按序输出 `LOCAL_TRANSFER_GRANTED`、`TARGET_FIXTURE_SECOND_MATCH`、`TARGET_NSH_REVIEW_ZERO_WRITES` 和 `TARGET_NSH_CONFIRM_PRESSED`；测试驱动执行一次 NSH 确认，`EXEC_RECEIPT_OK` 表示目标本机一次写及结果首图回读，其 `SYNTHETIC_MAC_RESULT_FIRST_SHA256` 与 Android 源第二张摘要均为 `10e36fdb36d3a16539a893d9c59466b541ea8a3b8ac14bc6ffc738eb1aded639`。Android 独立观察同任务 term 递增且待发 grant 清除的转移摘要、远端完成摘要，并在退出前输出 `done / writes=0 / receipt=unknown`。交接无独立执行 ACK；两个摘要各自列示，`EXEC_RECEIPT_OK` 不代表协议 ACK。本轮测试进程、测试包、合成目录、42615 及 reverse 均已回收。此为 Mac 测试客户端与 Android 模拟器，断线重连、Android 真机和双端真机尚未验证。
