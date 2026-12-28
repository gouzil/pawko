# Android 隔离 ExclusiveHost JNI 验证

`tools/nsh-android-service-test.sh` 在工作区独立 `pawko_nsh_test` Android 15 arm64 模拟器运行，测试包 `local.pawko.nshservice` 无网络或其他系统权限。源码只读导出 `6f2afd2ada482c87462a531c29c3415c37826852` 的 `personal/shared`、`personal/trust`、策略和分账，`exclusive.rs` SHA-256 为 `2f12200d6f8045ab8bfbcac810f203e9206930f2647a8c0e6a6c89735ba34393`；使用原生 rustup、NDK 27.1.12297006、独立 Cargo/target 和空包装器变量，JNI 链接内置 SQLite。设置 `NSH_SERIAL=emulator-5598`，准备该工作区独立 Cargo 依赖缓存及 `build/nsh-host` 的本地测试签名材料后运行脚本；它拒绝替换已安装测试包，结束仅卸载本轮包。

测试专用首装步骤对新私有目录显式创建一次 lock 并调用共享 `Service::initialize`，已有文件时拒绝再初始化；这是受控夹具的初始化调用，不是旧库回退或生产安装证明。之后所有业务操作仅在持有 `ExclusiveHost` 时通过 `execute`，先 acquire、显式 recover 再由宿主授予测试作用域，JNI 参数无页面提供身份或设备。脚本结果 `EXCLUSIVE_JNI_PASS`：未经 recover 的执行拒绝；合成 300 元 2/2/1 的共享 Rust 计算为 120/120/60；同一草稿重复入队仅一条；另一个 Android 合作进程同时 acquire 及执行均拒绝；撤权后持有票据和后续写入拒绝，恢复后旧票据仍拒绝；重新授权后原输入仍在；切换测试身份后旧票据拒绝、新身份读到自己的默认值；同进程释放并重新 acquire 后旧票据在恢复前后均拒绝，重新授权后原输入仍在。

脚本随后 force-stop 独立测试包，以同一未清空私有库启动新进程，确认 acquire 后未 recover 不能执行，显式恢复和重新授权后仍读回 120/120/60，输出 `EXCLUSIVE_JNI_RESTART_PASS`。这是 Rust/JNI 和两合作进程的测试夹具；没有运行 NSH 分账页面或验签原包，没有模拟 Android 正式登录、系统权限或在途非数据库副作用，也没有测试强制撤权事务落盘失败。旧许可跨进程无法作为 Java 对象保留；上述旧票据重开检查在同一进程进行，新进程检查的是恢复前拒绝和数据持久。锁是合作式 advisory 锁，不能证明对绕过 API 的进程、目录篡改、平台受保护身份或回滚锚的防护；正式动态加载保持关闭。
