# P08 独立手机与 Mac 隔离进程

只在显式实验特性的调试构建中运行。一个安装号对应一个固定合成任务，双方各有独立私有目录，所有进程只通过宿主转交的标准流通信。旧单测子进程入口保留父 PID、目录和 EOF 检查，不供外部宿主启动。正式包无新增入口。

## 两端启动

在同一固定提交的仓库根目录，用原生 Rust 工具链、无 Java 的白名单 PATH 和独立空目标。示例中的 TARGET 为本次复测专用绝对路径。宿主先建立属于当前用户的临时目录，权限 0700，TMPDIR 指向该目录。两端可用不同目录，同一角色重启要复用原目录和同一组 32 位小写十六进制随机标识 RUN。每个新场景换新标识。

```sh
TC="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin"
env -u RUSTC_WRAPPER -u RUSTC_WORKSPACE_WRAPPER CARGO_INCREMENTAL=0 RUSTC="$TC/rustc" CARGO_TARGET_DIR="$TARGET" "$TC/cargo" build --offline --locked --manifest-path shared/album/Cargo.toml --features experimental-p08-fixture --example p08-isolated
BIN="$TARGET/debug/examples/p08-isolated"
/opt/homebrew/bin/python3 shared/album/tests/p08_host.py "$BIN"
```

独立宿主参考 [p08_host.py](../../../shared/album/tests/p08_host.py)。每次调用启动一个进程，参数为 `"$BIN" phone "$RUN"` 或 `"$BIN" mac "$RUN"`。同一角色同一安装串行调用。Android 由平台在隔离环境用已有原生目标和链接器对同一 example 加 `--target aarch64-linux-android`，可按 `adb -s "$SERIAL" shell -T "TMPDIR=$PRIVATE $ANDROID_BIN phone $RUN"` 启动。只用宿主事先验证的私有目录和可执行路径。Mac 本地进程接收转交的 frame。此处仅实测本机原生进程。两个角色均不启动另一端，也不连接网络。

stdin 每进程一条 UTF-8 JSON 加 LF，JSON 最多 4096 字节，建议整行含 LF 控制在 4096 字节内。写完 LF 即 flush，支持保持 stdin 打开并等待响应。stdout 成功仅一条 JSON 加 LF。stderr 独立收诊断，禁合并到协议流。退出 0 按 status 处理，2 代表坏帧、角色或状态不符，73 代表模拟真实写后丢回执，stdout 为空。其他非零、超时、无完整行或断流均按未知处理。勿自动批准、重传或补写。

## 逐次调用

| 角色 | 请求 | 结果与宿主下一步 |
| --- | --- | --- |
| phone | `{"action":"inspect"}` | offer 给出 task、operation、executor、package、interface、version、required、cover、installed_locally。Mac 专属画册，第二张封面。 |
| phone | `{"action":"deny"}` 或 `{"action":"revoked"}` | 分别模拟拒绝和批准后转移前撤权。denied 无 frame，零提交。 |
| phone | `{"action":"send"}` | 仅显式同意两个指定文件后调用。先持久化 Submitted 再返回 submitted。宿主取原样 frame 对象转交 mac receive。发送进程立即退出，未等后续回执。 |
| mac | `{"action":"receive","frame":F}` | 返回 review 与 review 字符串 R。只持久化待确认任务和加密选择，零导出。 |
| mac | `{"action":"reject","review":R}` | denied 持久拒绝，旧批准无效。 |
| mac | `{"action":"approve","review":R}` 或 `{"action":"approve-loss","review":R}` | 仅 Mac 独立显式批准后调用一种。正常 written，故障模式写完回读退出 73。重送旧批准或素材不执行第二次导出。 |
| phone | `{"action":"recover"}` | 重启读取受保护记录。pending 只含查询 frame 和计数，同安装重复 send 同样只查询。已保存 verified 直接返回已核对回执。 |
| mac | `{"action":"query","frame":F}` | F 来自 pending。unknown 保留待核实。verified 通过原操作、摘要与受保护读取确认，带回执 frame，零新增导出。 |
| phone | `{"action":"accept","frame":F}` | F 来自 verified。校验匹配后持久化 verified，重复接受同一回执幂等。 |

F 代表原 JSON 对象，R 代表返回的 JSON 字符串。传输及查询 frame 包含 install 和标准 Base64 的 wire，按原值中继。回执 frame 绑定安装、任务、操作、执行端及本例固定结果摘要。文件许可绑定来源、任务、目的实现与文件，Mac 审核标识绑定本次安装、任务、操作、执行端及预览摘要。显式动作由测试宿主模拟，两端固定数据、密钥和摘要公开，无法认证真实对端。同一安装不得清空、替换或回滚状态目录。发出前持久化与中继交付之间若断开，持续核对可返回 unknown。实际平台还需可信配对、系统身份和权限、认证传输、安全密钥及独立防回滚状态。
