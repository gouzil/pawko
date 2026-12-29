# P05 记忆迁移隔离验证

复测入口：`make native`、`make native-test`。本轮通过命令行 `NATIVE_TARGET` 指定本任务新建的独立目录；两条目标使用 Makefile 中的原生 rustup 绝对路径、离线模式并禁用 wrapper 和增量。显式 `experimental-memory` 的离线 `cargo check` 也通过，默认动态库未检出两种实验记忆提供方名称；字符串检查仅为辅助证据。

结果：51 项单测、8 项集成测试、3 项编译拒绝测试通过。`memory::tests::failed_migration_keeps_preferences_and_rollback_never_revives_deleted_records` 使用合成策略和记录，验证已知未提交失败后保留原提供方、版本和已确认偏好，未授权记录不可见，切换及回退不恢复进程内已删除记录、不重复记录，已撤销读取权限不会由切换恢复。`memory::tests::unknown_migration_outcome_blocks_retries_and_reads` 模拟保存结果未知，验证阻断读取和重试。

两种内置表示和迁移为进程内实际代码；鉴权、记录与提交结果均为模拟。默认库不启用 `experimental-memory`，不写文件或跨端传输；真实个人应用、系统身份、持久原子提交、独立删除与撤权账本、防回滚和重启恢复均未验证。已知未提交失败后可沿用原实例；未知提交结果必须由可信宿主核对，当前切片没有自动恢复入口。

本任务仅清理自己新建的独立构建目录；未清理全局缓存、先前失败记录、其他工作树或用户数据。源代码、测试与本报告保留，可重新创建独立 target 复测。
