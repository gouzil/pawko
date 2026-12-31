# PR 1 首次会话创建与普通预览复验

在 `3e3d7744ee1a3fb0502c2d6050477c0be196ee7e` 复现两条缺口。干净安装的会话创建派发一次后停在 `chat_claimed`，受保护预览报 `protected head unavailable`，同应用的普通预览和准备均报 `conversation build authority unavailable`。普通草稿另一个请求的合法 build 4 包和摘要传给旧 ID 后，旧请求增加 1 条候选，增加 0 条启用。[N08 原始失败记录](RESULTS.md) · [错配原始记录](../task-70ef976bdaa5/RESULTS.md)

- [受保护激活](../../shared/src/experimental_activation.rs)移植本地 `ca6ab0fa` 的首版初始化、独立批准及显式确认。无零号 Head 历史时不写候选，有批准回执但尚未确认时不能准备。默认适配器继续拒绝首装批准。
- [会话队列](../../shared/src/conversation.rs)和[重开](../../shared/src/recovery.rs)用已确认首版作为后续离线改版的基版。会话票据绑定新请求，已有页面的读取票据绑定已安装请求，两个票据必须同用户、设备、页面和应用。严格匹配当前基版且尚未产生候选、交接、尝试或启用记录的待办可以与旧页同时存在。出现已发布的后继批准时，旧页仍按原规则停止重开。
- [普通草稿宿主](../task-d4c94dd59161/native/tests/offline_model/draft_preview.rs)复用本地 `10cb333`，在列表选择、旧候选重试、撤回和恢复的调用处核对请求、票据范围、来源、当前基版及独立记录的签名构建产物。底层普通预览仍依赖宿主提供对应的构建证明。回归范围参照本地 `80b25f6`。

## 当前回归结果

| 回归 | 实测 |
| --- | --- |
| 共享库默认与实验配置 | 每种配置 17 个单测、6 个授权重放测试通过，失败 0 |
| 需要夹具的六项 | 每种配置 6/6，包含独占接管、三项交接、并发恢复及旧页版本围栏。缺夹具和过期证书两个负对照均退出 101 |
| 启动失败已有回归 | 每种配置 1 个顶层测试，涵盖失败、未确认、回执写入失败、围栏写入失败、迟到回调五个合成场景 |
| 普通草稿宿主 | 30 个 Rust 测试进程、3 次独立 Python 重开通过。两条旧待办保留，旧请求新增候选、启用及草稿写入各 0。另一个正常安装的 build 4 启用 1 行，重复返回 false |
| 普通草稿负对照 | 同任务、同来源、不同请求的混配在写入前被拒。缺记录及错误请求、批准范围、来源、基版、目标、版本、包摘要共 8 组，7 张业务表快照均一致 |
| N08 连续验收 | 1 个顶层集成测试通过，95.00 秒。首版与改版各派发模型一次，分别 2 次（含 1 次格式纠正）和 1 次模型响应。NSH 构建成功 3 次，失败 1 次（TS1109）。首版、改版启用各 1 行，第三版启用 0 行 |

N08 回读的 SQLite 完整性为 `ok`。请求 5 行、候选 3 行、启用 2 行、当前版本 1 行、健康启动 5 行、交接 3 行、待恢复意图 1 行。当前仍为 build 2，信任下限 2。独立接受历史为初始化 0、首版 1～3、改版 4～6、第三版批准 7。第三版构建失败时请求仍是 `chat_claimed`，候选和启用均为 0，原 build 2 真实 Headless 可重开。第三版后续另有合法构建及独立批准，撤启用票后仍保留准备中的意图，两个重开入口均拒绝。两条普通旧待办仍是 `pending`，最后保存标题为「旅行分账（离线草稿）」，输入权重为 `[4,7,7]`，金额合计 30000 分。

一次回归的绝对输出路径超过 macOS Unix 套接字长度，并发恢复夹具失败。缩短输出路径后完整重跑，计数取自通过的运行。工具链剥离调试信息时提示缺 `libLLVM.dylib`，受影响二进制已实际执行通过。

## 复跑

在仓库根目录执行。设置 `PAWKO_CARGO_HOME` 指向包含锁定依赖的可用离线缓存。保持原模型、工具和固定构建输入的校验值。普通预览、签名夹具和围栏复用原 `build/task-d4c94dd59161-live3` 及 `build/task-e51875c811f2-{output1,output2,signed}` 合成输入。在独立工作树可为它们建立只读用途的引用。用本机已有的固定 `llama-server` 和 MiniCPM-o 4.5 Q4_0 GGUF 分别设置 `PAWKO_OFFLINE_SERVER`、`PAWKO_OFFLINE_MODEL`。N08 入口会校验摘要和 NSH 源码版本。

```sh
mkdir -p build
job=$(mktemp -d /private/tmp/p1.XXXXXX)
personal/evidence/task-6b1e4c0a9d27/run.sh "$PWD/build/pr1-n08"
personal/evidence/task-70ef976bdaa5/run.sh "$job/preview"
personal/evidence/task-068da8869f93/run.sh "$job/s"
```

共享库全目标、版本围栏和启动回归沿用拒绝 IP 和 Java 工具链的 macOS 沙箱。围栏用原构建的两个 `bundle.js` 和首版 `capabilities.json`，摘要分别为 `6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9`、`4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc`、`03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc`。

```sh
export CARGO_HOME="$PAWKO_CARGO_HOME" CARGO_TARGET_DIR="$job/s/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
toolchain=$(dirname "$(rustup which --toolchain stable rustc)")
export PATH="$toolchain:/usr/bin:/bin:/usr/sbin:/sbin" RUSTC="$toolchain/rustc"
export PAWKO_FENCE_SOURCE="$job/source"
mkdir "$PAWKO_FENCE_SOURCE"
cp build/task-d4c94dd59161-live3/output-1/build/bundle.js "$PAWKO_FENCE_SOURCE/bundle-1.js"
cp build/task-d4c94dd59161-live3/output-2/build/bundle.js "$PAWKO_FENCE_SOURCE/bundle-2.js"
cp build/task-d4c94dd59161-live3/output-1/build/capabilities.json "$PAWKO_FENCE_SOURCE/"
export PAWKO_SAFE_BUNDLE="$PAWKO_FENCE_SOURCE/bundle-1.js"
export PAWKO_SAFE_CAPABILITIES="$PAWKO_FENCE_SOURCE/capabilities.json"
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
manifest=personal/shared/Cargo.toml
for mode in default experimental; do
  set --
  startup=startup-test
  if [ "$mode" = experimental ]; then
    set -- --features experimental-build-activation
    startup=startup-test,experimental-build-activation
  fi
  /usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" "$@"
  PAWKO_FENCE_DIR="$job/f-$mode" /usr/bin/sandbox-exec -p "$sandbox" \
    cargo test --offline --locked --manifest-path "$manifest" "$@" --test version_fence \
    old_view_after_upgrade -- --ignored --exact --nocapture --test-threads=1
  PAWKO_STARTUP_DIR="$job/u-$mode" /usr/bin/sandbox-exec -p "$sandbox" \
    cargo test --offline --locked --manifest-path "$manifest" --features "$startup" \
    --test startup_failures startup_failures_and_recovery -- --ignored --exact --nocapture --test-threads=1
done
```

## 夹具与范围

原 N08 的 SQLite 完整性通过，包含合成用户、设备和应用。三个合成候选 BLOB 与旧签包逐字节一致，数据库和签包只用于保存现场输出，复跑会新建数据库和重新签名。移除了这些副本、公开根和成功编译日志。保留旧摘要、数据库回读、Head 记录和失败日志。其余六个历史合成签包用于原交付记录，予以保留。锁文件无变化。

模型只走独立本机回环，使用合成输入。NSH 在原禁网、只读根、非 root 容器中构建，真实 Headless 网络隔离。没有接入真实账号、真机、原播报或 42616，也没有使用 Java/JDK/JVM/JNI 或引入 OpenUI。正式宿主、外部构建服务、平台信任锚和真实授权均未验。
