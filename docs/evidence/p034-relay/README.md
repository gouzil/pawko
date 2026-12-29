# P03、P04 在同一次画册导出中接力

沿用 [P08 双角色命令](../p08-phone-restart/README.md) 的显式调试特性、二进制名、单条 JSON 加 LF、退出码、私有 TMPDIR 和安装号。两端使用同一提交，按角色单独启动，宿主只转交原样对象，禁止批准动作自动触发。每个新场景用双方共用的新安装号与各自的私有目录。原有 8 个场景使用原协议。默认库没有测试入口。

## 宿主转发

| 阶段 | 操作 | 检查 |
| --- | --- | --- |
| 准备 | phone inspect，显式模拟源授权后 phone send。将唯一 submitted.frame 交给 mac receive，保存 review 为 R0。mac stats 记录起点 | 同一安装、相册、操作和执行端。待确认，封面 2，进度 2，非空合成草稿，无导出。 |
| 换 Agent | phone 发 `{"action":"request","change":"agent"}`，把返回的 frame 原样放入 mac 的 `{"action":"switch-agent","frame":F,"review":R0}` | 返回 review 与新的 R1。核对原答复 before、新答复 after、状态、进度、草稿、预览摘要、资源范围、实际 Agent 和访谈段数。旧 R0 再 approve 应退出 2，导出调用累计 0。 |
| 继续访谈 | mac interview 两次 | 首次重新打开独立转写会话追加 a2，重复调用去重。换手前 a1，切换检查点期间 b1，重开后 a2。 |
| 写后失联 | 仅显式批准 R1 后由 mac approve-loss 传 review=R1 | 退出 73，stdout 空，stderr 有旧 Agent 写请求被拒和真实导出后退出的诊断。mac stats 恢复 submitted。 |
| 换调度 | phone 发 `{"action":"request","change":"scheduler"}`，将 frame S 转 mac `{"action":"switch-scheduler","frame":S}` | priority 接替 round-robin，pending 且 dispatch=blocked，旧票派发 stale，旧执行调用 denied。优先调度拿不到可写候选。 |
| 迟到与核对 | mac `{"action":"late","frame":S}` 重复两次。phone recover 的 frame 转 mac query，重复查询，再重复 late。把 verified.frame 转给 phone accept 两次 | late 使用提交时封存的原执行票发起旧回调，返回 stale。结果缺失时 unknown 持续阻断。证据完整时回读第二张封面并幂等接受。 |
| 计数 | 任意时点可用 mac `{"action":"stats"}` | checkpoints 为本次安装成功的任务检查点次数，exports 为真实保险库 write_output 通过许可和摘要检查后进入加密导出路径的累计次数。write_calls 描述本次命令。stderr 另记每个计数点。 |

F、S 为 JSON 对象，R0、R1 为字符串。phone request 从已有受保护调度记录生成，仅待核实时可用，素材和新增提交均为 0。两个控制请求绑定安装、原任务、操作、执行端和变更类型。旧回执注入只使用 Mac 内封存的旧票。手机 accept 只接核对成功的 verified.frame。不得把 unknown、手动回调或控制命令的响应当授权、核对成功或新写许可。

## 平台复用和本机复测

构建沿用 [P08 步骤](../p08-phone-restart/README.md)。本机执行 `/opt/homebrew/bin/python3 shared/album/tests/p034_relay.py "$BIN"`。平台直接导入 [p034_relay.py](../../../shared/album/tests/p034_relay.py) 的 `scenario(exchange, phone, mac)`，其中 exchange 与 Android 6ea0657 的 transport.exchange 同签名，phone 与 mac 为平台已核实的命令参数列表。平台调用使用已有 transport 和各自的私有 TMPDIR，只做原样标准流转交。Mac 端可另传 hide_output 为无参回调，仅在本轮合成目录暂时移出密文，再移回同一文件，缺少可靠的隔离操作边界时省略此参数并注明缺失对照未验。独立开启 P04 时也可直接沿用原 Agent，经 Mac 确认丢回执后调用调度切换。

## 本轮证据

本机执行固定提交 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`。两种角色在同一台 Apple Silicon 主机的私有目录中，按操作启动 41 个独立原生 Rust 进程。参考 [逐进程标准流](relay.txt)、[外部断言](../../../shared/album/tests/p034_relay.py) 及 [构建汇总](summary.txt)。

| 观察点 | 任务检查点累计 | 导出调用累计 | 结果 |
| --- | ---: | ---: | --- |
| 收到两张合成图并预览 | 1 | 0 | 合成 PNG 共 138 B，只发送一次，phone 后续变更与核对帧均为零素材、零新提交。 |
| 重新绑定并换 Agent | 3 | 0 | original-first 和 date-first 在同一相册上回答同一草稿与确认提问，新实现增加交接核对。保持第 2 张封面、进度 2 / 2、草稿、资源、预览摘要与待确认状态。 |
| 旧复核标识再批准 | 3 | 0 | 退出 2，任务修订未变。旧 Agent 的对话与令牌均失效。新票交给旧实现也拒绝。 |
| 批准新复核标识 | 7 | 1 | 在新预览权限下旧票 confirm 返回 Stale。新票显式确认后再次注入旧票进行拒绝对照，同一任务、有效读写范围下 execute 返回 Denied。轮转调度选中合法执行票，执行端加密写并回读，退出 73，无 stdout。 |
| 重开切换优先调度 | 9 | 1 | 保留 Submitted 的操作、摘要和代次。旧票执行和核对均被拒。新票无法重发未知任务，优先调度无可写候选。旧票回调两次 stale，任务及计数未变。 |
| 缺失对照 | 11 | 1 | 本机宿主暂时移开本轮密文。两次 query 各核对一次，交付 0 次，重复 approve 仍 unknown，未生成第二份。 |
| 原件归位与重复查询 | 14 | 1 | 第一次核对并授权回读，重复查询直接授权回读已核实结果。每次解密回读 947 B HTML，第二张封面、原摘要匹配。两次旧回调仍 stale。两次接受有效回执均返回同一结果。 |

计数只在显式实验特性的调试构建启用。任务替换成功后计 checkpoints，真实 write_output 的写许可和摘要校验通过之后计 exports，独立于是否最终创建文件。计数及原执行票用隔离密钥封存，写后退出前已保存。宿主将每次 stderr 的事件行与重启读出的计数交叉核对，另查输出份数。任务检查点含会话重绑、换手、预览、确认、提交和核对。其他计数档、访谈及传输记录另计。旧回执使用提交时的执行票，对当前租约副本执行 verified，拒绝后无副本提交。执行端回读沿用原受保护读取路径。

访谈采用独立任务与策略。换手前 a1，交接检查点内另一个线程提交 b1，持久化后在独立进程恢复两段，追加 a2，重复事件去重。换手中问答权限仅有收到的素材选择、确认及会话重绑。另测额外来源、写入、复制和访谈写请求拒绝。内置文本问答、调度、进程退出、加密存储、检查点和读回实际执行。模拟数据、访谈转写输入、身份授权、转发和失联条件。固定夹具信任宿主中继，未验证真实配对、系统权限、模型、录音和实时转写、真实网络中断、独立防回滚、Android 模拟器及 Mac 新协议联测或正式包。

## 回归与复现

沿用 [原监测脚本](../no-java-core-8b7dc22/monitor.py) 与 [白名单工具和独立目录](../p08-phone-restart/README.md)，下列增量在仓库根使用原文初始化后的 ROOT。白名单、离线锁文件、绝对路径原生编译器、无包装器、隔离 TMPDIR 和 target。各阶段采样未观察到 Java 进程，短进程可能漏采。宿主另外记录所有角色 PID 和退出码。

```sh
/opt/homebrew/bin/python3 - "$ROOT/monitor.py" <<'PYTHON'
from pathlib import Path
import sys
p = Path(sys.argv[1])
phases = """
commands['relay']=[sys.executable,'shared/album/tests/p034_relay.py',str(root/'target'/'debug'/'examples'/'p08-isolated')]
commands['fixture-test']=[cargo_path,'test',*base,'--features','experimental-p08-fixture','--lib','--','--test-threads=1']
"""
p.write_text(p.read_text().replace('seen={};start=',phases+'seen={};start='))
PYTHON
for phase in native native-test p08 features example relay outside fixture-test; do
  /opt/homebrew/bin/python3 "$ROOT/monitor.py" "$phase" || exit 1
done
```

- [make native](native.txt)、[make native-test](native-test.txt) 共 79 单测、8 集成和 4 编译拒绝通过。另有 [P08 定向](p08.txt) 4 项、[全特性离线检查](features.txt)、[实验库单测](fixture-test.txt) 79 项、[示例构建](example.txt)、[原独立宿主](outside.txt) 9 场景通过。定向与全量有重叠。
- [复用传输函数](adapter.txt) 使用 6ea0657 的 transport.exchange，双方均启动本机进程，不移出结果时为 12 个检查点、1 次导出。另将同提交的 relay.py 中设备启动、文件枚举、源文件状态与临时改名换成本地进程及 pathlib 操作，保留业务断言，[8 个协议场景](local8.txt) 通过。参见 [本机对照差异](local8.diff.txt)。此轮未运行设备命令。
- [缺少特性](default-example.txt) 与 [release 显式构建](release-example.txt) 均预期拒绝并退出 101。默认库三种制品查找测试入口、角色名和 P034 标记均无命中，显式调试示例正对照命中。调试阶段转写线程错误类型未转换，外部脚本尝试从 CompletedProcess 读取 PID，复核对照在权限尚未重绑时先返回 Denied，调度响应与只读统计多出字段导致整体相等断言失败。均已修正，旧确认票按当前预览权限验证 Stale，统计按同一接口取样。最终复测非预期失败 0。
