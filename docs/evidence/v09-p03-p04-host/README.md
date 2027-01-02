# 事项 105 第一阶段：P03/P04 宿主接线证据（2027-01-02）

## 基线与范围

- 仓库：`git@github.com:gouzil/pawko.git`，工作树 `$WORKSPACE`（指本仓库工作树根，即本分支检出目录；下文同）。
- 分支：`gouzil/pawko-105-p03-p04`；基线 `origin/main` = `8dc87f18e2f369d9b00307b3db905546c1bc4744`。
- 提交：本分支 `gouzil/pawko-105-p03-p04` 的提交（`git rev-parse HEAD`；不含合并，未开 PR、未发布）。
- 环境：`java` / `javac` / `jar` 不在 PATH（`/tmp/pawko105-nojava/bin`，`command -v` 均为空）；隔离 `CARGO_HOME=/tmp/pawko105-cargo`、`TMPDIR=/tmp/pawko105-tmp`；`NSH_BIN` 指外部 NSH 工具的可执行文件路径（实测 `nsh 0.11.1 (9b9260c)`），`NSH_SOURCE` 指该 NSH 源码检出目录（HEAD `9b9260cd8ce04e797729e424c6188f79715bce85`，干净）；二者在证据输出中均写作占位符，实际路径由运行环境提供。
- 路径占位：`$WORKSPACE` 指本仓库工作树根（本分支检出目录）；`$NSH_BIN` / `$NSH_SOURCE` 指外部 NSH 工具路径；`~/...` 指用户主目录；`/tmp/...` 为临时路径。证据中的命令输出经 `docs/evidence/v09-p03-p04-host/sanitize.sh` 过滤后再写入，重新生成时不会带回本机绝对路径。
- 约束：只用内置实现和模拟鉴权服务；不开放第三方安装、不引入内置识人、不做账目传输、不引入新依赖；不改 Mac 壳界面与既有八条配方名；不改 `android/`、`personal/`；未触碰 `pawko-mac-desktop-v07` 的未提交内容（仅用 `git show` 只读参考其历史脚本）。
- 验收原文：「优先验证 P03、P04。切换 Agent 和调度不丢进度、第二张封面、草稿和待确认状态，不扩大授权，不打断并行访谈。旧执行方不可写，回执未知先核对，迟到、重复、离线重连及重启后仍只有一份结果可回读。……只用内置实现和模拟鉴权服务，不开放第三方安装、内置识人或账目传输。不发布或合并。用无 Java 工具链的环境复测，核对构建和进程记录、依赖及交付产物。旧版测试仅作对照。」

## 结论摘要

- 在「只用内置实现和模拟鉴权服务」的范围内，P03 与 P04 的场景已通过**现版 Mac 壳的真实宿主路径**跑通：驱动真实 `build/PawkoMainDesktopTest` 进程（现版 `mac/Main.swift` + 现版 NSH 桥 `mac/nsh-host/lib.rs` + 内置 `shared/album-ui` 相册页），任务快照经 `pawko_desktop_task_read`，相册页经 `nshCreate`/`nshUpdate`/`nshConfirm` → `nshCallback` → `nshIntent` → `hostAlbumIntent` → fixture C ABI，任务详情动作经 tasks-ui 的「操作 回读受保护结果」回调。
- 新增可撤销模拟解锁会话 `mac/nsh-host/host_session.rs`（仅 `desktop-view-test` 编译）：进程启动即 `Locked`；锁定、撤权、过期、存储不可用、其他用户、`sessionDidResignActive` 时，任务快照、相册操作与对话/访谈读取全部拒绝；重新解锁会推进会话代际，旧票据与旧回调保持失效。发布构建保持 `Locked`，且不含模拟鉴权符号。
- P04 换调度：旧执行方票据被拒；写后丢回执时状态为「导出结果未知 · 只可核对」，只读核对 1 读 0 写且不匹配时保持待定、不重发；重连后一次匹配读取完成并拒绝重复；重启后仍只有一份密文输出可回读，输出文件 inode/大小/时间/权限/sha256 全程不变。
- 九条配方全部退出 0：八条既有配方（`build-pawko-main`、`build-pawko-companion`、`mac-shell-test`、`window-test`、`native-test`、`mac-v07-host-test`、`mac-native-session-test`、`mac-core-contract-test`）与新增 `v09-p03-p04-host-test`；先 `rm -rf build` 干净重建后重跑，其中 `native-test` 首跑遇既有 vault flock 偶发失败，重试后通过（见「命令与结果」）。
- 未验项见文末：真实模型、真实录音/麦克风、真实系统授权/平台解锁、真实断网、物理手机、双端同版、真实密钥托管与防回滚等**未验**；因此不声称 P03/P04 的真机全项验收已完成，仅声称宿主路径在模拟鉴权与内置 fixture 下通过。

## 路径说明：真实壳宿主路径 vs 仅测试 fixture

| 组成部分 | 归属 | 说明 |
|---|---|---|
| `build/PawkoMainDesktopTest`（`mac/Main.swift`） | 现版壳真实二进制（测试构建） | 以 `-D PAWKO_NSH -D PAWKO_NSH_TASKS -D PAWKO_NSH_CHAT -D PAWKO_TESTING -D PAWKO_DESKTOP_TEST` 编译；界面与发布壳相同，宿主相册接线仅在 `#if PAWKO_TESTING && PAWKO_DESKTOP_TEST` 且 `PAWKO_M02_PHASE` 非空时启用（`hostAlbumMode`） |
| `mac/nsh-host/lib.rs`、`desktop_view.rs`、`desktop_chat.rs`、`shared/album-ui/App.tsx` | 现版宿主真实路径 | `nshCreate`/`nshUpdate`/`nshConfirm`/`nshReply` 与 `pawko_desktop_task_read`/`pawko_desktop_task_invalidate`/`pawko_desktop_chat` 均为发布壳同源代码 |
| `mac/nsh-host/host_session.rs` | **仅测试**（`desktop-view-test`） | 模拟鉴权服务的可撤销解锁会话；发布构建不编译、不含符号 |
| `mac/nsh-host/album_entries_fixture.rs`、`album_control_fixture.rs`、`upgrade_fixture.rs`、`desktop_chat_fixture.rs`、`desktop_fixture.rs` | **仅测试**（`desktop-view-test`） | 内置合成相册/访谈/回执 fixture；发布构建不编译 |
| `test/mac-v07-host/p03_p04_host_test.py` | 测试驱动 | 通过壳自己的 stdin/stdout 文本协议与 NSH 控件按压驱动真实壳进程；broker 是 `host_test.py` 的同一 Unix socket 协议（经 `PAWKO_HOST_BROKER_FD` 传入，壳的 stdin 仍归文本协议） |
| `--m05-executor` 子进程 | 真实壳二进制（测试构建） | `InterviewWorker::launch()` 重新拉起同一个壳二进制处理访谈分段；转写文本为合成内容（`合成访谈第一段/第二段/第三段`） |

**不是真实环境的部分**：解锁会话是模拟鉴权服务（非 Touch ID/Keychain/平台登录）；`PAWKO_HOST_SESSION_INHERIT` 只是测试专用的会话代际继承值，不是经独立认证或可跨进程撤销的令牌；相册照片、访谈转写、导出密文是内置合成数据；「离线」用 `/usr/bin/sandbox-exec` 拒绝输出文件的读/写来模拟结果端点不可达（任务库仍可读，与 v07 历史脚本一致），不是真实断网；没有真实模型、录音、系统授权、物理手机、双端同版。`docs/MACOS_V09_P03_*.md`、`docs/MACOS_V09_P04_*.md` 等旧宿主历史文档仅作对照，未作为本证据的结果。

## 改动清单

| 文件 | 改动 |
|---|---|
| `mac/nsh-host/host_session.rs`（新增） | 仅测试的可撤销模拟解锁会话：`Mode{Inactive,Unlocked,Locked,Revoked,Expired,StorageUnavailable,OtherUser}`、代际 `generation`、`gate_discover()`、`evidence()`、`chat_evidence()`、`invalidate()`、`generation()`（仅 Unlocked 返回）、`control(op)`（`0` 激活并锁定、`1/6/8` 解锁、`2` 锁定、`3` 撤权、`4` 过期、`5` 存储不可用、`7` 其他用户、`9` 停用）；`PAWKO_HOST_SESSION` 非空时进程启动即 `Locked`；`PAWKO_HOST_SESSION_INHERIT=<gen>` 仅用于宿主解锁状态下拉起的访谈子进程（**测试专用的会话代际数值，不是经独立认证或可跨进程撤销的令牌**：子进程仅据此以同一代 `Unlocked` 启动，无该值时包括直接运行 `--m05-executor` 仍以 `Locked` 启动并拒绝）；C ABI `pawko_desktop_session_control(u32) -> bool`；含内嵌单元测试 |
| `mac/nsh-host/lib.rs` | `#[cfg(feature = "desktop-view-test")] mod host_session;` |
| `mac/nsh-host/desktop_view.rs` | `pawko_desktop_task_invalidate()` 在测试构建下同时 `host_session::invalidate()` 与 `fixture::invalidate_session()` 再重绑 `NativeSource`；`fixture` 模块提升为 `pub(crate)` |
| `mac/nsh-host/desktop_fixture.rs` | `CaseHost`/`CaseSource` 的 `current_scope`/`evidence`/`read`/`discover`/`open`/`generation` 在 `host_session::active()` 时经会话门禁与 `host_session::evidence()` 返回证据；新增 `invalidate_session()` 转发到 album fixture |
| `mac/nsh-host/album_entries_fixture.rs` | `DiscoveryHost`/`DiscoverySource` 同上门禁与证据；`Trial::call` 顶部要求会话已解锁；`session_invalidated()` 在锁定/撤权/过期/存储不可用/其他用户/失效时丢弃打开的任务、待确认与票据；`verify_output()` 在会话激活时改用 `host_session::evidence()` 绑定 `Session`（结果回读同样受会话门禁约束） |
| `mac/nsh-host/desktop_chat_fixture.rs` | `MockSession::current` 在会话激活时返回 `host_session::chat_evidence(scope)`；`broker()` 支持 `PAWKO_HOST_BROKER_FD`（壳的 stdin 归文本协议）；`InterviewWorker::launch()` 仅在宿主会话 `Unlocked` 时向子进程传入 `PAWKO_HOST_SESSION_INHERIT`（测试专用代际继承值，不是安全令牌） |
| `mac/Main.swift` | 仅在 `#if PAWKO_TESTING && PAWKO_DESKTOP_TEST`：新增 `hostAlbumMode` 与宿主相册接线——`hostAlbumCall`（`pawko_test_album_entries`）、`hostAlbumIntent`（校验 NSH 意图与已存快照的 task_id/term/revision/view_id；`select` 仅接受第 2 张封面；`confirm` 走 `bind` → `approve:<ticket>`，未知回执显示「导出结果未知 · 只可核对」）、`refreshHostAlbum`、`hostAlbumResult`（`grant-result` → `result` → NSH 回读结果页）；`desktopCards` 在宿主模式下投影待确认/执行中/已完成与「回读受保护结果」动作；tasks-ui 动作与 `performAction` 接入结果回读；新增 `test-host-session` / `test-host-album` / `test-host-status` 钩子；`PawkoMainEntry.main()` 在 AppKit 初始化前处理 `--m05-executor` |
| `test/mac-v07-host/p03_p04_host_test.py`（新增） | P03/P04 真实壳驱动：会话门禁、P03 切换 Agent（含重启）、P04 换调度（含离线、重连、重启）四组场景；broker 经 `PAWKO_HOST_BROKER_FD`；离线/重连/重启进程用 `sandbox-exec` 拒绝输出文件读/写；断言输出文件身份与进程退出码，输出 `PROCESS`/`NATIVE_M05_*` 记录 |
| `test/mac-native-session/revocable.rs`、`revocable_album.rs`（新增） | Rust 契约测试：模拟解锁会话在锁定/撤权/过期/存储不可用/其他用户下拒绝任务发现、证据、对话读取，解锁换代后旧绑定 `Stale`，过期会话对话绑定被拒 `Expired` |
| `tools/test-v09-p03-p04-host.sh`（新增）、`justfile` | 新增 `v09-p03-p04-host-test` 配方与脚本；既有八条配方名未改；`build-libpawko-nsh-macos-host` 重建依赖补全 `host_session.rs`、`shared/album/src/*.rs`、`vault/*.rs`、`vendor/policy.rs` |
| `tools/build-nsh-macos.sh` | 仅测试模式复制 `host_session.rs`（`mock_auth.rs` 原已仅测试模式复制） |
| `tools/test-mac-v07-host.sh` | 重建依赖补全（`mac/nsh-host/*.rs`、`shared/album/src/*.rs`、`vault/*.rs`、`vendor/*.rs`、各 UI 入口），避免复用旧静态库 |
| `tools/test-mac-native-session.sh` | 追加运行 `revocable` 契约测试（纯 `rustc --test`，无 Java） |

## 每条场景：路径、步骤与结果

全部命令在无 Java 隔离环境执行（见文首）。驱动命令：

```
just v09-p03-p04-host-test
# 等价于 sh tools/test-v09-p03-p04-host.sh，内部：
# python3 test/mac-v07-host/p03_p04_host_test.py build/PawkoMainDesktopTest
```

驱动输出（原文见 `v09-host.txt`，为 2027-01-02 严格无 Java PATH 复跑记录）：

```
PASS session_gate: locked/revoked/expired/storage/unavailable/other-user/resign refuse task, album and chat; old tickets stay dead
PASS p03_agent_switch: cover2, old approval denied, new confirm, stale dispatch denied, single readback, worker reaped
PASS p03_reopen: interview events=3, one result digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20, output unchanged, no write
PASS p04_scheduler_switch: digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 head=5 writes=1 status=导出结果未知 · 只可核对 handoff head=7
PASS p04_offline: readback mismatch, head=8, still pending, no write, no confirm entry, output unchanged
PASS p04_query: one matching read head=10, digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 unchanged, duplicate denied, output unchanged
PASS p04_audit: restart readback head=11 digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20, late approval denied, output unchanged
V09_P03_P04_HOST_OK
```

进程记录（驱动对每个真实壳进程校验退出码 0，并收集子进程记录）：

```
PROCESS session pid=7336 rc=0
PROCESS p03-switch pid=7348 rc=0
  NATIVE_M05_SPAWN parent=7348 child=7358 unix_ms=1798876371126
  NATIVE_M05_REAP child=7358 status=0 unix_ms=1798876371229
PROCESS p03-audit pid=7364 rc=0
PROCESS p04-switch pid=7379 rc=0
PROCESS p04-offline pid=7471 rc=0 sandbox-exec
PROCESS p04-query pid=7500 rc=0 sandbox-exec
PROCESS p04-audit pid=7509 rc=0 sandbox-exec
```

（与 `v09-host.txt` 一致；进程号随每次运行变化。）

### 0. 会话门禁 `session_gate`（P03/P04 共用前置）

- 路径：真实壳宿主路径 + 模拟解锁会话（`host_session.rs`）+ 内置 fixture。壳以 `PAWKO_HOST_SESSION=1` 启动，初始 `desktop-task` 为 `{"state":"locked"}`。
- 步骤与断言：
  - 初始未解锁：壳以 `PAWKO_HOST_SESSION=1` 启动后快照为 `locked`；`init-existing`、`setup`、`snapshot-bind`、`bind`、`approve:1`、`version` 均失败（`host-album` 返回 `failed`）。此阶段不调用 `test-desktop-chat-test 0`（`Chat::open` 的首次初始化只成功一次，对话在锁定后才首次测试）。
  - 解锁（`test-host-session 1`）→ `setup` → `snapshot-bind`：任务快照变为 `present`（ID 任务 `review` rev 2 封面 1，OTHER 任务 `running` 封面 1）；选中相册卡后 NSH 显示「当前封面：第 1 张」；经 fixture 操作 `prepare-review` 选第 2 张封面（本场景不走 NSH 按钮；NSH 真实按压见场景 1）；`bind` 签发旧票；`test-desktop-chat-test 0` 返回 `desktop-chat-ok`；`version` 的 `head == 3`。
  - 锁定（`2`）：任务快照变 `locked`（任务列表清空）；相册 `version`/`bind`/`approve:<旧票>` 失败；对话 `desktop-chat-failed`。重新解锁：快照恢复 `present`（rev 4 封面 2）；`resume` 成功；旧票与未签发票审批均返回 `{"accepted":false,"unknown":false}`；`writes == 0`；重新 `bind` 签发新票 T2。
  - `sessionDidResignActive`（`test-desktop-resign`）：快照变 `locked`（任务清空）；`version`/`bind`/`approve:T2` 失败；对话 `desktop-chat-failed`。重新解锁后原生源保持 `locked` 直到重新 `snapshot-bind`；重新绑定后快照为 `present`（rev 6 封面 2），代际已推进；旧票 T2 审批与 `bind` 仍失败。
  - 撤权（`3`）：快照 `denied`；`version`/`snapshot-bind` 失败；对话失败。过期（`4`）：解锁 + `snapshot-bind` 恢复 `present` 后置为过期 → 快照 `denied`、`version` 失败、对话失败。存储不可用（`5`）：同样先恢复 `present` → 快照 `unavailable`、`version` 失败、对话失败。其他用户（`7`）：先恢复 `present` → 快照 `denied`、`version` 失败、对话失败。最后解锁 + `snapshot-bind` 恢复 `present`（review 封面 2）并确认代际推进。
- 结果：**通过**（`PASS session_gate`）。

### 1. P03 切换 Agent：`p03_agent_switch`（进程 `p03-switch`）

- 路径：真实壳宿主路径（NSH 相册页选封面、壳底部「确认导出」→ `nshConfirm` → `nshIntent` → `bind`+`approve`；`agent-switch` 由 fixture 拉起真实 `--m05-executor` 子进程处理访谈分段）。数据为内置合成相册/访谈 fixture，解锁会话为模拟鉴权。
- 步骤与断言：
  1. 解锁 → `setup` → `snapshot-bind`；`desktop-task` 为 `present`，选中 ID 相册卡，NSH 按钮「选择第 2 张封面」按压后 `review` 快照为 `revision=4, cover=2, status=review, view_id=view-first`，预览为第 2 张图。
  2. `bind` 签发旧票 T1（封面 2、待确认）。
  3. `agent-switch`：`album_control_fixture::interview_handoff` 校验草稿 `test-private-index-draft`、进度 2/2、第二张封面预览绑定、授权集合；启动访谈 worker（`NATIVE_M05_SPAWN parent=… child=…`）；切换 Agent 为 `date-first`（`NATIVE_P03_FENCE begin head=3 old=original-first new=date-first` → 并行访谈第二段 → `NATIVE_P03_FENCE published head=4` → 第三段）；校验草稿/进度/封面/待确认状态保留、旧 token 失效、新 token 有效、授权未扩大（5 项）；`NATIVE_P03_FENCE ready head=5 cover=2 progress=2 draft=same grants=5 stale=denied writes=0`；worker 正常回收（`NATIVE_M05_REAP child=… status=0`）。
  4. 旧票 T1 审批：`{"accepted":false,"unknown":false}`（不扩大授权）。
  5. 重新 `bind` 新票 T2，经壳底部「确认导出」（`test-primary-action` → `nshConfirm` → `confirm|…|0` → `bind` + `approve:T2`）：`{"accepted":true,"unknown":false}`，处于派发挂起（`writes=0`）。
  6. `agent-dispatch:<T1>`：先以旧 token 走真实 `task.execute`（`reject_dispatch`：`Denied` 且宿主调用 0 次），再以当前 token 导出一次（`writes=1`，`Done`，rev 8、head 8：`Submitted` 在 head 7，写后读回 `Verified` 推进到 head 8；随后的结果回读不再推进 head）。
  7. 完成卡出现「已完成 · 进度 2/2 · 封面第 2 张」与任务动作「回读受保护结果」；按压后 `grant-result` → `result`（`verify_output`）打印 `NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947`；NSH 结果页显示「已完成」「已回读唯一导出 · 第二张在前」「当前封面：第 2 张」「当前封面预览」。
  8. 输出文件：恰有一个 `out_<ID>`（979 B，mode 600）。
- 结果：**通过**。

### 2. P03 重启后只读回读：`p03_reopen`（进程 `p03-audit`，`PAWKO_M02_PHASE=agent-audit`）

- 路径：真实壳宿主路径（新进程、同一 `TMPDIR`、broker 头由驱动续接）；对话读取经 `PAWKO_HOST_BROKER_FD` 与真实壳的 `desktop-chat` 路径。
- 步骤与断言：
  1. 新进程启动为 `locked`；解锁 → `init-existing` → `resume`：审计重开要求 `Done`/封面 2/已确认/Agent 为 `date-first`，重绑视图 `agent-readback`（head 9、rev 9）。
  2. `desktop-task` 为 `present`，ID 任务 `done`、rev 9、封面 2；`test-desktop-chat-test 0` 返回 `desktop-chat-ok`（重开对话，主页面选中）。
  3. `agent-events`：要求 `export.write` 未授权且 `interview_read()` 为 `Some((3,3,false))`（三段访谈事件、访谈仍在进行/未暂停，第三个值 `phase==Paused` 为 `false`）→ `{"events":3}`；未重发任何写入。
  4. 选中已完成卡，按压「回读受保护结果」：`grant-result` + `result` → `NATIVE_P03_RESULT` 摘要与切换进程一致；`version` 为 `head=9, writes=0`。
  5. 输出文件身份（inode/size/mtime/ctime/mode/sha256）与切换进程完全一致，仍只有一个输出文件。
- 结果：**通过**。

### 3. P04 换调度：`p04_scheduler_switch`（进程 `p04-switch`）

- 路径：真实壳宿主路径（NSH 选封面、壳底部确认 → `bind` → `approve`）；`scheduler-handoff` 由 fixture 执行换调度（重绑视图 + `switch_scheduler`）并做租约级旧 token 校验。**与 P03 的区别**：P03 的旧执行方拒绝是旧 token 走真实 `task.execute`（`reject_dispatch`，0 宿主调用）；P04 换调度后的旧 token 拒绝由 `lease.check_dispatch`/`lease.verified` 校验覆盖，未对已退休 writer 的 token 再走一次完整 `task.execute`+写宿主路径（原因见未验项第 13 条）；真实 `task.execute` 拒绝发生在离线/重连进程（当前 token → `Denied`、0 调用 0 读）。
- 步骤与断言：
  1. 解锁 → `setup` → `snapshot-bind`；选 ID 相册卡 → NSH「选择第 2 张封面」（rev 4、封面 2、待确认）。
  2. 先 `bind` 一张旧票（用于切换后核对）；再经壳底部「确认导出」：`bind` T1 → `approve:T1`。`scheduler-switch` 下 `Album::approve` 先 `confirm()`（rev 5、Running、head 4），再 `export(T1)`：真实写入并读回一次后丢弃回执（`NATIVE_P04_WRITER head=5 digest=9l3ok… write_readback=1 ack=dropped`），`task.execute` 返回 `Unknown` → 任务 `blocked`、租约 `blocked`、写入计数 1、状态保持 `running`（不回滚为可确认）。
  3. 壳收到 `{"accepted":false,"unknown":true}`：状态栏为「导出结果未知 · 只可核对」（`test-host-status` 校验）；`desktop-task` 为 `running`、rev 5、封面 2，卡片为「执行中 · 进度 2/2 · 封面第 2 张」，无确认入口（`test-confirm-entries == 0`）。
  4. `scheduler-handoff`：要求无活动会话、`writes==1`、`head==5`；重绑 `mac-handoff`（head 6）、切换调度为 `priority`（head 7）；租约级校验旧 token 过期：`check_dispatch` 对 `writer`/`previous`/`current` 均为 `Stale`，`verified` 对 `writer`/`writer`/`previous` 均为 `Stale`（未用旧 writer token 再执行一次完整 `task.execute`）；`NATIVE_P04_HANDOFF head=5->6->7 rebind=1 switch=1 late=3 dispatch=0 grants=4 source=0 lookup=0 writes=1`。
  5. 切换后旧票审批 `{"accepted":false,"unknown":false}`；重新 `bind` 失败（任务不再处于待确认）。
- 结果：**通过**。

### 4. P04 离线（丢回执后只读核对不匹配）：`p04_offline`（进程 `p04-offline`，`PAWKO_M02_PHASE=scheduler-offline`，`sandbox-exec` 拒绝读+写输出文件）

- 路径：真实壳宿主路径 + 内置 `upgrade_fixture::reconcile_pending`；OS 级拒绝仅针对已写出的密文输出（模拟结果端点不可达）。
- 步骤与断言：
  1. 新进程 `locked` → 解锁 → `init-existing` → `resume`：`scheduler-offline` 重开撤销 `album.read`，重绑 `offline-check`（head 8、rev 8，租约写状态 `submitted`），进入对账。
  2. 对账：先用当前 token 调真实 `task.execute` → `Denied`（宿主调用 0、读取 0，不重发未知写入；恢复出的任务 `preview_authority` 为进程内字段，反序列化后为 `None`，因此 `execute` 在预览授权校验即被拒，fixture 另行断言 `lease.check_dispatch` 对当前 token 拒绝）；只读核对一次：`NATIVE_P04_CHECK matched=false reads=1 writes=0`；结果保持待定（`Unknown`），`NATIVE_P04_OFFLINE head=8 checks=1 matches=0 writes=0 receipt=none`。
  3. 壳侧：`desktop-task` 为 `running`、rev 8、封面 2（「执行中 · 进度 2/2 · 封面第 2 张」）；无确认入口（`test-confirm-entries == 0`）；`version` 为 `head=8, writes=0`。
  4. 输出文件身份不变，仍只有一个输出文件。
- 结果：**通过**。

### 5. P04 重连（核对匹配、重复核对被拒）：`p04_query`（进程 `p04-query`，`PAWKO_M02_PHASE=scheduler-query`，`sandbox-exec` 拒绝写输出文件）

- 路径：真实壳宿主路径 + 内置 `upgrade_fixture::reconcile_pending` + 壳 NSH 结果回读。
- 步骤与断言：
  1. 新进程 `locked` → 解锁 → `init-existing` → `resume`：撤销 `album.read`，重绑 `query-only`（head 9、rev 9、`submitted`），进入对账。
  2. 对账：真实 `task.execute` → `Denied`（0 调用 0 读，不重发；与离线进程相同，恢复任务的进程内 `preview_authority` 为空且 `lease.check_dispatch` 拒绝当前 token）；只读核对一次匹配：`NATIVE_P04_CHECK matched=true reads=1 writes=0` → 写入结果 `Written`，任务 `Done`、回执摘要写入、rev 10、head 10；再次核对被拒（重复被拒，读取仍为 1）；`NATIVE_P04_MATCH head=10 checks=1 matches=1 duplicate=denied writes=0`。
  3. `p04-result`：校验 `export.write`/`album.read`/`export.reconcile` 均未授权，打印 `NATIVE_P04_AUDIT head=10 writes=0 approval=0 source=0`。
  4. 壳侧：`desktop-task` 为 `done`、rev 10、封面 2（「已完成 · 进度 2/2 · 封面第 2 张」）；`test-confirm-entries == 0`；按压「操作 回读受保护结果」→ `grant-result` → `result` → `NATIVE_P04_RESULT digest=9l3ok… bytes=947 deliveries=1 cover=2`；NSH 结果页显示「已完成」「已回读唯一导出 · 第二张在前」「当前封面：第 2 张」「当前封面预览」。
  5. `version` 为 `head=10, writes=0`；输出文件身份不变、仍只有一个输出文件。
- 结果：**通过**。

### 6. P04 重启后只读回读：`p04_audit`（进程 `p04-audit`，`PAWKO_M02_PHASE=scheduler-audit`，`sandbox-exec` 拒绝写输出文件）

- 路径：真实壳宿主路径 + 内置审计重开与 `verify_output`。
- 步骤与断言：
  1. 新进程 `locked` → 解锁 → `init-existing` → `resume`：审计重开要求 `Done`/封面 2/已确认，`scheduler_state(priority, Done)`，重绑 `receipt-readback`（head 11、rev 11）。
  2. `p04-result`：`NATIVE_P04_AUDIT head=11 writes=0 approval=0 source=0`。
  3. 迟到审批 `approve:1` → `{"accepted":false,"unknown":false}`；重新 `bind` 失败（已完成任务不可再确认）。
  4. 按压「操作 回读受保护结果」→ `grant-result` → `result` → `NATIVE_P04_RESULT digest=9l3ok… bytes=947 deliveries=1 cover=2`；NSH 显示「已完成」「已回读唯一导出 · 第二张在前」。
  5. `version` 为 `head=11, writes=0`；输出文件身份与前三进程一致，仍只有一个输出文件（inode/大小/时间/权限/sha256 全同）。
- 结果：**通过**。

## 命令与结果

完整摘要见 `recipes.txt`（由 2027-01-02 先 `rm -rf build` 干净重建后、严格无 Java PATH 的九次 `just` 运行生成）；驱动原文见 `v09-host.txt`（干净重建后完整复跑）；发布检查见 `release-hygiene.txt`（干净重建后的产物）；首败见 `first-failures.txt`。复现：`sh docs/evidence/v09-p03-p04-host/repeat.sh`（其输出经 `docs/evidence/v09-p03-p04-host/sanitize.sh` 过滤，把本机绝对路径替换为 `$WORKSPACE` / `$NSH_BIN` / `$NSH_SOURCE` / `~/...`；重新生成证据时同样应经该脚本过滤）。

严格无 Java PATH 首跑时，`just native-test` 因隔离目录 `/tmp/pawko105-nojava/bin` 缺少 `rustdoc` 而失败（`error: could not execute process rustdoc ... No such file or directory (os error 2)`）；补 `rustdoc` 符号链接（指向 `stable-aarch64-apple-darwin` 工具链 bin，该目录无 `java`/`javac`/`jar`）后，九条配方全部重跑退出 0。

随后为排除旧产物复用，先 `rm -rf build` 做干净重建，再在严格无 Java PATH 下重跑九条配方：八条首跑即退出 0；`just native-test` 干净重建后首跑 exit 2，失败于既有 `shared/album` vault flock 测试的并行偶发 `WouldBlock`（`vault::tests::encrypted_checkpoint_reported_error_requires_recovery`，`src/vault.rs:547:102`；重试 1 又失败于同类 `vault::task_index::tests::three_entries_share_only_metadata_across_reopen_and_update`，`src/vault/task_index.rs:386:37`；重试 2、重试 3 均 exit 0，178 passed + 6 + 1 + 4）。`shared/album` 本次未修改，属既有偶发；干净重建后单独复跑 `just native-test` 亦 exit 0。记录见 `recipes.txt` 与 `first-failures.txt` 第 10 条。

| 命令 | 退出码 | 结果摘要 |
|---|---|---|
| `just build-pawko-main` | 0 | 生产静态库 + `build/PawkoMain` 构建成功（`desktop-view` 特性，无 `PAWKO_TESTING`） |
| `just build-pawko-companion` | 0 | `build/PawkoCompanion` 构建成功 |
| `just mac-shell-test` | 0 | `tools/test-mac-shell.py build/PawkoMainTest`、`--companion` 与三份内置 UI 测试（album-ui 7 项、task-ui 2 项、conversation-ui 1 项）全部通过 |
| `just window-test` | 0 | `WindowFixtures.app` A04 单次使用/变更/恢复/撤权/离屏拒绝全部 PASS |
| `just native-test` | 0（干净重建后首跑 2，重试通过） | `shared/album` cargo test：178 passed + 6 + 1 + 4 + 1，0 failed；干净重建后首跑遇既有 vault flock 偶发 `WouldBlock`（见上），重试 2 次后通过，单独复跑亦 exit 0 |
| `just mac-v07-host-test` | 0 | 任务投影 case 0–11、生产壳锁定态与拒绝对话桥、生产卫生（无测试选择器/fixture/选图，无 JVM/JNI，只读符号）、对话会话（同任务状态/重开/旧迟到回调/撤权/冻结/溢出/锁定/过期）全部 PASS；`V07_HOST_TEST_OK` |
| `just mac-native-session-test` | 0 | `check` 4 passed、`fd-check` 1 passed、新增 `revocable` 2 passed（含 `host_session::tests::session_gate_refuses_lock_revoke_expire_and_storage_loss` 与 `contract::mock_unlock_session_refuses_and_stays_revocable`），无 Java |
| `just mac-core-contract-test` | 0 | 核心契约（含 vault 写后丢结果核对、重启回读、禁用运行时拒绝旧确认等）全部通过 |
| `just v09-p03-p04-host-test`（新增） | 0 | 7 条 PASS + `PROCESS` 记录 + `V09_P03_P04_HOST_OK` |

首败记录（照实，详见 `first-failures.txt`）：首跑 `OTHER_ID` 写错（`TypeError`）；二跑缺 `m03-private-install` 目录导致对话打开失败；P03 首次 `agent-switch` 失败于 `album_control_fixture.rs:180`（子进程默认锁定退出 2，改为宿主解锁时向子进程传递会话代际继承值 `PAWKO_HOST_SESSION_INHERIT`，测试专用、非安全令牌）；P04 首次 `scheduler-offline` 失败于 `upgrade_fixture.rs:323`（输出文件仍可读导致核对匹配，改为 `sandbox-exec` 拒绝读输出）；随后驱动 revision 断言与 fixture 实际值不符、NSH 按压竞态；新增 Rust 契约测试首跑因 `Session` 无 `Debug` 与假 Authority 不反映锁定而修正；严格无 Java PATH 首跑 `native-test` 因隔离目录缺 `rustdoc` 失败，补符号链接后九条配方重跑全部退出 0；干净重建后 `native-test` 首跑又遇既有 vault flock 并行偶发 `WouldBlock`（重试 1 仍遇同类，重试 2、3 通过），`shared/album` 未改动。

## 发布产物检查

详见 `release-hygiene.txt`。要点：

- 隔离 PATH 中 `java`/`javac`/`jar` 均不存在。
- 干净重建后的发布产物 `build/libpawko_nsh_macos_host.a`（132,085,592 B）、`build/PawkoMain`（66,552,840 B）、`build/PawkoCompanion`（66,560,976 B）不含：`host_session`、`pawko_desktop_session_control`、`mock-auth-host`、`PAWKO_HOST_SESSION`、`PAWKO_HOST_SESSION_INHERIT`、`fixture-user`、`fixture-device`、`synthetic-chat-user`、`isolated-mac`、`test-private-index-draft`、`pawko_test_album_entries`、`NATIVE_P03`、`NATIVE_P04`、`NATIVE_M05`、`test-host-session`、`test-host-album`、`test-host-status`、`test-desktop`、`host-session-ok`、「回读受保护结果」、`PAWKO_M03_PHASE`、`PAWKO_M02_PHASE`、`m03-private-install`、`mock_auth`、`MockAuth`、`JNI`、`JVM`、`java/lang`、`java/`。
- 原始字节里的 `Java` 仅命中 `JavaScript`（WebKit/NSH）、`Javanese`（文字名）、`DW_LANG_Java`（DWARF 常量）。
- `nm` 发布静态库与 `PawkoMain` 无 `host_session|session_control|fixture|mock_auth|test_album|desktop_test|desktop_chat_test` 符号；`PawkoMain` 的 `pawko_desktop_*` 符号仍只有 `_pawko_desktop_task_invalidate`、`_pawko_desktop_task_read`、`_pawko_desktop_chat`。
- 测试壳 `build/PawkoMainDesktopTest`（干净重建后）含预期测试标记（`pawko_desktop_session_control`、`mock-auth-host`、`PAWKO_HOST_SESSION`、`test-host-session`、`test-host-status`、「回读受保护结果」、`pawko_test_album_entries`、`NATIVE_P03`、`NATIVE_P04`；`test-host-album` 实测不存在，不在列表中），证明场景确实经测试构建运行。
- 构建隔离：`tools/build-nsh-macos.sh` 仅在 `PAWKO_DESKTOP_VIEW_TEST=1` 时复制 `host_session.rs`/`mock_auth.rs` 并启用 `desktop-view-test`；生产特性为 `task-list,chat-ui,desktop-view`；`mac/nsh-host/lib.rs` 用 `#[cfg(feature = "desktop-view-test")]` 排除 `host_session` 与全部 fixture；`mac/Main.swift` 宿主相册接线全部位于 `#if PAWKO_TESTING && PAWKO_DESKTOP_TEST`。
- 依赖：未新增任何 Rust/Swift/Python 依赖；`Cargo.lock` 未变；测试驱动仅用 Python 标准库与系统自带 `/usr/bin/sandbox-exec`。

## 未验项（照实列出）

以下均**未验证**，本证据不覆盖、不冒充：

1. **真实模型**：未接真实 LLM/语音模型；访谈与任务内容均为内置合成 fixture。
2. **真实录音/麦克风**：未采集真实音频；`voice-*` 相关仅沿用既有 fixture，本阶段未新增真实录音验证。
3. **真实系统授权与平台解锁**：解锁会话是测试专用模拟鉴权服务（`host_session.rs`），不是 Touch ID、Keychain、Secure Enclave 或真实平台登录；真实密钥托管、防回滚、签名发布锚点仍未实现（与 `docs/MACOS_V09_P04_SCHEDULER.md` / `desktop_chat.rs` 的既有缺口一致）。
4. **真实断网/真实离线**：离线场景用 `/usr/bin/sandbox-exec` 拒绝输出文件的读/写来模拟结果端点不可达；未做真实网络分区、真实远端执行设备离线或跨机重连。
5. **物理手机 / 第二端设备**：未连接物理手机；`OTHER` 任务只是同一进程/同一 `TMPDIR` 内的合成第二任务。
6. **双端同版**：未验证 Mac 与 Android（或第二台 Mac）同版本联跑。
7. **真实相册素材/选图授权**：照片为内置 1×1 测试 PNG；未接系统相册或真实用户素材。
8. **真实模型切换的对话质量**：P03 的 Agent 切换（`original-first` → `date-first`）与访谈文本均为 fixture 合成，未验证真实模型响应质量或真实并行访谈延迟。
9. **发布壳真实任务视图**：生产 `NativeSource` 始终返回 `Locked`，发布壳只显示锁定态（与 PR #10 一致）；本阶段未实现真实平台会话接入，也未改变发布界面。
10. **多机/多用户隔离与安全边界**：仅在单机同一用户下运行；未做真实攻击者、文件系统权限对抗、沙箱逃逸等安全评估。
11. **旧版历史证据**：`docs/MACOS_V09_P03_*.md`、`docs/MACOS_V09_P04_*.md` 及 v07 脚本只作对照；本阶段没有在 v07 旧 AppKit 宿主上重跑，也没有修改其工作区。
12. **真机界面截图**：本阶段未改界面、未新增截图证据；界面文本与控件断言由壳的 NSH 无障碍标签与 `test-report` 覆盖。
13. **P04 已退休执行方的完整写入尝试**：P04 换调度后的旧执行方拒绝由租约级 `check_dispatch`/`verified` 校验覆盖（`scheduler_handoff` 内对 `writer`/`previous`/`current` 的 `check_dispatch` 与 `verified` 均断言 `Stale`，标记 `dispatch=0`）；未对旧 writer token 再走一次完整 `task.execute` + 写宿主回调路径。原因是按移植 fixture 的语义：恢复出的任务 `session_live=false`、`preview_authority=None`（进程内字段不随序列化恢复），`execute` 会在预览授权校验即返回 `Denied` 而到不了租约栅栏；旧内存任务在丢回执后已 `blocked`，`NativeAlbumHost::new` 也会拒绝；旧 writer token 不暴露给驱动。离线/重连进程的真实 `task.execute` 拒绝也因此先命中预览授权校验（fixture 另行断言 `lease.check_dispatch` 拒绝当前 token）。P03 已覆盖旧 token 的真实 `task.execute` 拒绝（`reject_dispatch`，`Denied` 且 0 宿主调用）。
14. **跨进程会话继承与撤销**：`PAWKO_HOST_SESSION_INHERIT` 为测试专用代际继承值，不是独立认证/可撤销令牌；已拉起的 `--m05-executor` 子进程不会单独感知父进程之后的锁定/撤权（场景中 worker 在切换完成时已回收）；真实实现需用平台绑定的凭证与跨进程撤销。

## 剩余工作（后续阶段建议）

- 用真实平台解锁会话（Keychain/Touch ID 或受信任平台登录）替换模拟 `host_session.rs`，并保留同样的锁定/撤权/过期/存储不可用/代际语义；把生产 `NativeSource` 从恒定 `Locked` 接入真实来源。
- 在真实模型、真实录音、真实系统授权、真实断网、物理手机与双端同版环境复测 P03/P04，并补齐 `docs/V09_60_ITEM_EVIDENCE.md` 与 `docs/P10_HOST_HANDOFF.md` 中 P03/P04 的未验行。
- 视需要为 `desktop_view`/`host_session` 增加发布形态的集成测试（当前 `host_session` 仅测试构建编译），以及把 `pawko_desktop_task_invalidate` 与平台会话失效事件的接线推广到真实会话源。
- 补真实多机写入者竞争与 P04 已退休 writer token 的完整 `task.execute` + 写宿主回调 0 次尝试（当前 P04 旧执行方拒绝由租约级 `check_dispatch`/`verified` 覆盖；离线/重连进程的真实 `task.execute` 均返回 `Denied` 且 0 调用 0 读；P03 的旧 token 已由 `reject_dispatch` 真实执行拒绝）。
