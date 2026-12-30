# P05 实验记忆切换时机证据

固定实现 `f3ee464cda549364ac4a440e558c89f9ebdab006`，基线 `22f34ac`。初测依据验收索引，后续已直接核对归档附件第 22 章，见[原文与证据边界](../p034-host/current.md)。此次只补 `experimental-memory` 的切换生效时机缺口：复用已有 `memory-ordered`/`memory-indexed` 两种内置实现、候选记录与锚点协议，不新增服务或生产入口；原 D 行、P 行及其顺序保持不变，`core/AlbumGuard.java`、`core/Engine.java` 原有未提交修改保持未动。

## 复用既有实现与已覆盖引用

- [memory.rs](../../../shared/album/src/memory.rs) 的两种内置表示、`Memory::switch`/`rollback` 及已有测试 `failed_migration_keeps_preferences_and_rollback_never_revives_deleted_records`、`unknown_migration_outcome_blocks_retries_and_reads` 已覆盖：进程内空闲切换、已知未提交失败保留原提供方/版本/偏好、删除后回退不复活、撤权读取不因切换恢复、未知结果阻断读取和重试。
- [memory/durable.rs](../../../shared/album/src/memory/durable.rs) 的不可变摘要候选与独立模拟锚点协议及已有测试 `atomic_migration_reopens_unknown_and_rejects_rollback`、`process_exit_after_ambiguous_commit_recovers_without_resubmission` 已覆盖：候选先写、锚点原子比较发布、已知未提交失败、提交结果未知后子进程退出、重复重开、已记录操作重放拒绝、旧候选与旧锚点回退拒绝、锚点两份不一致阻断、删除与撤权账本及未授权不可见。
- 历史报告 [P05_MEMORY_ACCEPTANCE.md](../../P05_MEMORY_ACCEPTANCE.md) 与 [P05_DURABLE_ACCEPTANCE.md](../../P05_DURABLE_ACCEPTANCE.md) 保留原记录；本轮未改运行时代码，只在 `memory/durable.rs` 的测试模块补切换时机样本，正式写入与动态加载仍默认关闭，`memory` 仍仅在测试或显式 `experimental-memory` 构建中编译。

## 新增切换时机测试

测试使用合成身份、策略授权、记录、候选文件与模拟锚点。并发交错由 `Gate` 在候选 `prepare` 返回后、锚点 `advance` 前确定性暂停，再由另一执行者完成切换或写入并重开；等待有 30 秒上限，避免候选准备异常时挂起。模拟锚点通过共享互斥锁串行化其读改写，这是模拟宿主的串行约束，不是生产并发保证。旧执行者的锚点比较交换失败不是自动等待切换；迁移未决场景由另一执行者写入获胜，不是两个迁移竞争，也不声称跨进程原子性。

| 要求 | 隔离操作 | 观察与证明 |
| --- | --- | --- |
| 空闲切换与重开 | 写入已确认偏好；打开旧实例；空闲提交 `memory-indexed` 切换；旧实例尝试提交和读取；重复重开并重放切换操作 | 切换提交后立即生效为 `memory-indexed`、版本加一且偏好可读；旧实例提交返回 `Stale`、随后读取因实例已阻断返回 `Unknown`；两次重开仍为 `memory-indexed` 且偏好 `confirmed`，重放返回 `Replay`，候选文件数不增。 |
| 写入未决时切换与重开 | 旧写入完成候选 `prepare` 后在锚点 `advance` 前暂停；另一实例完成 `memory-indexed` 切换并重开；释放旧写入；旧实例再次提交/读取；重复重开 | 重开只看到已发布的新提供方与 `confirmed`，未看到未决写入；旧写入锚点比较交换失败返回 `Unavailable`，旧实例后续提交 `Stale`、读取 `Unknown`；锚点操作账本不含旧写入操作，仅含切换操作；两次重开仍为 `memory-indexed`/`confirmed`，未发布候选不生效，文件数不增。 |
| 迁移未决时写入与重开 | 旧迁移完成候选 `prepare` 后在锚点 `advance` 前暂停；另一实例提交偏好更新 `updated` 并重开；释放旧迁移；再次重开；用新操作重试迁移并重开 | 迁移未决期间重开仍为 `memory-ordered` 且偏好 `updated`；旧迁移比较交换失败返回 `Unavailable`，原提供方和新偏好保留，迁移操作未记入账本；再次重开一致；新操作重试迁移后变为 `memory-indexed` 且偏好仍为 `updated`，重开一致。 |
| 结果未知：阻断、只读核对、不重复提交 | 注入锚点写入后报错使切换返回 `Unknown`；阻塞态读取/提交；两次重开、读取和重放原操作；记录候选/锚点调用计数与文件字节 | 阻塞态读取与提交均 `Unknown` 且不增加 `prepare`/`advance` 调用；重开只读核对恢复 `memory-indexed`/`confirmed`，重放原操作 `Replay`，`prepare`/`advance` 调用数不增，锚点两份文件与全部候选字节不变、候选数不增；配合既有子进程退出测试覆盖重启后不重复提交。 |
| 回退不恢复已删除内容或已撤权限 | 切换 `memory-indexed`，删除 `deleted`，撤销 `hidden` 记录，撤销 `private` 读取策略；回退到 `memory-ordered`；重开；尝试复活删除/撤销项 | 回退与重开后偏好 `confirmed` 仍可读，已删除、已撤销记录和已撤读取权限均不可见；复活 `deleted`/`hidden` 的写入返回 `Denied`；候选文件数不增。 |
| 既有已知失败与进程退出覆盖 | 引用既有 `atomic_migration_reopens_unknown_and_rejects_rollback` 的 `Failure::Before` 已知失败及 `process_exit_after_ambiguous_commit_recovers_without_resubmission` 的真实子进程退出恢复 | 既有测试已断言已知失败保留 `memory-ordered`、原版本和 `confirmed`，未知切换后子进程退出、重复重开恢复新提供方且不重复提交；本轮复跑通过，不再另造重复样本。 |

## 无 Java 离线复测

仓库根目录运行：

```sh
/bin/bash docs/evidence/memory-switch/repeat.sh
```

脚本用 `git archive` 固定实现 `f3ee464cda549364ac4a440e558c89f9ebdab006`，复用 [无 Java 监测器](../no-java-core-8b7dc22/monitor.py)，在隔离临时目录、独立 target/TMPDIR、白名单 PATH、原生 rustup Cargo/rustc/rustdoc 绝对路径、离线锁依赖、清除 Java/CLASSPATH 和 wrapper 注入、关闭增量的环境下运行。`proof.txt` 只记状态、进程采样数、计数与脱敏摘要；本轮各阶段 `java_matches` 均为 0，采样可能漏掉极短进程，不等同于全进程追踪。未改 `Cargo.toml`/`Cargo.lock`。

- `memory`：9 个记忆测试通过（进程内 2 项、持久协议 7 项，含子进程夹具入口），其中 5 条 `MEMORY_SWITCH` 摘要对应上表新增时机；其余覆盖引用既有测试。
- `native`、`native-test`：构建通过，155 项默认单测、集成 8 项（1+6+1）和 4 个编译拒绝测试通过。
- `isolation`：在实验特性构建前直接读取默认 `libpawko_album.dylib` 与 `libpawko_album.rlib` 字节，4 个实验记忆标记（`memory-ordered`、`memory-indexed`、`DurableMemory`、`AnchorStore`）均未检出；文件字节检查仅为辅助证据。
- `memory-feature`：显式 `--features experimental-memory` 的 9 个记忆定向测试通过；`features`：离线全实验特性库检查通过。
- `deps-compare`：默认与 `--features experimental-memory` 的 `cargo tree --offline --locked --edges normal,build` 输出一致，离线锁定且无新增依赖。

## 模拟与未验边界

身份、策略与授权、记录、候选文件、模拟锚点、互斥串行与屏障均为合成模拟；被测真实部分是 Rust 状态机、两种内置表示、候选/锚点协议、文件读写和真实本机子进程。候选与锚点是同属一个 OS 用户的合成明文文件，可一并被回退，不是可信防回滚根；未验证生产认证存储、真正独立单调锚点、系统身份与授权、真实个人应用与产品数据迁移、端上接线、界面、物理真机、多端联测、断电/撕裂写或同用户篡改；未使用真实个人数据、外网、第三方加载、识人、账目传输或操作其他工作区。线程、互斥锁和暂停屏障仅用于测试交错，不代表生产任务锁、跨进程独占或自动等待切换；`Memory` 进程内未知结果仍要求可信宿主核对，无自动恢复入口。本轮未发现需要修改运行时 Rust 的缺陷。

与 `22f34ac` 逐行比较，验收索引前 50 项及 P01–P10 的编号与顺序一致，仅 P05 和记忆切换行更新。复测脚本退出时删除本次独立构建目录，保留固定提交、监测器和离线缓存。
