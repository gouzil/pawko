# P03、P04 在同一次画册导出中接力

沿用 [P08 双角色命令](../p08-phone-restart/README.md) 的显式调试特性、二进制名、单条 JSON 加 LF、退出码、私有 TMPDIR 和安装号。两端使用同一提交，按角色单独启动，宿主只转交原样对象，禁止批准动作自动触发。每个新场景用同一对新安装号与各自的私有目录。原有 8 个场景使用原协议。默认库没有测试入口。

## 宿主转发

| 阶段 | 操作 | 检查 |
| --- | --- | --- |
| 准备 | phone inspect，显式模拟源授权后 phone send。将唯一 submitted.frame 交给 mac receive，保存 review 为 R0。mac stats 记录起点 | 同一安装、相册、操作和执行端。待确认，封面 2，进度 2，非空合成草稿，无导出。 |
| 换 Agent | phone 发 `{"action":"request","change":"agent"}`，把返回的 frame 原样放入 mac 的 `{"action":"switch-agent","frame":F,"review":R0}` | 返回 review 与新的 R1。核对原答复 before、新答复 after、状态、进度、草稿、预览摘要、资源范围、代理版本和访谈段数。旧 R0 再 approve 应退出 2，导出调用累计 0。 |
| 继续访谈 | mac interview 两次 | 首次重新打开独立转写会话追加 a2，重复调用去重。换手前 a1，切换检查点期间 b1，重开后 a2。 |
| 写后失联 | 仅显式批准 R1 后由 mac approve-loss 传 review=R1 | 退出 73，stdout 空，stderr 有旧 Agent 写请求被拒和真实导出后退出的诊断。mac stats 恢复 submitted。 |
| 换调度 | phone 发 `{"action":"request","change":"scheduler"}`，将 frame S 转 mac `{"action":"switch-scheduler","frame":S}` | priority 接替 round-robin，pending 且 dispatch=blocked，旧票派发 stale，旧执行调用 denied。优先调度拿不到可写候选。 |
| 迟到与核对 | mac `{"action":"late","frame":S}` 重复两次。phone recover 的 frame 转 mac query，重复查询，再重复 late。把 verified.frame 转给 phone accept 两次 | late 使用提交时封存的原执行票发起旧回调，返回 stale。结果缺失时 unknown 持续阻断。证据完整时回读第二张封面并幂等接受。 |
| 计数 | 任意时点可用 mac `{"action":"stats"}` | checkpoints 为本次安装成功的任务检查点次数，exports 为真实保险库 write_output 通过许可和摘要检查后进入加密导出路径的累计次数。write_calls 描述本次命令。stderr 另记每个计数点。 |

F、S 为 JSON 对象，R0、R1 为字符串。phone request 从已有受保护调度记录生成，仅待核实时可用，素材和新增提交均为 0。两个控制请求绑定安装、原任务、操作、执行端和变更类型。旧回执注入只使用 Mac 内封存的旧票。手机 accept 只接核对成功的 verified.frame。不得把 unknown、手动回调或控制命令的响应当授权、核对成功或新写许可。

## 平台复用和本机复测

构建沿用 [P08 步骤](../p08-phone-restart/README.md)。本机执行 `/opt/homebrew/bin/python3 shared/album/tests/p034_relay.py "$BIN"`。平台直接导入 [p034_relay.py](../../../shared/album/tests/p034_relay.py) 的 `scenario(exchange, phone, mac)`，其中 exchange 与 Android 6ea0657 的 transport.exchange 同签名，phone 与 mac 为平台已核实的命令参数列表。平台调用使用已有 transport 和各自的私有 TMPDIR，只做原样标准流转交。Mac 端可另传 hide_output 为无参回调，仅在本轮合成目录暂时移出密文，再移回同一文件，缺少可靠的隔离操作边界时省略此参数并注明缺失对照未验。独立开启 P04 时也可直接沿用原 Agent，经 Mac 确认丢回执后调用调度切换。
