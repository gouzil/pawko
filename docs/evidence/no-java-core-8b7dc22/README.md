# 共用核心无 Java 路径复测

- 被测源码：`8b7dc22b99a067dd018eea7a449da7509d90f9fe`；本记录为额外文档，不改变被测源码。原有 `core/AlbumGuard.java`、`core/Engine.java` 未提交修改未使用或改动。
- 环境：macOS 27.3 (26C62)，Darwin arm64；原生 rustc 1.99.1、cargo 1.99.1；离线、锁定依赖、禁用 wrapper 和增量，独立构建及临时目录。
- 被测进程的 `PATH` 仅含临时目录中的 `env`、`cc`、`clang`、`ld`、`ar`、`as`、`ranlib`、`strip`、`xcrun`、`uname`、`sed`、`awk`、`perl` 和 `sh` 原生工具链接；`java`、`javac`、`jar`、`jarsigner`、`jcmd`、`jshell` 不在 PATH。启动环境移除名称含 JAVA/JDK/JRE/GRADLE 的变量及 `CLASSPATH`、Rust wrapper 和注入 flags；`RUSTC`、`RUSTDOC` 使用原生工具链绝对路径。没有改变全局设置或卸载本机工具链。

| 检查 | 结果 |
| --- | --- |
| `make native` | 通过，从空独立 target 编译。 |
| `make native-test` | 完整复测通过：69 单测、8 集成测试、3 编译拒绝文档测试。 |
| `cargo check --offline --locked --all-features --lib` | 通过；是编译检查，非全部实验特性的运行时测试。 |
| `cargo tree --offline --locked` | 默认 normal/build 图及 all-features/all-edges/all-targets 图均成功；Cargo.lock 和图中未发现名称含 Java/JDK/JVM/JNI/Gradle/Android 的依赖。all-targets 是依赖解析，不代表编译了 Android。 |

## 产物和限制

默认 `libpawko_album.dylib` 为 arm64 Mach-O；`otool -L` 显示它的 install name 和唯一直接系统依赖 `/usr/lib/libSystem.B.dylib`，没有 Java/JVM 动态库。默认 `.dylib` 与 `.a` 的 `strings -a`、`nm -g` 定向扫描未发现 `synthetic`、`fixture`、`mock_auth`、`NativeVault`、`NativeAlbumHost`、实验特性名称、`Java_` 或 `JNI_` 等目标标记；动态库导出 `pawko_album_binding`、`pawko_album_render`、`pawko_album_render_fds`、`pawko_album_buffer_free`。源码中模拟鉴权与访谈文件夹具使用 `cfg(test)`，实验 Vault/导入/记忆模块受对应特性限制；默认描述符导入拒绝由测试覆盖。

**不能宣称所有默认产物字面上没有实验标记。** 默认 `.rlib` 的 `lib.rmeta` 有 `fixtures`、`mock_auth`、`experimental-memory`、`experimental-native-import`、`experimental-native-vault`，以及三行含 `synthetic` 的公共文档文本；它的 9 个 `.o` 成员及 `lib.rmeta-link` 的同一目标字符串扫描无命中，`.rlib` 的 `nm -g` 目标符号扫描也无命中。这是 Rust 元数据的实际结果，不能仅凭字符串扫描证明不存在全部模拟代码或完成安全审计。

本次默认产物 SHA-256（包含本机编译路径，不承诺其他路径下字节一致）：

```text
68f986c3453d5193d63547854d9c6dce4b0c13f3b285150ffe91b1afe4ab1fab  libpawko_album.dylib
8340bf6d7e0f046376066d23adcf4c38abe092b3410a66a5fb437ecff02749bd  libpawko_album.a
9b5fc0eea24a013ea7553b80530791011da5479c20076dff0cf7d8f14adfe76f  libpawko_album.rlib
b2c1759127727387f1172f4419ba2efc96332a7012a1ab4e87ffa7d2874d28f6  Cargo.lock
```

测试日志仅规整了行尾空白；诊断与结果内容保留。 [进程采样](processes.tsv) 记录被测进程树中观察到的 PID、PPID 和可执行名，不记录用户命令参数。空目标构建观察到 82 个进程、完整测试复跑 25 个、实验特性检查 41 个，按可执行 basename（含括号形式）及 JDK 目录重新分类均无 Java/JDK/JVM/JNI 工具命中。采样约每 10 ms 一次，并依赖 `ps` 可见的父子关系；极短进程和已脱离父进程的进程可能漏采，因此这是“未观察到”，不是全进程追踪证明。机器上存在绝对路径 Java 工具的可能性没有被此 PATH 隔离消除，也未对全部第三方源码做行为审计。

[默认依赖图](tree-default.log) 和 [全部特性及目标依赖图](tree-all.log) 保留了 Cargo 原始输出；[测试输出](native-test.log)、[构建输出](native.log) 和 [特性检查](features.log) 记录命令结果。[第一次测试输出](native-test-initial.log) 中 69 单测和 8 集成通过，但隔离 PATH 未包含 `rustdoc` 导致文档测试无法启动；显式设置原生 `RUSTDOC` 绝对路径后完整复测通过。初次进程筛选曾误将临时目录名 `no-java` 当作 Java 路径，随后改为匹配可执行文件名及真实 JDK 路径分量，并保留首次采样记录重新分类；这两项均为验证夹具问题，不改源码或隐藏失败。

## 原机复测

以下仅在临时目录构建，保留全局 Cargo 缓存；`monitor.py` 只给其启动的命令构造隔离环境，不修改当前 shell 的 PATH。复测前可审阅 [监测脚本](monitor.py)。

```sh
TASK_ROOT="$(mktemp -d "$PWD/build/no-java-check.XXXXXXXX")"
mkdir -p "$TASK_ROOT/bin" "$TASK_ROOT/tmp"
for name in env cc clang ld ar as ranlib strip xcrun uname sed awk perl; do
  ln -s "/usr/bin/$name" "$TASK_ROOT/bin/$name"
done
ln -s /bin/sh "$TASK_ROOT/bin/sh"
cp docs/evidence/no-java-core-8b7dc22/monitor.py "$TASK_ROOT/monitor.py"
/opt/homebrew/bin/python3 "$TASK_ROOT/monitor.py" native
/opt/homebrew/bin/python3 "$TASK_ROOT/monitor.py" native-test
/opt/homebrew/bin/python3 "$TASK_ROOT/monitor.py" features
/opt/homebrew/bin/python3 "$TASK_ROOT/monitor.py" tree-default
/opt/homebrew/bin/python3 "$TASK_ROOT/monitor.py" tree-all
```

脚本分别运行绝对路径的 `/usr/bin/make native`、`make native-test` 和 rustup 原生 Cargo 的 `check --offline --locked --all-features --lib`；`NATIVE_TARGET`、`CARGO_TARGET_DIR`、`TMPDIR` 均在该临时目录内。检查产物可使用 `otool -L "$TASK_ROOT/target/debug/libpawko_album.dylib"`、`nm -g`、`strings -a` 以及 `ar -p ... lib.rmeta`。确认没有进程使用后只删除本次 `TASK_ROOT`，不要清理全局缓存。
