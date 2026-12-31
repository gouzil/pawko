# Android 原生相册 ABI 与 NSH 边界

使用共用只读提交 `8d04adcc63b115e1c328f0b5f63886bf3e734c09` 的 `shared/album/include/pawko_album.h` 和 Rust 实现；不合并共享分支，不接旧宿主。编译使用系统原生 rustup Cargo/rustc 绝对路径、离线锁定依赖、独立 target、禁用所有进程包装器和增量。主机 macOS arm64 的 Rust 库 14 项单测通过，其中同步写入是共享库自己的合成临时文件契约测试，不是 Android 文件导出。

`androidTest/native/album_abi_test.c` 是只调用共用 C ABI 的测试调用者，素材为两张独立合成 PNG。主机 C 进程和 Android 15 arm64 独立模拟器的原生 shell 进程分别输出 `NATIVE_ALBUM_ABI_PASS layouts=2 cover=2 boundary=6MiB frees=3`：从 `pawko_album_binding` 读取两种真实注册信息；分别以第二张为封面渲染并检查实际首图次序和布局；拒绝错误接口版本、未知包、空指针、0/61 张、非法封面及超过 6 MiB，检查恰好 6 MiB 可渲染；三个成功缓冲各调用一次 `pawko_album_buffer_free`。边界样本附加零字节，仅测试当前接口的长度限制；当前实现只识别文件签名，未完整解码图片。未做内存泄漏仪器检查。测试不接受页面字段，未处理私人数据。

复测：仓库根运行 `NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-abi-test.sh`。脚本核对模拟器 AVD 和 ABI，将固定提交导出到新的工作区构建目录，先运行 Rust 单测和主机 C 调用，再用 NDK 27.1.12297006 交叉编译 AArch64 原生可执行文件；仅通过原生 adb 推送到本轮新建的 `/data/local/tmp` 子目录，在模拟器原生 shell 执行后回收该测试文件和目录。它不安装 APK，不触碰系统权限、网络配置或 42616；工作区构建产物保留。最近一次输出目录为 `build/native-album-8d04.Q7DNmN`。

`pawko_album_render` 只返回内存缓冲，不创建任务、不核实调用者授权、不持久化、不写文件，也不是一次导出。C ABI 没有任务句柄、可信存储、写入或恢复查询接口；共享 Rust 的 `execute_fenced_write` 有同步 trait 契约，但真实 Android 宿主、文件与权限绑定尚未接入。P03、P04、P08 不得据此判通过。

## NSH 与系统边界

现有官方 NSH 0.11.1 源码固定为 `9b9260cd8ce04e797729e424c6188f79715bce85`。`crates/nsh-platform-android/src/view.rs` 的 Rust `AppView` 持有并包装 `NshView`，构造需要 `JNIEnv` 和 Android Context；`src/lib.rs` 与 `src/host.rs` 说明文本、挂载和输入依赖 Android 视图与 JNI，官方 `AppActivity` 创建 `NshView`。`nsh-engine` 有平台无关的 `MountSink` 抽象，但在该版本没有发现已可用、满足本约束的 Android 原生渲染与输入后端；抽象不等于完整 NSH 宿主，也没有另写替代业务 UI。Android 系统自带 NativeActivity/NDK 回调和 AAudio 等能力不代表系统内部 Java 入口已获豁免，且尚未证明可直接承载官方 NSH。

本机 NDK clang、SDK 的 `aapt2`、`zipalign`、`adb` 是原生工具；SDK 35 的 `d8` 与 `apksigner` 脚本分别执行 Java，官方 NSH Android 打包路径也调用它们。当前限定目录中未发现经验证、无 JVM 的 APK 签名和验证方案；没有安装新工具、预生成字节码或自行实现签名。实际 NSH 页面交互、可安装且验签的无 Java APK、正式授权、模拟器应用及 Android 真机均未验证。早先依赖 Java 的 99ae531 和 3d06383 作为历史证据保留，不代表当前无 Java 路径。

本分支的旧 Android、设备与相关 Java 构建测试入口已在入口处暂停，原内容保留；`make` 默认仅显示原生测试入口，旧目标拒绝执行，`tools/model.py` 的旧测试模式拒绝，独立默认模型路径不运行。当前不启用正式动态加载和个人账目传输。尚有此前未提交的 JNI 试验材料与配置保留在工作区，未执行或纳入本提交。
