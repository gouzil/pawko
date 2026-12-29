# P09 升级后的旧进程核对和 P03、P04、P08 接力

取自 [固定对象与外部文档 blob](objects.txt)。旧版 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`，当前 `543df7ddbb01296269c3633531d3f2144cdd582b`。两份提交各自独立 git archive，仅导出 Makefile 和 shared/album。工具白名单、快照、临时目录及 target 分开。这里的重开是独立进程访问同一受保护合成任务目录。

## 安全阻断

[开发期的失败](../p09-built-in/permission-failure.txt) 发生在显式启用之后。撤权检查提前返回了 Blocked，跳过了存储 blocked 标志，旧断言 reopened.blocked() 失败。修复让合法的启动先保存阻断决定，再核实当前授权，失败时不能派发。运行中的版本预览仍只读。已复测 [两次启动失败与撤权](fence.txt) 和 [监听清理](prior.txt)。

[本轮 P09](p09.txt) 拒绝模拟联网扩权后原版本继续渲染、候选零启动、零导出。获准仍等停旧，撤权或另一任务的许可均不可替代，复权后要新票和重新预览。第二张封面、进度 2、草稿和待确认保留。写后未知，候选自检失败，手动选回 1.0.0 后通用恢复按原操作及摘要读回同一 1095 B 结果两次，去掉联网许可，零额外导出。[旧](old-revoke.txt) 与 [当前](revoke.txt) 两份进程分别拒绝撤权、代次变化和核对途中撤权的结果交付。实际重开仍需同一安装、身份、设备、任务、结果目录、操作、当前核对许可及独立可信版本。实验宿主使用模拟的结果核对权，恢复还需要原 export.write 范围，恢复对象只允许读回。

1.1.0 只编进测试。通用恢复两次来自同一测试构建的新进程，外部角色只认 947 B 标准夹具的黄金摘要。外部 query 不会把 1095 B 的候选结果报告为 verified。旧安装可核对下述同格式记录。未知操作禁止补发，缺少原结果、凭据或安装目录时不能自动恢复。

## 实际进程对照

[旧版原宿主](old-relay.txt) 和 [当前原宿主](new-relay.txt) 各 41 个角色进程。两个版本的示例、清单和锁文件、两个原 Python 宿主、动作解析和换手控制帧为相同 Git 对象。运行层和确认、提交的内置包校验已变化，需要实际跑进程。

- P03 同任务待确认换原序和日期优先两个内置 Agent。第二张封面、进度 2、合成草稿、范围和原预览摘要匹配，无新增权限，原复核标识退出 2，旧 Agent 写入拒绝。并行合成访谈为 a1、b1、a2 共三段。
- P04 写后退出 73 丢回执，换调度后旧派发 stale、旧执行 denied，迟到四次均 stale。暂时移走产物后两次 query 只查，重复 approve 仍 unknown。归还后两次回读同一摘要与封面二。任务检查点 14、导出 1。仅首发传两张合成 PNG 共 138 B，后续控制和查询零素材。
- [旧版](old-outside.txt) 与 [本版](new-outside.txt) P08 原宿主各九场景。拒绝传送或撤权均零字节、零提交、零接收。Mac 拒绝发生在已经收图后。写后丢回执、常规成功和重复投递分别一份结果，源图 inode 和内容不变。结果缺失、损坏调度和中断均不补发。
- [混跑](mixed.txt) 使用原宿主 scenario，手机旧与 Mac 新、手机新与 Mac 旧、写后退出后换回旧进程、写后退出后换新进程。各 41 个进程、14 个检查点、一次导出。恢复摘要与原预览一致，第二张封面和加密文件 inode、字节不变。
- [旧协议拒绝对照](decision.txt) 两个快照 Mac reject 均返回 denied、write_calls=0。重启后原批准仍 denied，query 仍 unknown，手机 pending。此前 accept 只认 verified 成功帧，未能把 Mac 明确拒绝转为手机终态。

## 旧版双窗口对照

Android `af6b25a646c9a25cd57a9c4c5fd437311bfb30a7` 的 `docs/ANDROID_P08_PAIRED.md` 和 `docs/ANDROID_P08_PAIRED.trace.txt` 可用 git show 从固定本地对象复查。Mac 的构建入口与窗口固定 `714a4bd9e57e4b04b04688c695ac4966a1697771`，共用代码为 `fbd0e94`。Android 15 arm64 模拟器系统触摸与 Mac 实窗应用内辅助控件通过本地私有管道接力。第一安装传图后 Mac 持久拒绝，检查点 1、零导出，旧批准预检拒绝，手机仍待确认。第二安装换 Agent 后原窗点击拒绝，批准后失回执、切调度、迟到四次，重启手机发 109 B 查询，检查点从 9 到 11，核实摘要和封面二，累计一次导出。外部两轮各发送一次合成素材。签名、进程和窗口仅归该提交。若对当前版本或拒绝终态判双端通过，仍需平台把两端固定到同一目标代码后重跑窗口交接、权限、管道和重开。未动原联测版本或设备。

## 复测、失败和范围

原仓库根目录运行 `/bin/bash docs/evidence/p09-host-recheck/repeat.sh`。使用原监控器、锁定依赖和无 Java 的离线原生工具链。直接入口是 `p034_relay.py` 和 `p08_host.py`，参数为对应快照独立构建的实验调试程序。[当前构建](native.txt)、[91 单测、8 集成、4 编译拒绝](native-test.txt) 及 [旧版 79、8、4](old-native-test.txt) 通过。[全特性检查](features.txt) 与 [调试特性单测](fixture-test.txt) 通过。临时混跑脚本生成前首次启动退出 2，无场景计入，修复后四组均过。默认缺特性和 release 显式检查按预期返回 101，见 [默认拒绝](default-example.txt)、[发布拒绝](release-example.txt)。[旧版采样](old-summary.txt) 和 [当前采样](new-summary.txt) 无 Java 命中，抽样可能忽略短进程。仅本机 Apple Silicon 角色，批准与设备身份、访谈文本及通信故障为模拟。未实测系统授权、可信配对、真实模型、录放、真机及设备网络。原控制台中的复核凭据已删除。

## N08 独立锚点

追加提交 `11ae7d7a80f87de76c39714821f11cdd0640ecbb` 复用 [HeadStore](../../../shared/album/src/vault/task_index.rs) 的版本和摘要 CAS，只在实验保险库或测试启用。独立可信宿主锁覆盖核权、读取和交付。page=protected-record，action=record.head，task=personal-build.v1，resource=稳定安装槽。使用独立用户、设备和命名空间。个人侧先持久化不可变对象，摘要绑定全域、下一版本及业务。publish_record 只发一次 CAS 并回读。确认首次建槽才用 None，旧头不符 Conflict，丢失或未证实 Unavailable，Pending 或提交不明 Unknown。CAS 报错不能推断提交失败。禁止自动重试。平台负责可信首次配置、独立防回滚、持久化与锁，业务绑定和批准归个人侧。没有个人内容进入相册，未增加存储、通用密钥接口或签名加载。隔离 [2 项故障](heads.txt) 和 [29 项保险库测试](vault.txt) 通过。在此提交执行 `cargo test --offline --locked --manifest-path shared/album/Cargo.toml --features experimental-native-vault --lib task_index::record_tests`。
