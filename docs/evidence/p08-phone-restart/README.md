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

F 代表原 JSON 对象，R 代表返回的 JSON 字符串。传输及查询 frame 包含 install 和标准 Base64 的 wire，按原值中继。回执 frame 绑定安装、任务、操作、执行端及本例固定结果摘要。文件许可绑定来源、任务、目的实现与文件，Mac 审核标识绑定本次安装、任务、操作、执行端及预览摘要。显式动作由测试宿主模拟，两端固定数据、密钥和摘要公开，无法认证真实对端。同一安装不得清空、替换或回滚状态目录。只处理本机受信测试中继转发的回执，固定公开摘要无法独立证明消息来源。发出前持久化与中继交付之间若断开，持续核对可返回 unknown。实际平台还需可信配对、系统身份和权限、认证传输、安全密钥及独立防回滚状态。

## 隔离复测记录

执行入口固定在 `ef2b42a4f4fecb4daded63b4cf3ea54eedb59344`，外部宿主断言固定在 `93d7a44c43e0c23a74447fc455a8448b091f96e0`，基线为 `9eab52116dbfd06c82de24f635a3223249259128`。本轮两个角色均为同一台 Apple Silicon 主机的独立 Rust 进程，Python 仅转交单帧和检查结果。参见 [逐进程记录](outside.txt) 和 [原有本机管道复测](p08.txt)。

| 场景 | 执行与断言 |
| --- | --- |
| 拒绝、传输前撤权 | 两个独立安装各 0 次提交、0 B 文件、0 次接收和 0 份输出。第三张未许可图片未进入任何发送帧。 |
| 待确认与拒绝 | 新进程 receive 只保存待确认，错误 review 被拒，批准前查询未知。reject 后同一 review 再批准仍被拒，0 份导出。 |
| 写后未回执 | 手机 PID 32086 先加密保存 Lease 的任务、执行端、操作和预期摘要，输出 1 个素材帧后退出。Mac PID 32092 已写并读回，退出 73。手机 PID 32095 打开原记录读到 pending。此时源图目录已改名离线。 |
| 重启核对 | approve-loss 主场景只提交 1 次，Mac 只接收素材 1 次。两张 PNG 共 138 B，内层交付 605 B。批准前查询 1 次，失联后核对 2 次，每次内层查询 109 B，素材与新增提交均 0。恢复第一次核对原操作 1 次，重复时 0 次，两次均经读取许可解密核对且新增导出 0 次。重绑与核对检查点允许写入任务元数据。 |
| 一份可读结果 | 正常批准和写后退出各用独立安装，每个安装只有 1 个 979 B 密文输出，核对前后 inode 与密文字节一致。执行端解密回读 947 B HTML，蓝图在红图之前，封面为第二张，每图仅一次。结果摘要 `9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20`。错误摘要被拒，重复接受正确回执及再次启动均返回同一结果。 |
| 待核实 | 宿主丢弃首次提交帧，或移除本轮合成导出，查询均返回 unknown。重复 send 只返回 pending 查询帧，未补发或补写。破损手机记录拒绝 recover 和 send。 |
| 主动重复对照 | duplicate 场景手机只发 1 次，宿主额外注入跨安装、坏素材和重复原帧，Mac 总计 4 次 receive。唯一输出未变。其余成功场景无此注入。 |

日志中 stdin、stdout 包含外层 JSON 与 LF，wire 和 query 的字节数仅计 Base64 解码后的内层帧。写后失联主场景 send 的完整 stdout 为 949 B，receive 的 stdin 为 894 B。每次 recover 的 pending 输出为 286 B，query 的输入为 232 B。每次调用都保留 stdin 至进程退出，单条回执无需对侧 EOF。重启后手机只需读取受保护的调度记录。Mac 通过原任务的受限回读接口核对，HTML 留在执行端。模拟授权、设备身份、消息中继与丢回执，实际运行进程退出、密文存储、单次写许可和原结果核对。设备重启、真实 Android、真实网络中断、系统配对及文件授权、正式包联测未验。

## 复测及反向检查

在仓库根目录复测，宿主需要已有的原生稳定工具链、Python 3 和锁定的离线依赖。使用 [既有隔离监测脚本](../no-java-core-8b7dc22/monitor.py) 的环境、目标隔离和后代采样，按下列步骤在临时目录内增加阶段。PATH 仅含 [记录](summary.txt) 末行的本机构建工具，清除 Java 相关环境、Rust 包装器和注入编译参数，使用离线锁文件。本轮采样各阶段 Java 命中 0，短命进程有漏采可能。独立宿主 9 组对照、86 个实际子进程，PID 与退出码另由外部宿主逐个收集。测试目录由 TemporaryDirectory 自动回收。

```sh
mkdir -p build
ROOT="$(mktemp -d "$PWD/build/p08-restart.XXXXXXXX")"
mkdir "$ROOT/bin" "$ROOT/tmp"
for tool in ar as awk cc clang env ld perl ranlib sed strip uname xcrun; do
  ln -s "/usr/bin/$tool" "$ROOT/bin/$tool"
done
ln -s /bin/sh "$ROOT/bin/sh"
cp docs/evidence/no-java-core-8b7dc22/monitor.py "$ROOT/monitor.py"
/opt/homebrew/bin/python3 - "$ROOT/monitor.py" <<'PYTHON'
from pathlib import Path
import sys
p=Path(sys.argv[1])
phases="""
cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['p08']=[cargo_path,'test',*base,'vault::p08::','--','--nocapture','--test-threads=1']
commands['example']=[cargo_path,'build',*base,'--features','experimental-p08-fixture','--example','p08-isolated']
commands['outside']=[sys.executable,'shared/album/tests/p08_host.py',str(root/'target'/'debug'/'examples'/'p08-isolated')]
commands['default-example']=[cargo_path,'build',*base,'--example','p08-isolated']
commands['release-example']=[cargo_path,'check',*base,'--release','--features','experimental-p08-fixture','--example','p08-isolated']
"""
p.write_text(p.read_text().replace("seen={};start=", phases+"seen={};start="))
PYTHON
for phase in native native-test p08 features example outside; do
  /opt/homebrew/bin/python3 "$ROOT/monitor.py" "$phase" || exit 1
done
/opt/homebrew/bin/python3 "$ROOT/monitor.py" default-example
/opt/homebrew/bin/python3 "$ROOT/monitor.py" release-example
```

[make native](native.txt)、[make native-test](native-test.txt)、[P08 定向](p08.txt)、[实验特性检查](features.txt)、[示例构建](example.txt) 与 [库外脚本](outside.txt) 通过。全套含 79 单测、8 集成和 4 项编译拒绝。反向检查 [缺特性](default-example.txt) 和 [release 显式构建](release-example.txt) 均按预期被 Cargo 拒绝，退出 101。运行失败 0 项。默认构建的 rlib、静态库和动态库按字节检索夹具入口、模拟角色和诊断标记，命中 0 个，实验程序正对照命中。未测试自行更改编译断言的定制 profile。复测完毕只清理本轮隔离 ROOT。
