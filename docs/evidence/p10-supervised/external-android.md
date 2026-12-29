# 外部 P03 / P04 记录，Android 15 模拟器与 Mac 原生进程

此条来自 Android 协作分支 `358630e5f9df520a0a51f81f856d3098f813362d` 的 `docs/ANDROID_P034_HANDOFF.md` 及其独立转发日志。共用 Rust 版本为 `fbd0e943defa216902f3ce5cce528ebc4b3806b8`。本轮只读核对 Git 对象，未操作模拟器、设备或另一工作区。可在能访问该本地提交的仓库执行以下命令。

```sh
git show 358630e5f9df520a0a51f81f856d3098f813362d:docs/ANDROID_P034_HANDOFF.md
git show 358630e5f9df520a0a51f81f856d3098f813362d:docs/ANDROID_P034_HANDOFF.trace.txt
```

文档 blob 为 `e4f8c84faa124d6bc80f93e108ddbc2f83031e0c`，日志 blob 为 `21dafbbd472c8fd8426111de13ca48ce1a286e89`。外部记录是 Android 15 arm64 模拟器中启动的 Rust 进程和宿主 Mac 上独立运行的 arm64 进程，由本地 ADB 管道转交。日志共 43 个编号动作，包括两次合成产物临时移出和移回，41 次角色命令。待确认时换 Agent，访谈三段，写后退出码 73。换调度后旧执行请求被拒，四个迟到回调 stale。缺文件时只核对，最后回读封面二，14 次检查点、1 次导出，提交一次共 138 B 合成 PNG。

```text
06 mac switch-agent exit=0 review checkpoints=3 exports=0 revision=4 agent=date-first scheduler=round-robin state=ready confirmed=False progress=2 cover=2 same_task_draft_scope_preview=1 old_lease=stale changed_response=1 extra_permissions=0 interview=2
14 mac approve-loss exit=73 checkpoints=7 exports=1 stale_agent_write=denied write_calls=1 receipt=lost stdout=empty
18 mac switch-scheduler exit=0 pending checkpoints=9 exports=1 revision=9 agent=date-first scheduler=priority state=submitted confirmed=True progress=2 cover=2 same_task_draft_scope_preview=1 old_dispatch=stale old_execute=denied dispatch=blocked
23 HIDE synthetic_export_only=1
24 phone recover exit=0 pending query_bytes=109 payload_bytes=0 submissions=0
29 mac query exit=0 unknown checkpoints=11 exports=1 reconcile_reads=1 delivery_reads=0 unresolved=1 write_calls=0
30 mac approve exit=0 unknown checkpoints=11 exports=1
33 phone recover exit=0 pending query_bytes=109 payload_bytes=0 submissions=0
34 mac query exit=0 verified checkpoints=13 exports=1 reconcile_reads=1 delivery_reads=1 cover=2 digest_ok=1 write_calls=0
42 mac stats exit=0 stats checkpoints=14 exports=1 revision=14 agent=date-first scheduler=priority state=verified confirmed=True progress=2 cover=2 same_task_draft_scope_preview=1
43 mac interview exit=0 active checkpoints=14 exports=1 segments=a1,b1,a2 duplicate=True
P034_ANDROID_MAC_OK {'checkpoints': 14, 'exports': 1} {'submissions': 1, 'payload': 138, 'query': 545} late=4 cover=2
```

此项只补 P03 与 P04 的外部模拟器跨进程证据，未计作物理手机、真实配对、产品界面、系统授权、真实网络或 P10 两端验收。合成访谈和模拟审批沿用隔离协议。
