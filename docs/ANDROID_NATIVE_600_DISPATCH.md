# Android 原生分账接口隔离验证

固定只读输入 `600effcfd41ecc181ccfc694a28f25e41741cad0` 的 `personal`，使用原始 `page::dispatch_json`、`ExclusiveHost` 和共享授权；测试夹具只构造合成身份及私有测试数据库。执行 `NSH_SERIAL=emulator-5598 sh tools/nsh-native-personal-dispatch-test.sh`：离线、独立 target、禁用 Rust wrapper 和增量，macOS arm64 主机及 Android 15 arm64 的 `pawko_nsh_test` 模拟器原生 shell 各 1 项通过。Android 交叉编译采用 NDK 27.1.12297006 和测试构建的 `rusqlite/bundled`，并非正式应用配置。

实际断言：更新 30000 分、权重 5/10/10 返回 6000/12000/12000 分，open 读回输入；post、其他方法、4097 字节及坏 JSON 拒绝；撤销写授权后尝试不同输入被拒，显式恢复和重新授权后读回原输入。结果仅验证 Rust 库与测试宿主，不验证视图生命周期、真实系统权限、用户身份或并发撤权。

尚无符合无 Java 约束的官方 NSH Android 承载和已验证的无 Java APK 签名方案；本次未验签包、未执行 begin_start/finish_start、未运行签名页面和实际触控回调，也未生成 APK 或测试真机。原生内存渲染和丢回执核对证据分别见 `ANDROID_NATIVE_8D04_EVIDENCE.md`、`ANDROID_NATIVE_253_RECONCILE.md`，不代表实际相册文件导出或 P03/P04 通过。
