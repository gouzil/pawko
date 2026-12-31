# P03/P04 修订 3 重开的可信宿主输入与防回退锚点

固定实现 `4590f0a0e1d10af643df60e29f14588078a28da0`（含 `c7dc061` 实现、回退探针及第九组访谈摘要冲突测试），基线 `d266e16ca9c01a51008de14f26df6901886d748b`。继续 [p034-verify](../p034-verify/README.md) 的两组修订 3 阻断；保留其旧记录和 [失败对照](../p034-verify/before.txt)。本轮只在隔离调试实验宿主内增加可信宿主输入契约、锚点接线和跨进程复测，不改动两端联测快照，不启用正式入口。

## 缺口、契约与最小实现

`p034-verify` 中两组修订 3 都缺少可信宿主输入：重绑组没有退役票和访谈；暂存组虽有旧执行票和两段访谈，但缺唯一交接提交、当前授权代次和访谈归属绑定。本轮新增仅 `experimental-p08-fixture` 调试示例可用的宿主输入结构（[host.rs](../../../shared/album/src/vault/p08/isolated/host.rs)）：

- `CurrentAuthorization`：当前作用域、撤销代次 `grant_generation`（等于绑定中的 `revocation_epoch`）、会话/授权标识和有效期。夹具从进程环境模拟当前授权；真宿主必须由已解锁会话和当前同意状态提供。
- `HandoffCommit`：本次交接唯一提交记录 `handoff_id`，绑定任务、操作、执行端、旧/新 Agent、修订 3→4、素材范围/摘要、撤销代次及退役旧票摘要。
- `InterviewOwnership`：把访谈会话身份及前两段 `a1`、`b1` 绑定到同一 `handoff_id`、素材范围/摘要和撤销代次，并给出前缀修订、阶段和摘要。
- 三者的 `HandoffBinding` 必须完全一致且有效；缺任一项，或当前授权撤权/过期/代次不符，或 `original-agent`、`received`、`transcript` 任一缺失/冲突，都返回 `unknown`，不检查点、不导出、不重发素材、不签发批准。新增的 `verify-handoff` 只在显式提供完整绑定时把修订 3 发布为修订 4（`date-first`），随后仍需正常路径的新明确批准；旧复核和旧票保持失效。重复核对只读返回同一复核，不能由不同提交记录接管已恢复任务。

## 独立锚点与边界

[anchor.rs](../../../shared/album/src/vault/p08/isolated/anchor.rs) 定义 `RollbackAnchor` / `AnchorState`，并把 `revision`、`checkpoints`、`exports`、序列化任务摘要及已恢复交接 ID 接入隔离相册的任务检查点、导出计数和复核/统计校验：检查点前后和导出计数前做独立比较交换，缺失、冲突或旧状态失败即拒绝。`stats` 与待确认复核也核对锚点，任务/计数整目录回退而锚点仍在时阻断。

**模拟锚点不是生产防回退。** `SimulatedFileAnchor` 只是 `TMPDIR` 中的 0600 文件，与保险库同属当前 OS 用户，可与目录一起被删除或回退；因此“整库防回滚”仍未验证。真实平台适配器必须用独立保护、单调且认证的存储实现该 trait，并在同一任务锁下串行撤权、检查点和锚点更新。宿主输入文件与模拟当前授权同样只是实验边界，不是真实凭据。

## 失败对照与实测结果

[失败对照](before.txt) 在旧基线 `d266e16` 上复现：切换完成后把整个 Mac 保险库目录恢复为修订 2，旧代码 `stats` 接受修订 2，`resume-review(2)` 接受旧复核，且无锚点。固定版在同一回退下 `stats`/`resume-review` 退出 2，`verify-handoff` 返回 `unknown`（`conflict=true`），仍零导出。更早的仅回放任务文件失败对照见 `p034-verify/before.txt`，其修复保留。

[完整复跑摘要](proof.txt) 由固定提交、离线锁定依赖、独立目标和白名单 PATH 的 `repeat.sh` 生成，只记状态、进程数和计数，不记录复核值、票据、帧或凭据：

- `host-rebind`：重绑组无宿主提交、访谈、退役票和访谈文件；显式核对仍为 `unknown`，缺失项列明，**2 次检查点、0 导出**，素材仍只提交 1 次 138 B。
- `host-recover`：暂存组先验证 9 组缺失/冲突/撤权/旧代次/缺记录输入全部阻断（2 检查点、0 导出）；完整绑定后仅发布修订 4，**3 次检查点、0 导出**。旧批准、旧修订和旧换手重投被拒；重复核对、追加访谈后再次核对、重新打开均不增加检查点或导出。第二张封面、草稿、进度 2/2、摘要和授权范围保持。
- 同一恢复任务：整个保险库目录回退到修订 3 后再操作被锚点阻断；移走锚点也阻断；恢复当前目录后继续只读复核。随后明确新批准一次，写后丢回执，最终 **10 次检查点、1 次导出**，回读摘要与原预览一致、封面为第二张、文件 inode 和密文字节不变；完成后的迟到核对和批准不再写入。
- `host-recover` 共 193 个本机独立角色进程，`host-rebind` 114 个；均只使用内置实现、合成相册/访谈和模拟授权。
- 原回归保持：`gap`/`staged`/`cut`/`restart`/`relay`/`outside`/`refused` 均通过，原 `p034-verify` 的 2 个阻断组仍阻断；`native`、`native-test`（93 单测、1+6+1 集成、4 文档拒绝）、`features` 检查、`fixture-test`（97 单测，含新增宿主绑定和锚点测试）通过。默认示例和 release 实验示例仍按预期退出 101。

## 复测与环境

仓库根运行 `/bin/bash docs/evidence/p034-host/repeat.sh`。脚本归档固定提交和基线，使用既有 [无 Java 监测器](../no-java-core-8b7dc22/monitor.py)，`git archive` 固定源码、离线锁定依赖、独立 target/TMPDIR、原生 rustup Cargo/rustc/rustdoc 绝对路径，去掉 wrapper/Java/CLASSPATH 并关闭增量，工具白名单 PATH。采样 `java_matches=0`；极短进程可能漏采，不等同于全进程追踪。本机环境为 macOS arm64、原生 Rust stable、Python 3；未使用全局设置、系统授权或现网数据。原有未提交的 `core/AlbumGuard.java`、`core/Engine.java` 修改未被本轮使用或提交。

## 未验边界

真实宿主凭据与系统授权（当前授权代次/会话来自模拟环境）、实际断电或撕裂写、整库防回滚（模拟锚点可与保险库一并回退）、真实访谈/模型/录音、真实网络断连、双端互操作、真实设备真机、平台密钥与签名加载均未验证。本页证据只属于本机隔离合成实验；不把旧的 P03/P04 或 P08 成绩转为新通过，也不替代两端的独立联测。
