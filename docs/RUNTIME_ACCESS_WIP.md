# 未完成：相册业务运行权接线

本提交是未完成的本地 WIP，不是可交接的产品修复。先前定向回归 `disabled_runtime_rejects_old_business_confirmation` 在 `2db077f` 上失败，实际是运行时停用后旧确认仍成功。

当前草稿为 `Agent::resume`、`AlbumTask::preview`、`confirm` 和 `execute` 增加 `RuntimeAccess` 参数，并将预览绑定到进程内实例和代次；`make native` 编译通过。旧测试和调用方还没有迁移，`make native-test` 因至少 36 个缺少参数的编译错误失败；测试不得通过为每次旧调用临时创建运行实例来绕过新约束。

此草稿尚未完成恢复接线：反序列化丢失预览运行代次后如何以可信会话重新绑定、已提交操作的只读恢复、原 `execute_fenced_write` 等公开底层入口，以及停用、撤权、切换、重启与写前及交付前的完整负例仍需解决。不可把本草稿或其构建成功视为所有写入口已受门禁，也不可开启生产相册写入。
