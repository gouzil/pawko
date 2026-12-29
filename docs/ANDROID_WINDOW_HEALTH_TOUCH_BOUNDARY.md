# Android 系统窗口健康与真实触摸边界

本项延续 `1d64938`、`6cb0dae` 的无 Java/JNI 约束和官方 NSH 0.11.1 固定源码 `9b9260cd8ce04e797729e424c6188f79715bce85`。2026-12-29 在专用 Android 15 模拟器 `pawko_nsh_test` 核对，未操作其他设备、系统权限、网络或原现场。

官方 `crates/nsh-platform-android/src/lib.rs` 说明 Android 的文本使用 Java `StaticLayout`，Rust 提交经 JNI 交给 Java `Mounter`；`src/view.rs` 的 `AppView` 包装 `NshView`，构造需要 `JNIEnv`、Android Context，内部保存 `GlobalRef`。官方 `AppActivity.java` 创建 `NshView` 并分发系统 `MotionEvent`，`Box.java` 承担对应视图的触摸路径。已有 `nsh-engine` 测试只消费 `MountBatch`，驱动调用 `EngineControl::dispatch_event` 发出的无障碍动作是合成事件；这些不创建或观察 Android 系统窗口，也不是系统触摸。

NDK 27.1.12297006 的 `android/native_activity.h` 提供窗口重绘与输入队列回调，但 `ANativeActivity` 是系统 `android.app.NativeActivity` 的原生侧，结构含 `JavaVM`、`JNIEnv` 和 Java Activity 对象；不能据此自动假定系统内部 Java 边界获得豁免。`onNativeWindowRedrawNeeded` 是系统要求应用完成重绘的通知，不独立证明本次 NSH 内容已真实呈现。当前未证实官方 NSH 0.11.1 存在不依赖该 Java Android 后端的完整原生挂载、文本渲染与触摸转发路径，也没有已验证的替代实现；没有另写业务 UI 或伪造窗口。

本机 SDK build-tools 35.0.0 的 `aapt2`、`zipalign` 为原生 Mach-O；`apksigner` 与 `d8` 是分别执行 `java -jar` 和 `java -cp` 的脚本。本轮只读检查它们，未启动。尚无已经验证的无 JVM APK 签名及验证链，故不能把 shell 可执行文件当可安装应用。

为防止把页面文字误当健康，`androidTest/native/nsh_model_start.rs` 在同一合成会话收到签名测试页 `Ready` 挂载文本后，使用共享 `version.status` 查询并断言仍为 `Unconfirmed`；没有调用 `finish_start(Healthy)`。复测使用 `NSH_SERIAL=emulator-5598 sh tools/nsh-native-model-start-test.sh`，须有 `docs/ANDROID_MODEL_D4C_STARTUP.md` 所列固定测试材料和离线依赖。材料的证书于 2026-12-29 02:29:55 UTC 失效；过期必须另建测试轮，不能回拨或绕过验证。该结果只是无界面引擎和测试宿主的否定性证据，不能证明实际系统窗口健康。

要完成本任务，需先解决或由主人明确调整两个边界：官方 Android NSH 的 Java/JNI 系统视图、文本和输入依赖，以及可验证的 APK 签名和安装链。之后仍须绑定同一次真实测试会话，通过可信系统窗口呈现/绘制观测而非页面自报调用 `finish_start(Healthy)`；在同一已授权页面由系统输入实际触摸三个滑块，核对三阶段权重、金额、图形和请求在途撤权。当前实际系统窗口、屏幕、手指/系统触摸、真实授权、可安装包与真机均未验证；不把先前无障碍事件或 MountBatch 数值充作上述证据。
