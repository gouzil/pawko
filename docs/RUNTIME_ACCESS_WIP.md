# 未完成：相册业务运行权接线

本记录是阶段性 Rust 修复，不是产品验收。先前定向回归 `disabled_runtime_rejects_old_business_confirmation` 在 `2db077f` 上失败，实际是运行时停用后旧确认仍成功；迁移后该回归通过，检查旧票据零写、新票据重新预览确认后一次加密写入与回读。

`Agent::resume`、`AlbumTask::preview`、`confirm` 和 `execute` 使用 `RuntimeAccess` 参数，并将预览绑定到进程内实例和代次。测试夹具在每个场景持有运行实例及票据；原 36 个参数缺失编译错误已迁移，`make native` 和 `make native-test` 通过：33 单测、10 集成、1 编译失败测试。

撤权重授后旧票据拒绝；新票据需要重新预览确认。重开后丢失预览运行代次，未提交且仍为 `Ready` 的任务可经现有可信会话重绑、`reopen_review`、重新预览及确认继续；`Submitted` 不能调用 `reopen_review`，只能走原只读核对路径。以上仅为合成授权与隔离文件测试，真实会话和独立防回滚状态尚未接入。

原 `execute_fenced_write` 和 `authorize_fenced_write` 已收窄为 crate 内部；`reconcile` 和实验性恢复宿主需要独立的结果核对范围及当前 `RuntimeAccess`。测试覆盖旧恢复票据、停用、替换、核对中撤权、源授权撤销后只读核对及进程退出后的单文件回读；合成宿主和进程内授权不能替代系统会话、独立防回滚和两端真实授权，生产相册写入仍不可开启。
