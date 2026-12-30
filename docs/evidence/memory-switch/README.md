# P05 实验记忆切换与兼容失败证据

当前固定实现 `eb328f4c10eb6cb52a607db33e2e266163f94845`，基线 `43ac023`；此前切换时机证据固定实现 `f3ee464cda549364ac4a440e558c89f9ebdab006`，原记录保留。已直接核对归档附件 PRD v0.9 第 22 章，见[原文与证据边界](../p034-host/current.md)。本轮复用现有 `memory-ordered`/`memory-indexed` 两种内置实现、候选记录、独立模拟锚点及 `experimental-memory`，只补宿主可读的兼容失败原因和“选定版本/实际生效版本”区分；没有新增服务、界面或生产入口，正式写入与动态加载仍默认关闭。

## 先留失败样本与最小修复

基线 `43ac023` 上，临时旧接口探针（未提交）暴露两个实际缺口，记录在 [first-failure.txt](first-failure.txt)：

- 授权切换到不支持的 `memory-future` 时只返回笼统 `Denied`，无法与未授权区分。
- 提交结果未知后 `provider()` 仍返回旧的 `memory-ordered`，会把未核实状态显示成已生效。
- 另外，加入“锚点已认证但存储格式为当前构建不认识的 `memory-future`”重开样本时，`open` 曾返回 `Stale`；修复后改为只读返回 `Incompatible`。

最小修复只扩展既有接口：

- [memory.rs](../../../shared/album/src/memory.rs)：增加 `Outcome::Incompatible`；`provider()` 在阻断/未确认时为 `None`；增加 `MemoryStatus { selected, effective, blocked }` 和 `status(selected)`。`selected` 必须来自可信宿主配置，页面输入不能充当选择依据。
- [memory/durable.rs](../../../shared/album/src/memory/durable.rs)：增加 `Error::Incompatible`，区分已认证但不兼容的重开格式；`DurableMemory::status(selected)` 和 `provider()` 对未知/阻断状态返回 `None`；不增加提交路径或自动恢复入口。
- 失败原因是固定枚举变体，不含偏好 ID、值、草稿或其他私有内容。未授权调用仍先返回 `Denied`，不向无迁移权限的调用方暴露兼容性。

## 本轮验证

测试使用合成身份、策略授权、偏好值、删除/撤权记录、临时明文候选与模拟锚点；写入、删除、撤权和切换的授权均为模拟。现有并发交错、候选准备/锚点发布计数、子进程退出和回退测试继续复用。

| 要求 | 隔离操作 | 观察与证明 |
| --- | --- | --- |
| 不兼容时保留原服务，选定与生效分开 | 写入 `confirmed`、未授权 `private`、删除 `deleted`；先以无迁移权限调用，再以授权调用 `memory-future`；检查状态、记录、回退与撤权 | 未授权返回 `Denied`；授权不兼容返回 `Incompatible`，`provider()` 为 `Some(memory-ordered)`，`status(memory-future)` 为 `selected=memory-future`、`effective=Some(memory-ordered)`、`blocked=false`。`confirmed` 可读；`private`、`deleted` 不可见，复活写入被拒；成功切换后回退仍不复活，撤销读取后不可见。 |
| 持久协议不兼容切换与重开 | 在已验证锚点上提交 `Change::Switch{memory-future}`；再把已认证候选格式改为 `memory-future` 后只读重开 | 切换返回 `Error::Incompatible`，锚点字节、候选对象数和偏好/删除/撤权可见性不变；重开返回 `Error::Incompatible`，锚点两份文件与候选快照不变，零提交或补写。 |
| 明确失败与结果未知 | 在锚点发布前注入 `Failure::Before`，再注入写入后 `Failure::After`；检查 `provider()`、`status`、读取、重开与操作计数 | `Before` 返回 `Unavailable`，状态为选定 `memory-indexed`、生效 `Some(memory-ordered)`，偏好保留；`After` 返回 `Unknown`，`provider()`/`effective` 均为 `None`、`blocked=true`，读取和再次提交均 `Unknown`。两次只读重开恢复 `memory-indexed`，不增加 `prepare`/`advance` 调用，重放原操作返回 `Replay`，锚点与候选字节不变。 |
| 既有切换时机覆盖 | 引用既有 `idle_switch_fences_old_executor_and_reopens_new_provider`、`pending_write_switch_and_reopen_fence_old_executor`、`pending_migration_switch_and_reopen_keep_original_provider_and_new_write`、`rollback_after_reopen_keeps_deleted_and_revoked_hidden`、`process_exit_after_ambiguous_commit_recovers_without_resubmission` 及 `unknown_switch_blocks_then_read_only_reopen_never_prepares_or_advances` | 空闲切换、写入未决切换、迁移未决写入、未知提交后的真实子进程退出、重复重开和回退均继续通过；候选准备完成不生效，锚点 CAS 决定发布，旧执行者被拒，未知不自动重试，删除和撤权不复活。 |

## 无 Java 离线复测

仓库根目录运行：

```sh
/bin/bash docs/evidence/memory-switch/repeat.sh
```

脚本用 `git archive` 固定实现 `eb328f4c10eb6cb52a607db33e2e266163f94845`，复用 [无 Java 监测器](../no-java-core-8b7dc22/monitor.py)，在隔离临时目录、独立 target/TMPDIR、白名单 PATH、原生 rustup Cargo/rustc/rustdoc 绝对路径、离线锁依赖、清除 Java/CLASSPATH 和 wrapper 注入、关闭增量的环境下运行。`proof.txt` 只记状态、进程采样数、计数与脱敏摘要；本轮各阶段 `java_matches` 均为 0，采样可能漏掉极短进程，不等同于全进程追踪。未改 `Cargo.toml`/`Cargo.lock`。

- `memory`：11 个记忆测试通过（进程内 3 项、持久协议 8 项，含子进程夹具入口）；其中 6 条 `MEMORY_SWITCH` 摘要覆盖不兼容重开、空闲/未决切换、未知结果和回退。
- `native`、`native-test`：默认构建通过；157 项默认单测、集成 8 项（1+6+1）和 4 个编译拒绝测试通过。
- `isolation`：在实验特性构建前直接读取默认 `libpawko_album.dylib` 与 `libpawko_album.rlib` 字节，5 个实验记忆标记（`memory-ordered`、`memory-indexed`、`DurableMemory`、`AnchorStore`、`MemoryStatus`）均未检出；文件字节检查仅为辅助证据。
- `memory-feature`：显式 `--features experimental-memory` 的 11 个记忆定向测试通过；`features`：离线全实验特性库检查通过。
- `deps-compare`：默认与 `--features experimental-memory` 的 `cargo tree --offline --locked --edges normal,build` 输出一致，离线锁定且无新增依赖。

本轮临时构建目录已由脚本清理，保留固定提交、监测器、离线缓存、固定输入及既有 `build/memory-dev-target`；未清理归属不明的旧目录。`core/AlbumGuard.java` 与 `core/Engine.java` 的两处原有未提交修改保持未动。

## 模拟与未验边界

身份、策略与授权、记录、候选文件、模拟锚点、互斥串行与屏障均为合成模拟；被测真实部分是 Rust 状态机、两种内置表示、候选/锚点协议、文件读写和真实本机子进程。候选与锚点是同属一个 OS 用户的合成明文文件，可一并被回退，不是可信防回滚根；未验证生产认证存储、真正独立单调锚点、系统身份与授权、真实个人应用与产品数据迁移、端上接线、界面、物理真机、多端联测、断电/撕裂写或同用户篡改；未使用真实个人数据、外网、第三方加载、识人、账目传输或操作其他工作区。线程、互斥锁和暂停屏障仅用于测试交错，不代表生产任务锁、跨进程独占或自动等待切换。

已验证的共用接口是宿主可读的 `Outcome`/`Error` 失败原因及 `status(selected)` 的选定/实际生效分离；宿主如何持久保存用户选定版本、如何把失败原因接到实际界面、平台授权和可信版本保护仍待平台接入，不能把本机 Rust 测试计作端上验收。未知结果仍要求可信宿主只读重开核对，无自动恢复入口。

与 `22f34ac` 逐行比较，验收索引前 50 项及 P01–P10 的编号与顺序一致，仅 P05 和记忆切换行更新。历史报告 [P05_MEMORY_ACCEPTANCE.md](../../P05_MEMORY_ACCEPTANCE.md) 与 [P05_DURABLE_ACCEPTANCE.md](../../P05_DURABLE_ACCEPTANCE.md) 保留原记录并追加本轮边界。
