# Mac→Android 相册断线恢复联测

两端独立测试构建使用 `1a0a1529741e8ef553e8bba1663cc5edae75893c` 只读快照的 `core/Engine.java`（Git blob `c1f803fa6990f08158010b70f602df2c958d871a`）与 `core/Link.java`（`525690b7326f30d044bb8e53c61783d454d204e1`）；双方 `LinkObservation` blob 为 `499af1a2864c938a3a2855b23b59da10e79361df`。新版 Engine 仅新增接手前 term、版本和视图核对的 `acceptAt`。相册 Rust 和页面与 cebf314 输入相同。Mac 为关闭模型的独立打包测试客户端，Android 为 Android 15 arm64 隔离模拟器，官方 NSH 0.11.1；合成身份和图片，非真机。

本轮实际信号：双方正常配对；Mac 选择的第二张合成图 SHA-256 `10e36fdb36d3a16539a893d9c59466b541ea8a3b8ac14bc6ffc738eb1aded639`。Mac 报告交接、转移摘要及源端零写；Android 独立报告待复核、第二张、零写。双方均报告已认证同步基线，Mac 仅关闭本轮 Socket 后，两端分别报告实际断线及新连接重新认证和同步恢复；Mac 恢复后报告同任务待复核与源端零写。控制器收到以上信号后经本轮私有 FIFO 单次释放；Android 真实 NSH 确认一次，确认后与退出前分别报告 `done / writes=1 / readback=true / second=true / receipt=unknown`，结果首图与 Mac 第二张摘要一致。

第一轮到原时限为止未观察到 Mac 的 `REMOTE_COMPLETION_OBSERVED` 和 `MAC_SOURCE_ZERO_WRITES_AFTER`，整轮完成摘要和确认后 Mac 零写不能算通过；退出前 Android 断言和事件顺序保存在隔离构建输出 `build/reconnect-1a0a152-result.txt`。Android 测试进程在输出结果后退出并销毁 Activity；静态代码显示退出会关闭连接，是否导致 Mac 未收到摘要尚未证实。本轮任务不重提。

第二轮为全新打包测试客户端、测试身份和合成任务，使用仅测试驱动的 completion 私有屏障：目标写完且回读后保持 Activity 与连接，控制器收到 Mac 完成摘要及确认后源端零写才解除屏障。实际顺序为：两端正常配对；Mac 交接及转移摘要、源零写；Android 待复核第二张零写；双端各自同步基线；Mac 关闭本轮 Socket；两端各自 `LINK_DOWN`，再分别 `LINK_RESTORED`；Mac 再核对待复核及源零写；控制器一次释放；Android 实际确认并报告一次写入、回读及第二张匹配；Mac 输出 `REMOTE_COMPLETION_OBSERVED` 和 `MAC_SOURCE_ZERO_WRITES_AFTER`；随后 Android 输出退出前 `done / writes=1 / readback=true / second=true / receipt=unknown`。控制器报告 `RECONNECT_FORWARD_COMPLETE`，脱敏事件保存在隔离构建输出 `build/reconnect-1a0a152-barrier-result.txt`。第二轮完成只证明本轮接收结果，不回填第一轮，也不能单凭它断定第一轮原因。

控制器本地信号回放覆盖来源、完整信号名、错轮、缺基线、乱序、重复、超时与单次释放；新版测试包也在隔离模拟器通过 `tools/nsh-android-local-gate-test.sh` 的六个 FIFO 场景和完成屏障。复测需按 `1a0a152` 的 `docs/MACOS_RECONNECT_TEST.md` 构建独立 Mac 测试包，设置 `NSH_SHARED_COMMIT=1a0a1529741e8ef553e8bba1663cc5edae75893c NSH_CROSS_BUILD_ONLY=1` 运行 `tools/nsh-android-cross-control-test.sh` 构建 Android 测试包，再运行 `python3 -B tools/nsh-android-cross-run.py <独立Mac测试包> <该包合成图目录> --reconnect`；脚本检查端口与 AVD，自建且只回收本轮测试资源。Mac 构建期间 `rust-objcopy` 因缺少 `libLLVM.dylib` 报调试信息剥离警告，编译和打包仍成功。两轮仅使用独立模拟器、测试客户端、合成身份和回环，未改变系统网络、模型服务或设备权限。交接协议无独立执行 ACK，转移与完成摘要不能称为 ACK；Android 真机和双端真机仍未验证。
