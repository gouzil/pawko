# 隔离 Mac 客户端 UI 联测入口

这是仅供测试包的进程内用例，不是正式应用的远程控制接口。它以全新身份进入正常登录界面，通过 Swing 登录控件、实际文件选择器、原生任务按钮、正常确认对话框及 NSH 无障碍按钮执行；不注入现存进程、不直接写任务状态、不更改业务授权。测试口令在进程内随机生成，不输出也不保留在证据中。正式 `pawko.Pawko` 及正式原生窗口不含这些测试入口。

根据 `MACOS_NSH_V08_ACCEPTANCE.md` 先指定官方 NSH 和隔离 Cargo 环境，并使用不含共享包装器的进程 PATH。运行 `sh tools/build-mac-cross-test.sh` 会构建独立测试包并执行不配对、不监听的本地自检；自检包含私有 FIFO 流式传递和普通文件拒绝检查；通过只说明登录、主窗、合成图选择、创建任务、NSH 待确认及确认控件和本机回读路径，不是目标设备真实接手。它输出 `PAIR_NOT_RUN` 和 `EXEC_RECEIPT_NOT_RUN`，不代表双端通过。

准备联测时由 Android 联测方确认独立设备、数据目录和 42615 无冲突；不要在现场实例使用。运行 `PAWKO_TEST_BUILD_ONLY=1 sh tools/build-mac-cross-test.sh` 只构建全新测试包，输出包位置和合成图片目录，不启动进程或监听。每次测试重新构建全新包及数据目录；不要使用自检已创建身份的包。然后建立一次性私有通道：

```sh
umask 077
TEST_CHANNEL_DIR=$(mktemp -d "${TMPDIR:-/tmp}/pawko-pair-ui.XXXXXXXX")
mkfifo -m 600 "$TEST_CHANNEL_DIR/code" "$TEST_CHANNEL_DIR/mac-sas" "$TEST_CHANNEL_DIR/peer-sas"
```

令 Android 测试客户端先准备读取 `code` 和 `mac-sas` FIFO；Mac 进程只向这两个 FIFO 写入一次配对码及其窗口显示的校验值，不能打印、记录到日志、报告或普通文件。Android 必须独立读取自己的实际确认界面，向 `peer-sas` FIFO 写入自己显示的校验值，而不是回写 Mac 发出的值。Mac 用精确比较后才点击正常配对确认对话框；不一致、通道不是权限 0600 FIFO、对端不响应或超时即拒绝/停止。FIFO 是单次流式通道，双方进程不得将内容保存在证据或聊天中。

使用构建时输出的包和图片目录，在协调方确认可以启动后直接执行（路径由联测方在当前会话赋值）：

```sh
PAWKO_TEST_CROSS_MODE=cross \
PAWKO_TEST_PHOTOS="$TEST_PHOTOS" \
PAWKO_TEST_CODE_FIFO="$TEST_CHANNEL_DIR/code" \
PAWKO_TEST_SAS_FIFO="$TEST_CHANNEL_DIR/mac-sas" \
PAWKO_TEST_PEER_SAS_FIFO="$TEST_CHANNEL_DIR/peer-sas" \
"$TEST_APP/Contents/MacOS/Pawko"
```

按顺序等待脱敏信号：`LOGIN_READY` 表示登录页控件就绪，`MAIN_READY` 表示创建测试身份后原生主窗已报告就绪；`PAIR_CONFIRMED` 表示双方校验值一致、正常对话框确认且连接建立，失败为 `PAIR_REJECTED`。Mac 选择第二张合成图后从实际任务卡确认交接，`MAC_HANDOFF_PENDING` 表示本机等待接手；`TRANSFER_SUMMARY_OBSERVED` 表示同一测试任务、已发起交接和递增 term 下收到对端摘要并清除本机待发 grant，是所有权转移的间接观察，不是独立 ACK；`REMOTE_COMPLETION_OBSERVED` 仅表示本机观察到对端完成摘要且本机写入为零，目标设备的实际写入、原图与结果字节及 ACK 仍须 Android 侧核验。Android 向 Mac 交接另一任务后，Mac 经实际确认窗口接手；`LOCAL_TRANSFER_GRANTED` 表示本机已处理对应递增 term 的接手 grant。本轮目标任务应保持待复核；`TARGET_NSH_REVIEW_ZERO_WRITES` 表示 NSH 容器已显示待确认、封面为第二张且目标零写，`TARGET_NSH_CONFIRM_PRESSED` 表示测试通过 NSH 页面无障碍控件触发了确认。若未观察到待复核则停止，不将自动写入当作通过；`EXEC_RECEIPT_OK` 表示本机实际写入一次，`Engine.result` 完成摘要核实，结果回读的首图与本机接收到的第二张一致；该名称不表示已观察到对端 ACK，也没有独立证明 Android 原始第二张与接收副本一致。超时或失败输出 `REMOTE_RECEIPT_UNCONFIRMED` / `EXEC_RECEIPT_UNCONFIRMED`，不推断执行成功。

FIFO 单次读写最长等待 150 秒，配对核对最长 3 分钟，每方向等待最长 5 分钟；任一方向缺少实际接手、目标写入与回读、原图比对或对端回执时必须分别记录未确认；任何未就绪、身份不符或授权拒绝均应停止，保留脱敏失败阶段，由联测方协调重试，不复用原身份、现场端口或服务。本入口目前只完成本机自检，真实配对、两方向接力与 Android 接口对接仍未测；模拟器结果也不能当成双端真机结果。


测试包只接受与其内置合成资源逐字节一致的两张图片；Android 方向也应使用构建入口输出的同一组 1.png / 2.png 合成图。Mac 收到的第二张必须先逐字节等于这份已验证合成图，否则拒绝输出结果摘要。`SYNTHETIC_MAC_SECOND_SHA256` 是本机文件选择器选择的合成第二张，经本机封面回读一致后计算的 SHA-256；`SYNTHETIC_MAC_RESULT_FIRST_SHA256` 是接手后从实际结果首图解码计算的 SHA-256。Android 联测方分别将前者与 Android 结果首图摘要、后者与 Android 原合成第二张摘要比较；这些值仅对应合成测试图，不输出原图或身份。`CoverEvidenceTest` 包含正确/错误封面和不同任务、term、待发 grant 的正反断言。

协议的独立 `ack` / `receipt` 用于远端控制命令和全停/静音，按命令标识匹配；相册交接的 `need`、`provide`、`grant` 及执行摘要并不产生一个可按 offer 匹配的独立执行 ACK。因此不能把 `TRANSFER_SUMMARY_OBSERVED`、`LOCAL_TRANSFER_GRANTED` 或结果摘要称为独立执行回执；需要的两端 ACK 若未出现，应单独标记未验证。

## 仅接收 Android 发起任务

`PAWKO_TEST_SELFTEST_MODE=receive-selftest sh tools/build-mac-cross-test.sh` 在全新隔离包中验证正常登录、独立校验两张内置合成图、无前向任务；按序输出 `LOGIN_READY`、`MAIN_READY`、`RECEIVER_NO_LOCAL_TASK`、`PAIR_NOT_RUN`、`RECEIVE_NOT_RUN`、`EXEC_RECEIPT_NOT_RUN`、`RECEIVE_SELFTEST_OK`。该模式不创建任务、不配对、不监听，也不代表成功接收。

由 Android 联测方协调网络与 42615 后，按前述 build-only 及全新 FIFO 流程启动，唯一改变为 `PAWKO_TEST_CROSS_MODE=receive`。Mac 顺序输出 `LOGIN_READY`、`MAIN_READY`、`RECEIVER_NO_LOCAL_TASK`、`PAIR_CONFIRMED`、`RECEIVER_READY`；只有收到最后一个信号后 Android 才发起并交接独立合成相册。Mac 按现有真实接手与授权对话框完成同一任务的递增 term 检查，依次输出 `LOCAL_TRANSFER_GRANTED`、`TARGET_FIXTURE_SECOND_MATCH`（确认前验证本机接收副本第二张等于独立校验合成图）、`TARGET_NSH_REVIEW_ZERO_WRITES`、`TARGET_NSH_CONFIRM_PRESSED`、`SYNTHETIC_MAC_RESULT_FIRST_SHA256` 和 `EXEC_RECEIPT_OK`。后者只表示同任务本机写一次及结果首图回读，仍需 Android 将结果摘要与发起端第二张比较；它不是独立协议 ACK。

上述配对码与校验值 FIFO 方向、私有权限和 150 秒超时不变，配对等待最长 3 分钟，任务等待最长 5 分钟。缺少信号、身份或校验不符、授权拒绝、接收版本不匹配、封面不匹配、未复核或已有写入均停止；失败输出相应 `PAIR_REJECTED`、`EXEC_RECEIPT_NOT_RUN` 或 `EXEC_RECEIPT_UNCONFIRMED`。只应将真正完成的信号计入证据，任何未进行的接收不报告成功。

该测试入口所用 `core/Engine.java` 与已交接的 `40bdac93b76855c8d12205d1cea523c19b46de38` 内容相同，Git blob 为 `dc7bc3d42f070d192916b6d789fc47ac2b5c9b05`；没有为测试改动任务状态或授权。接收端真机联测尚未运行。
