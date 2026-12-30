# N04 Android 最小授权

事项 99，Android 基线 `d3d8796d5615`。事项 77 e1279 归档的 PRD v0.9 第 21 章 N04 要求：模块申请联网和账单读取时，核对仅手填下的可用性、原生组件取数的边界和授权配置失败的加载结果。原有 Android [本地运行限制](ANDROID_OFFLINE_ENGINE_0DC.md) 和 [签名 AppView 五轮](ANDROID_SIGNED_AVD_FIVE.md) 继续按各自场景计。本轮以专属 Android 15 arm64 只读 AVD 的签名实窗，以及个人侧原 Headless 模拟分项记录。

## 来源与复跑

手填页沿用[两版签名交接](ANDROID_N01_N02_SIGNED.md#离线复跑)的 `6a87eae56ce4` 脱敏来源、NSH 0.11.1 `9b9260c` 和固定 Rust 个人层。先照该文生成 `$work/public` 的同源码现签材料。宿主与 AVD 检查当前证书窗口，官方 NSH CLI 和 Rust 检查包的签名、摘要及能力声明。Android AppView 执行验签包内源码。以下两个运行各自守卫包缺席，各自仅安装一次并退出清理。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N04_PROBE=1 \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
```

专属 AVD 启动和回收详见[隔离命令](ANDROID_P06_RESTART.md#复跑)。负例在第二次安装中使用手填版同源码和 AVD 内本轮短期测试签名，build 3 仅增两项声明。`example.invalid` 与 `/synthetic/ledger` 为合成地址和目录，按原合规手填批准配置调用 Rust 预览。独立 N04 外壳只用于触发和显示两个负例。预览和能力文本解析沿用现有 SDK 及 Rust 接口。

## 既有组件模拟

只读个人固定提交 `8659e6fff8e5` 的 `personal/evidence/task-18b884dd1b33/RESULTS.md`。使用同一私有 Git 副本归档和复跑该提交原脚本，未改测试探针、签包逻辑或个人工作区。

```sh
probe=personal/evidence/task-18b884dd1b33
git archive 8659e6fff8e5 "$probe" | tar -xf - -C "$work/repo"
PAWKO_CARGO_HOME="$PWD/build/pawko-native-929-cargo" bash "$work/repo/$probe/run.sh"
```

两个 Headless 业务进程分别收到一次 `acme.toggle` 模拟事件。HTTP、虚拟文件读取及 `pawko.ledger.read` 都返回 `ERR_ACCESS_DENIED`。HTTP 替身传输 0、账单处理器调用 0、草稿新增写入 0。虚拟文件 API 到达能力校验并拒绝，原探针未提供独立的文件系统 I/O 计数器。原首败记录按 Git 对象保留，错误类型预期为 `TypeError`，实际为 `ERR_ACCESS_DENIED`。这份复跑使用合成模型产物和模拟授权，组件事件由 Headless 注入，不计入 Android 原生组件或真实账单取数。

## Android 实窗结果

| 操作 | 结果 |
| --- | --- |
| 原 travel 回归 | 同一安装从版本 1 升级到 2，真实键入 300 元和车费零，布局变化保留本地输入。显式应用后 120／120／60 元，两次拖动守恒，重开显示 10／10／6，草稿写入仍为 12。 |
| 独立合规手填 | 本轮 N04 安装的版本 1 只开放 `pawko.split.open`、`pawko.split.update`。系统键入 275 作为对照，再键入 300；车费键入 1 再键入 0。系统拖成人 A，显示 93.10／103.45／103.45 元，共 300 元。 |
| 授权配置失败 | 在隔离宿主对已验签的手填包执行目标加载前的能力配置，故意传入格式错误的测试授权文本。SDK 返回解析错误，目标 AppView 新启动数和 SQLite 启动记录增量均为零，草稿等于操作前且无新增写入。实窗外层显示「授权配置失败，目标页未启动，原草稿保留」。 |
| 增权候选 | build 3 验签并核对时效，预览时维持原手填批准范围。Rust 返回 `capability approval mismatch`，宿主进入恢复门。增权 build 的候选、恢复意图、激活和启动记录全为零，用户授权选择未到达。隔离外层提示声明被拒绝及候选未启用。 |
| 系统强停后重开 | 同一安装和 APK 摘要，换 PID 后原版实窗视图通过健康检查。只收到一次 `open`，300 元、车费 0、9／10／10 及三份金额保持。草稿仍累计 9 次写入。 |

## 审计及范围

[脱敏轨迹](ANDROID_N04_AUTH.trace.txt)分别保留原 travel、N04 APK 和个人模拟结果。Android 首轮 N04 已通过，随后收紧测试专用条件编译中未使用的常量并完整复跑。离线签包时宿主的 `rust-objcopy` 因缺 `libLLVM.dylib` 无法剥离调试信息，签包、验签和两版加载成功。占位包 ID 的发布提醒亦保留。定向抽样包括 Rust／链接器、NSH 和 Android 打包工具。APK v2/v3、证书指纹、包摘要、DEX、arm64 原生库、SDK 依赖及 ELF 系统库均有记录。DEX 与官方 AAR 的 D8 输出相同，应用清单请求权限零项。Java/JNI 仅在官方 NSH SDK、Android 系统入口和 APK 工具范围内。

合规手填来自独立签名包。正式的增权申请选择、选择仅手填后能否继续打开同一增权包、正式授权提示入口、Android 原生取数后端与文件 I/O 计数，以及真机和真实系统授权均未验。本轮未运行个人模型推理，未连接真实账单、账户或网络。测试包、临时目录和本轮启动的只读 AVD 已回收，原 AVD、固定输入和缓存保留。
