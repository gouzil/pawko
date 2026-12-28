# Android 配对控件私有流自检

2026-12-28 在工作区独立的 `pawko_nsh_test` Android 15 arm64 模拟器上执行 `tools/nsh-android-cross-control-test.sh`。设置 `NSH_SERIAL=emulator-5598`、官方 NSH 0.11.1 CLI 和 AAR 的绝对路径，使用原生 rustup 工具链、空 Rust 包装器变量和工作区构建目录；脚本核对模拟器身份及 AAR 摘要，仅安装独立可调试测试包，运行结束卸载该包。正常 APK 不包含 `CrossProbe`。

测试使用 `run-as` 建立本轮私有目录 0700 和 FIFO 0600；主机用无终端标准流发送随机合成值，进程内通过真实登录控件创建隔离身份、通过设备页打开真实配对表单、把该值填入实际配对码输入框并直接读回，随后取消，不发起网络配对。之后以合成值调用与真实配对相同的确认对话框逻辑，读取该对话框当前显示的本端值，比较不同的模拟对端值并点击“拒绝”，确认回调为 false。结果 `CROSS_CONTROL_PASS`，无值进入命令参数、普通文件、剪贴板、截图或测试输出。

首次运行先成功到达确认对话框，但因为先前已取消的表单窗口尚未从集合移除，测试误取旧窗口并以 `local confirmation display` 断言失败；改为等待“确认配对”按钮出现后重跑通过。自检不证明真实远端、真实 SAS、双客户端配对、接力、写入或回执；真实值必须从本次会话的 Android 确认对话框独立读取。

## 两轮实际客户端与只读断言

基于 `975b2c9` 的第一轮，Mac 输出 `LOGIN_READY`、`MAIN_READY`、`PAIR_CONFIRMED`、`MAC_HANDOFF_PENDING`、`REMOTE_COMPLETION_OBSERVED`，Android 输出配对确认。控制器按子串匹配时把 Android 信号错误归类为 Mac 名称，未可靠收集 Android 结果，因而停止该轮；不再重提原任务。第二轮使用全新合成身份和独立包、精确匹配修复后再试，同样看到双方配对、Mac 交接待接手和远端完成摘要，但 Android 目标回读信号未在 300 秒内到达，按超时停止；未发起反向交接。两轮目标状态、实际写入数、结果和封面均未知；Mac 完成摘要仅能表明 Mac 观察到对端完成摘要并断言本地零写，不能据此推断目标结果。两个独立测试包均已卸载，本轮 Mac 进程、42615 和 Android reverse 已回收。目标端测试包卸载后原加密状态已不可再独立读取。

只读检查 `cebf314` 与 `975b2c9` 的 grant 分支，在 step 等于 count 时会切为自动并进入执行；共享端已将其确定为默认复核需求缺陷，但本轮目标端缺少可读状态，不能把代码推测视为现场写入证明。`40bdac93b76855c8d12205d1cea523c19b46de38` 后续修复须由两端一致构建后另行验证。

新增测试包专用 `ReadEvidence` 在当前被授权的进程只读该任务的复核状态、审计写入数和可用结果，逐阶段发送无任务标识的脱敏结果；回执字段始终为 unknown，绝不从摘要推导 ACK。目标确认前断言待复核、第二张、零写；已完成或已有写入立即失败，不再补点确认。`tools/nsh-android-cross-control-test.sh` 在独立 Android 15 模拟器使用合成任务复测：待复核输出 `review / 0 / 回执未知`；另一个预先完成的合成任务输出 `done / 1 / 结果回读 true / 第二张 false / 回执未知`；缺失任务输出状态与写入 unknown。读取前后审计写数不变；三项脱敏结果及 `EVIDENCE_SELFTEST_PASS` 在进程退出和卸载之前由 instrumentation 输出。此前因测试 APK 缺少 Java 合成资源而报告 `CROSS_CONTROL_FAIL_SYNTHETIC_REVIEW IOException`，改用测试进程生成的两张合成 PNG 后通过。这是单端合成验证，不是双端现场数据。

`python3 tools/nsh-android-cross-run.py --self-test` 对信号来源、完整名称、前后缀、乱序、重复、拒绝、缺回执超时与错误合成摘要做脱敏回放；事件保留在当前进程的独立账本，Mac `REMOTE_COMPLETION_OBSERVED` 不等同 `EXEC_RECEIPT_OK`。`855b6aa` 的两个合成图片摘要和转移摘要接口已按约定接入控制器，摘要只用于比较公开合成图片。交接协议的转移与完成摘要不称为独立执行 ACK；远程控制命令的 ACK 单独处理，未观察到的独立执行回执记为缺口。Android 反向测试当前尚未接入系统选择器中的同一对合成图片，驱动在发现样例图片数量不是 2 时关闭该路径；不能用预置 12 张冒充同一对图片。断线重连与双端真机均未测。
