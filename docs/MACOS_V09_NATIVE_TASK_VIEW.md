# Mac v0.9 三入口和只读任务索引

本地实验依赖共用提交 `be0a77794e524e48b7279675fd4d941ef734896c` 和官方 NSH 0.11.1。正式应用默认 Locked：尚无可信本机解锁会话、素材授权、受保护密钥、独立防回滚依据和认证索引提供方；没有注入测试身份或密钥，也没有启用正式相册写入或动态加载。

M01：隔离打包应用实际打开主窗 B、从状态菜单 A 收起和重开，并按需打开侧栏 C；首页无常驻输入框。测试专用 Rust Host 将五状态投影到三入口，真实 NSH 任务控件显示进行中和待确认。测试写侧在独占 NativeVault 用绑定 checkpoint 建立合成索引，删除合成正文后，读侧仅持只读元数据文件、独立测试密钥和模拟 HeadReader，通过 View 的调用期 ReadPermit 读取状态、进度及第二张封面。认证空记录显示 Empty；缺失、损坏、旧 Head、Pending 显示 Unavailable。锁定和无权在读索引前拒绝，切身份、撤权及读中失效后清除显示并拒绝旧页面回调。平台身份、授权、Head 和生命周期事件为合成或模拟，不证明真正系统锁屏与跨进程防回滚。

M02：隔离测试的 NSH 相册页面选择第二张并完成内存渲染；确认仍被拒绝且零写，系统选择面板取消和模拟迟到回调被验证。它不证明正式任务的封面持久化、受保护文件导出或结果交付；这些仍需真实授权和宿主接线。

M03：正式的主对话、原话、子任务草稿、任务切换及重启恢复尚无可信存储和会话接线；没有在正式包注入测试草稿。真实录音、播报、双端设备和真人授权均未测试。系统会话退出通知已接清除路径；本轮未实际锁屏，也未证明全部锁屏事件。

## 复测

准备只读的官方 NSH 0.11.1 源码和 CLI，以及包含已校验依赖的独立离线 Cargo 缓存；使用原生 rustup 工具链。以下路径均应指向本轮私有目录：

```sh
env PAWKO_NATIVE_BUILD_ROOT="$TEST_ROOT/runs" CARGO_HOME="$TEST_ROOT/cargo" HOME="$TEST_ROOT/home" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" \
  RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" sh tools/test-mac-native.sh
```

脚本离线构建独立签名的正式包和测试包，限制网络及 Java 工具执行，检查正式二进制不含已知测试入口和夹具，再在测试包操作 AppKit 与 NSH 控件。预期 `NATIVE_TASK_VIEW_NSH_PASS`、`NATIVE_TASK_VIEW_PASS`、`NATIVE_LOCKED_SESSION_PASS`、`NATIVE_WINDOW_PASS`、`NATIVE_NSH_RENDER_PASS`、`NATIVE_PANEL_CANCEL_PASS`、`NATIVE_PANEL_STALE_PASS`、`NATIVE_PROCESS_PASS` 和 `NATIVE_STORAGE_PASS`。进程树采样不是全面审计；执行限制和产物检查另行提供约束。

本轮 be0a777 测试通过；此前 fc9540a 只验证合成内存 Host，不能计为索引结果。最初将进程监视器也置于沙箱时 `/bin/ps` 报 EPERM，调整为仅构建和被测进程置于沙箱后重测通过。构建期间 rust-objcopy 因缺少 libLLVM 无法剥离调试符号，构建、签名和上述测试仍成功；不代表生产签名或系统授权完成。
