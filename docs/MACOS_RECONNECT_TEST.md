# 隔离 Mac 相册接力断线观察

本入口仅在测试包使用，个人输入传输和动态模块保持关闭。`PAWKO_TEST_SELFTEST_MODE=reconnect-selftest sh tools/build-mac-cross-test.sh` 使用全新隔离身份和合成相册，验证正常登录、选择第二张、零写入，以及与 Android 共享的连接观察和单次轮次门禁正反例；输出 `PAIR_NOT_RUN`、`MAC_LINK_WATCH_NOT_RUN`、`EXEC_RECEIPT_NOT_RUN`、`RECONNECT_SELFTEST_OK`。此自检不配对、不监听，不代表发生断线或恢复。

由 Android 联测方单独协调 42615 与隔离设备，按 `MACOS_CROSS_UI_TEST.md` 的 build-only、全新身份和私有配对 FIFO 启动。控制器生成一次性 32 位小写十六进制轮次，作为 `PAWKO_TEST_ROUND` 传给 Mac、作为 `round` 传给 Android；额外设置权限 0600 的私有 FIFO `PAWKO_TEST_REVIEW_FIFO` 与 `PAWKO_TEST_CONTROL_FIFO`，每次只传一行、不记录配对值或个人内容。

Mac 使用 `PAWKO_TEST_CROSS_MODE=reconnect`，先输出 `PAIR_CONFIRMED`、`MAC_HANDOFF_PENDING`、`TRANSFER_SUMMARY_OBSERVED`、`MAC_TRANSFER_ZERO_WRITES`。控制器从本轮 Android 测试进程观察到 `ANDROID_NSH_REVIEW_ZERO_WRITES` 后，才向 review FIFO 写入 `ANDROID_NSH_REVIEW_ZERO_WRITES <轮次>`。`MAC_PEER_REVIEW_REPORTED` 只表示收到该协调消息；`MAC_TARGET_REVIEW_SUMMARY` 表示源端已收到本次任务、递增 term、对端执行、第二张、未确认和待复核摘要，且源端零写，不代替 Android 的真实控件与文件检查。

控制器必须等待两端 `MAC_LINK_BASELINE`、`ANDROID_LINK_BASELINE` 后才向 control FIFO 写入 `DISCONNECT <轮次>`。Mac 在 Link 锁内再次检查本轮原 Socket 仍属于当前已配对设备、该会话已完成同步，且同任务、term、复核状态和源端零写均未变化；单次门禁通过后仅关闭捕获的该 Socket，`MAC_DISCONNECT_REQUEST_ACCEPTED` 仅表示执行过请求，不代表实际断线。错轮、过期、重复或前置检查失败不会关闭连接。

两端复用 Android 测试提交 `247327f` 的原样 `LinkObservation`：只有原 Socket 消失、配对仍在、route 离线且 Link 报告认证后中断时，才分别输出 `MAC_LINK_DOWN`、`ANDROID_LINK_DOWN`；不同 Socket 重新认证相同设备、直连及已确认状态并且同步时间大于基线时，才分别输出 `MAC_LINK_RESTORED`、`ANDROID_LINK_RESTORED`。不是从转发规则或单纯超时推断，若错过瞬间则停止。Mac 恢复后在 Link 与 Engine 锁内重查相同任务、目标、term、复核及源端零写，输出 `MAC_SOURCE_ZERO_WRITES` 和 `MAC_REVIEW_PRESERVED`。控制器须在四个连接信号及该源端信号均来自本轮进程、Android 复核和授权仍有效后，才按 Android 的单次 release FIFO 写入同一轮次；Mac 不触发目标确认。

目标完成后，Mac 再在 Engine 锁内检查同任务、目标、term 和源端零写，输出 `REMOTE_COMPLETION_OBSERVED` 与 `MAC_SOURCE_ZERO_WRITES_AFTER`。完成摘要不是独立执行 ACK，也不能代替 Android 目标写入、结果和封面回读。每次 FIFO 最长 150 秒，中断与恢复观察各最多 3 分钟、完成最多 5 分钟；任一信号缺失、身份变化、错轮、授权拒绝、状态变化或零写不成立即停止并标未确认。实际双端、断网和真机仍未运行。

此 Mac 测试基线 `core/Engine.java` Git blob 为 `c1f803fa6990f08158010b70f602df2c958d871a`，相较 Android 测试所固定的 `40bdac9` 仅增加检查 term、版本和视图后调用现有接手的 `acceptAt`；本测试未改变 Engine。两侧 `core/Link.java` Git blob 均为 `525690b7326f30d044bb8e53c61783d454d204e1`，原样共享的 `LinkObservation.java` blob 为 `499af1a2864c938a3a2855b23b59da10e79361df`。以上源码对照和无网络自检不证明双端互操作。
