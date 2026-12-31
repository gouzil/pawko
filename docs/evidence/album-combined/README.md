# 同一相册任务的第二张封面、暂停确认、独立访谈清单与丢回执核对

共用 Rust 测试代码提交 `a08a3e6`（仅测试模块与测试用子进程分发，生产库代码与 `b2600c2` 相同），[复测输出](proof.txt) 固定该提交，对照基线 `b2600c2`。对应 PRD v0.9 的 TASK-01、02、04，LIVE-01 至 03、06，D04、D07、V04、M04，以及 P03、P04。所有素材、授权、语音与设备均为合成或模拟，仅使用内置 `original-first`/`date-first` 相册 Agent、`round-robin`/`priority` 调度、`画册` 导出器和内置合成语音。

## 复现

在仓库根目录执行。脚本将固定提交归档到 `build/album-combined.*` 隔离目录，使用白名单 PATH、禁用 Rust 包装器和增量、`--offline --locked`，结束后删除该临时目录；最后两条默认/发布检查预期退出 101。

```sh
bash docs/evidence/p034-writer/repeat.sh --album-combined
```

## 组合场景（一个任务、五个本机进程）

`shared/album/src/d_scenarios/album_pause.rs` 的 `album_pause_cover_two_switches_interview_checklist_and_lost_receipt_restart` 只建立一个三图任务，依次经过待确认、换封面、换 Agent、暂停待确认、暂停、显式继续、换调度、重新审阅、确认、写后丢回执、独立进程核对、完成后重开。除主进程外，四个子进程通过 `D_SCENARIO_WORK=album-combined` 分别执行 `pending-reopen`、`paused-reopen`、`reconcile`、`done-reopen`；父进程在每段之间释放 `NativeVault` 文件锁后由子进程重新打开加密目录。

1. **第二张封面保留素材、进度、草稿与确认状态。** 初始封面 1，预览含“封面 · 第 1 张”；`select_cover` 改到 2 后预览绑定清空，旧预览未重生成时 `confirm` 被拒；重新 `preview` 含“封面 · 第 2 张”且不含第 1 张，摘要 `nS_-zJt4jy6Ei8ewC95NiN_bE3mvLQ5rzcmwLjhic2w` 在后续换 Agent、重启、暂停、换调度、重新审阅后保持一致。进度 3、草稿“合成旅行草稿”、资源 `private-album` 始终不变。
2. **暂停待确认（PausePending）与已暂停（Paused）遵守切换规则。** 待确认时换 `date-first` 后旧令牌确认被拒为 Stale；请求暂停后调度选择为空，换 Agent、换调度、重新审阅和直接 `execute` 全部拒绝，合成宿主零写。子进程重开待确认检查点后同样拒绝，只有独立授权的 `ConfirmPause` 才进入 Paused。父进程在 Paused 阶段再次核对四条拒绝路径，且用暂停/确认作用域调用继续、用旧 Agent 令牌调用继续均被拒；没有任何自动继续。
3. **状态一致、授权不扩张、访谈与清单并行继续。** 暂停期间内置合成语音走 `continue_synthetic_voice`、打断并开始新合成轮次，旧轮播报被丢弃、新轮播报可听，相册仍为 Paused、版本与预览摘要不变、导出仍为 0。独立清单推进到第 3 步（进度 3）。独立 `Interview` 会话通过 `FileStore` 追加 5 段（host 3 段、guest 2 段，含暂停期间的一段），重复同内容返回 Duplicate、同 id 改文本返回 Conflict；重开后仍为 5 段、`Accepting`。10 个越权作用域组合逐一返回 `authorize=None`：访谈授权不能写导出/恢复任务，相册授权不能写访谈/暂停/继续/核对，读取授权不能取得写入或控制权，他人/他任务/他资源均不获授权。
4. **暂停期间零新导出，语音恢复不重启相册。** 暂停各阶段 `execute` 被拒，`CountingHost`/`MemoryHost` 写入计数为 0，隔离目录 `out_*` 文件为 0；子进程 `pending-reopen` 输出 `outputs=0`。
5. **只有执行端确认后用户显式继续才恢复。** 子进程 `pending-reopen` 以新视图重绑并执行 `ConfirmPause` 后落盘 Paused；父进程重开后再由子进程 `paused-reopen` 重绑，显式 `Resume`（内置 `task.resume` 作用域与当前令牌）后换调度 `priority`，随后重新审阅、重新预览第二张封面并确认。继续前所有尝试均被拒，继续后才进入 Running。
6. **旧操作、重复回执、迟到回执与进程重启。** 换 Agent 后旧令牌确认 Stale；暂停、换调度、重新审阅后旧令牌与旧版本被拒；`paused-reopen` 提交后输出 `writes=1`、`Unknown`，落盘为 Submitted；独立进程 `reconcile` 以恢复授权和 `NativeAlbumHost::recover` 只读核对，输出 `writes=0 readbacks=1 digest_match=1`，任务转 Done；随后重复核对、迟到执行、完成后控制均被拒，迟到回执返回 Complete，输出文件 inode、长度与密文字节不变。`done-reopen` 重开 Done 后重新绑定视图，重复核对、迟到执行、迟到回执与控制继续全部拒绝，输出仍为一份。
7. **导出完成但回执丢失先核对已有结果。** 写入使用 `LostHost`：底层加密写出并读回成功后向核心返回错误，任务落盘 Submitted 且输出恰有一份，内存任务被封锁、子进程退出。重开进程 `reconcile` 只调用一次回读，不重写，摘要与第二张封面预览一致，`Done` 后回执与 `Write::Verified` 一致；父进程再次重开核对回执、封面 2、进度 3、草稿和访谈 5 段均保留。
8. **保留原回归。** `album_pause` 原四项测试与新增组合测试共 5 项全部通过；默认 175 项库单测、8 项集成用例、4 项文档测试通过，实验夹具 179 项库测试通过；依赖树与 `b2600c2` 一致，Java/JNI 标记未命中。

## 未验边界

本证据只覆盖共用 Rust 核心在隔离环境中的状态机、加密临时目录、同机子进程和合成语音/访谈/清单；真实模型、真实录音与播放入口、系统目录授权、受保护密钥、独立防回滚、真实跨设备网络、Mac/Android 原生界面和物理设备均未验证。子进程为同机测试二进制，不是生产宿主；授权为内存策略，不是平台授权。不能将本记录写成端上验收或正式产品能力。
