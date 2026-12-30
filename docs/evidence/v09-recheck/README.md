# v0.9 固定快照复测与新增组合验证

本轮不修改既有固定输入与旧版对照，只重跑既有复测脚本，并在新提交上运行组合测试和全量回归。三次脚本都在仓库根目录执行，各自在 `build/` 下建立隔离目录、白名单 PATH、离线锁定依赖，退出时由 `trap` 删除临时目录。

| 命令 | 固定快照 | 退出码 | 日志 |
| --- | --- | --- | --- |
| `bash docs/evidence/p034-writer/repeat.sh --album-control` | `63e5a6ef1a2fc7a08ad604425c0f61c899229775`（对照 `c3dc683`） | 0 | [album-control.log](album-control.log) |
| `bash docs/evidence/memory-control/repeat.sh --process` | `fa2fa461074eaa50a4126e56208c9e1177efd253` | 0 | [memory-control-process.log](memory-control-process.log) |
| `bash docs/evidence/voice-mute/repeat.sh` | `c0b486e0b5aa76034eb5b4a686fbf0b1515e2592` | 0 | [voice-mute.log](voice-mute.log) |

## 既有脚本结果

- 相册控制：`album_pause` 4 项与 D07 1 项通过；`album` 阶段 `ALBUM_CONTROL` 四行与 `D07` 四行均出现；P03/P04 的 writer/submitted/rollback/host/restart/relay 等阶段全部退出 0；`ALBUM_ISOLATION test_binary_positive=1 dependency_java_markers=0`、`locked_tree_matches_baseline=default,fixture default_artifacts=3 fixture_markers_absent=6`；`native-test` 为 174 库单测、8 集成、4 文档测试，`fixture-test` 为 178 库测试；默认示例与发布检查分别按预期退出 101（缺少实验特性、仅允许调试构建）；各阶段 `java_matches=0`、`sampling_error=None`。
- 记忆跨进程控制：`MEMORY_FENCE` 8 组与 `MEMORY_SWITCH` 10 组输出齐全；`MEMORY_ISOLATION test_binary_positive=1`、`default_artifacts=3 markers_absent=8`、`MEMORY_DEPS java_markers=0 default_equals_experimental_memory=1`；`native-test` 170 库单测、8 集成、4 文档测试通过，`memory-feature` 14 项与 `features` 通过。
- 同实例语音静音与继续：28 项 `voice` 测试通过，`VOICE_MUTE` 九组输出与两行 `VOICE_BASELINE` 出现；`native-test` 169 库单测通过（固定快照自身计数），其余阶段退出 0。

## 新提交 a08a3e6 复测

`bash docs/evidence/p034-writer/repeat.sh --album-combined` 退出 0，完整输出见 [album-combined/proof.txt](../album-combined/proof.txt)。该模式固定 `a08a3e6`、基线 `b2600c2`，执行 album、d07、example、native、boundary、native-test、features、fixture-test 及默认/发布检查。结果：`album` 5 项通过（4 项原有 + 新增组合测试），输出 `ALBUM_COMBINED pending_reopen=1 paused_reopen=1 cover=2 progress=3 draft=kept interview=5 checklist=3 lost_receipt=1 reconcile_writes=0 done_reopen=1 outputs=1 digest=nS_-zJt4jy6Ei8ewC95NiN_bE3mvLQ5rzcmwLjhic2w`；`native-test` 175 库单测、8 集成、4 文档测试；`fixture-test` 179 库测试；依赖树与基线一致、Java/JNI 标记 0、默认产物不含测试标记；默认示例与发布检查按预期退出 101。

另直接执行默认 `cargo test --offline --locked --manifest-path shared/album/Cargo.toml -- --test-threads=1` 退出 0：175 库单测、1 个 gate 二进制用例、6 项 `gate_binding`、1 项 `native_album_flow`、1 项 `native_fd`（合计 8 项集成）与 4 项文档测试全部通过；`--features experimental-p08-fixture --lib` 退出 0：179 项通过。
