# D01–D08 新原生版隔离证据

固定实现 `68f5a8455bf403fcd64c9ced621944a0adea6485`，基线 `fdd9ea9`，历史 JVM 对照来自停用前的 `docs/ACCEPTANCE.md`。本轮补新原生版 D 行证据：旧版 `make test CASE=D0x` JVM 脚本已在原生迁移中停用，只列作历史对照，**不把旧 JVM 通过转成新原生通过**。NATIVE.md 与验收索引同步更新。`core/AlbumGuard.java`、`core/Engine.java` 原有未提交修改保持未动。

## 新增最小内置能力与模拟标记

D 场景需要两个此前核心没有的最小内置能力（均由本仓库内置，不开放第三方插件安装）：

- [checklist.rs](../../../shared/album/src/checklist.rs)：编译进核心的合成清单任务。只保存有界有序文本条目与进度/暂停/停止状态，不执行文件、网络、音频或插件副作用；暂停需显式确认后才停止新步骤，恢复从下一条继续。
- [commands.rs](../../../shared/album/src/commands.rs)：合成文本指令白名单解析（`别说话`、`暂停相册`、`继续相册`、`全部停下`、`交给手机继续`），带停播轮次保护 `Playback`、`AllStop` 回执记录，以及重连时先处理停令再拒绝旧序命令的 `deliver_after_disconnect`。它不是语音识别、模型、录音、传输或系统停止接口。
- [d_scenarios.rs](../../../shared/album/src/d_scenarios.rs)：仅 `cfg(test)` 编译的 D01–D08 隔离场景与子进程 worker。调用真实内置 Agent/调度/导出器、`AlbumTask` 预览/确认/执行、加密 `NativeVault` 检查点/写入/回读、租约票据与 `task_view` 作用域读取。

**显式模拟条件**：设备角色与身份、传输、授权与策略、云端/模型缺失、12 张 1×1 合成 PNG、脚本文本指令、D05 本机独立进程模拟手机断线与交接、D02/D04 的相册准备进度节拍包装均为模拟。真实部分：Rust 状态机、内置 `original-first`/`date-first` 与 `画册`/`紧凑`、`AlbumTask` 校验、加密任务与结果读写、过期票据拒绝、真实子进程退出/重开、停令与旧命令排序。

## 逐项结果

完整原始摘要见 [proof.txt](proof.txt)，由固定提交的离线复测生成。

| 项 | 本机隔离操作 | 观察与证明 | 模拟/未验 |
| --- | --- | --- | --- |
| D01 | 新建 0700 空目录，检查无云凭据/模型/私人目录授权；列出内置声明，渲染内置相册与合成清单示例；写入临时状态后整目录重置，再运行一次 | `cloud_credentials=none cloud_model=none private_dir_grant=none builtin_only=1`；重置后目录为空、两次结果相同 `repeat=2`；12 图封面 2 预览与清单 1/16。 | 设备、输入、模型、传输、授权均为模拟；真实端上示例与系统授权未验。 |
| D02 | 相册与合成清单同时启动；前两轮同时推进；相册到待确认复核后用真实内置导出器预览 12 图并尝试未确认导出；清单继续到 16/16 | 两轮均为 `1/1`、`2/2`；相册 `review_blocked`，未确认导出 `denied`、`writes=0`；清单 `done 16/16`、末条回读 `护照`；两模拟端摘要与执行端一致。 | 设备副本同步与相册节拍为模拟；真实双端同步与界面未验。 |
| D03 | 甲相册 + 乙清单；乙尝试读取甲任务摘要、伪造甲作用域、混入甲摘要；检查服务清单与订阅/监听；乙尝试暂停甲相册；甲自身继续推进 | `B_sees_A=0 B_reads_A=0 forged_owner_denied=1 mixed_summary=unavailable`；服务清单不含任务信息；核心无全局搜索/订阅接口，乙无法激活甲读取票据；乙控制被拒，甲推进到 2。 | 身份、配对与网络隔离为模拟；真实账号、系统配对和跨进程隔离未验。 |
| D04 | 输入合成指令 `别说话`，丢弃旧轮播报后两任务继续；`暂停相册` 并确认；清单继续；`继续相册` 从下一步恢复，再开新轮播报 | 旧轮 `rejected`/`heard=0`，静音后两任务 `2/2`；确认暂停后相册停在 2、清单到 4；继续后相册步进到 3；新轮听到 `新答`，清单到 5。 | 指令、播报与“静音”均为合成文本模型；真实语音、录音、模型、系统播放入口未验。 |
| D05 | 12 个本机独立进程角色：请求交接、断线退出 75、在未确认时查状态、重连重复请求、确认交接、旧执行端用旧票写、新执行端预览/确认/写入、再次重复请求 | 未确认前 `agent=original-first handed_over=0 cover=2 outputs=0`，重复请求 `duplicate=1 applied=0`；确认后换 `date-first`；旧票 `old_approval=stale old_execute=denied writes=0`；新端 `done writes=1 cover=2 images=12 outputs=1`；再次重复请求被忽略，修订与密文 inode/字节不变。 | 手机/执行端用本机独立进程和内置 Agent 切换 + 重绑模拟，设备身份与传输为合成；真实跨设备写入权转移与真机未验。 |
| D06 | 注册内置选片与 `画册`/`紧凑` 导出组合；替换紧凑后对同一任务重预览、确认并实际写入；移除所选导出后检查生命周期与渲染；重新绑定内置导出 | 组合解析 2 项、`third_party=disabled`；紧凑输出含 `<small>#2</small>` 且 `writes=1`；移除后进入 `WaitingLocal(album.export)`、渲染失败；重绑后 `Running` 并再次输出紧凑标记。 | 无第三方安装入口；错误提示为生命周期状态模拟，真实平台安装、卸载、系统提示和真机未验。 |
| D07 | 本机加密存储独立进程：创建、预览、确认、写入后丢回执退出；重开重发同一命令；独立进程核对读回；另一安装移走结果后保持未知 | 提交后 `result=unknown writes=1 receipt_pending=1 outputs=1`；重发 `lease_resubmit=pending writes=0 receipt=none`，唯一输出 inode/字节不变；核对后 `result=written readbacks=1 digest_match=1 state=done`；缺失结果时保持 `unknown state=running outputs=0`。 | 丢回执与输出缺失为注入，授权与时钟为模拟；真实系统授权、断电/撕裂写和独立锚点未验。 |
| D08 | 甲启动相册与清单，乙启动清单；甲输入 `全部停下`，本地立即停步，乙继续完成；独立子进程重连时同时收到停令与旧继续命令 | 甲本地 `local_stopped=1`，对端在回执前显示 `尚未确认停止`；乙清单 `3/3` 完成；重连 `peer_stopped=1 stop_first=1 rejected_old=1 applied=0`；收到回执后显示 `已回执`，甲两任务保持停步。 | 断开、传输与对端回执为模拟/本机进程；真实断线、系统停止回执与真机未验。 |

## 无 Java 离线复测

仓库根目录运行：

```sh
/bin/bash docs/evidence/d01-d08/repeat.sh
```

脚本用 `git archive` 固定实现 `68f5a8455bf403fcd64c9ced621944a0adea6485`，复用 [无 Java 监测器](../no-java-core-8b7dc22/monitor.py)，在隔离临时目录、独立 target/TMPDIR、白名单 PATH、原生 rustup Cargo/rustc/rustdoc 绝对路径、离线锁依赖、清除 Java/CLASSPATH 和 wrapper 注入、关闭增量的环境下运行。`proof.txt` 只记状态、进程采样数、计数与脱敏摘要；本轮 `d` 阶段和其余阶段 `java_matches=0`，采样可能漏掉极短进程，不等同于全进程追踪。

- `d`：9 个测试入口（D01–D08 + 子进程 worker）通过，子进程 PID 与退出码由父测试逐个核对。
- `native`、`native-test`：构建通过，107 单测、集成 8 项（1+6+1）和 4 个编译拒绝测试通过。
- `features`（离线全实验特性检查）、`fixture-test`（`experimental-p08-fixture` 单测 111 项）通过。
- `default-example`、`release-example` 按既有边界分别返回 101：缺少实验特性、release 不允许合成宿主。

## 旧 JVM 对照（仅历史，不继承）

`docs/ACCEPTANCE.md` 第 13 章记录旧版 JVM 隔离脚本 D01–D08 通过：无云凭据/私人目录且重跑独立；相册/清单并行与阻塞；乙隔离且无全局搜索/订阅；静音/暂停/继续；断线重连交接与单文件；内置导出替换/移除/重绑；丢回执后单次提交与未知；全停分端确认。对应 `test/Regression.java` 与 `make test CASE=D0x` 已随原生迁移停用，本轮没有运行或复用其结果。旧 JVM 是内存传输与脚本音频/模型模拟，本轮原生证据重新验证了可在原生核心触达的语义，并明确列出尚未原生覆盖的边界。

## 未验边界

真实语音识别/录音/播报与模型、系统麦克风和文件/目录授权、真实凭据、真实设备配对与双端互操作、真实网络断连、真机、真实断电或撕裂写、整库独立防回滚、真实第三方插件安装（本版明确不开放）、端上 UI 展示与真实平台停止回执均未验证。D05 的交接在本机独立进程与合成设备上通过 Agent 切换/重绑模拟，不是真实手机到 Mac 的写入权转移。本页只属于本机隔离合成实验，不替代两端联测或真机验收。
