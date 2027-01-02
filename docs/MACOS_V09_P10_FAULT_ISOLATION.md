## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `86979ad64d1a194ffa608013642d614f4c081429`（2026-12-30 14:18:18 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac v0.9 P10 内置服务故障隔离、恢复与旧票据拒绝（隔离 Mac 证据）

## 结论与范围

代码 `3724e45`（基于 `42d1168`，共用相册 `6d8991e` 固定归档，未升级或改写共用核心）。隔离 `PawkoTest.app` 沿用测试专用「服务」页与宿主模块 [services_fixture.rs](../mac/nsh-host/services_fixture.rs)，在页面新增「故障隔离与恢复」区与三个真实 NSH 控件（确认旧进程已停止、关闭故障项 画册、启动 画册）。正式 `Pawko.app` 不编译该模块与页面，构建扫描无相关符号或标记，正式配置保持锁定；未启用第三方安装、正式动态加载或正式服务启动。

本记录覆盖 Mac 端隔离测试包内的 P10 场景：内置服务初始化失败时隔离故障项，另一内置实现/实例与无关任务继续运行；真实本机子进程非零退出后旧服务票据、旧回调失效，待确认任务不重派；跨进程重开/重启保留故障与停用决定，启动前须确认旧进程已停止、显式关闭故障项并授权；恢复后再次失败保持隔离、不静默回退、不清空个人数据。声明、授权、远端/无关任务数据、个人数据和故障注入条件均为合成或受控输入，不代表真实平台服务或真实用户数据。

## 接入的共用核心契约

- `pawko_album::supervisor::{AlbumSupervisor, IsolationStore, IsolationState, Fault, InitOutcome, Recovery}`：持久隔离状态、故障项、阻断、显式确认旧进程停止（`acknowledge_stopped`）、关闭故障项（`enable`）、停用（`begin_disable`）、启动（`start`）与崩溃轮询（`poll_and_recover`）。隔离状态由测试宿主 `FileStore` 原子写入隔离 `TMPDIR` 下 `pawko-service-p10/state.json`（0700 目录、0600 文件、临时文件 + `fsync` + `rename` + 目录 `fsync`）。
- `pawko_album::handoff::{Lease, Write, Error}`：待确认任务租约。首次进程提交 `export` 进入 `Submitted` 并落盘；崩溃后重复提交返回 `Pending`（不重派）；重启换手推进 agent 代次后旧票据返回 `Stale`，新票据重复提交仍为 `Pending`，写入状态保持 `Submitted`。
- `pawko_album::services::{AlbumRuntime, AlbumTicket}` 与 `policy::Policy`：服务实例票据、监听回调与授权。崩溃或重启恢复后旧 `AlbumTicket` 的 `current`/`render`/`dispatch` 均拒绝，旧回调不执行；授权按作用域显式授予，恢复前撤销状态下 `start` 阻断。
- `pawko_album::render` 的两个内置布局：`画册` 输出 `<figcaption>`，`紧凑` 输出 `<small>`；页面「生效」与「观测」由 supervisor 实际渲染结果推导（能渲染为受监管本机进程，否则宿主健康检查）。

## 故障定位展示

页面隔离区显示：`故障定位 选中：画册 · 生效：… · 阻塞：是/否 · 门禁：… · 修订：N · 授权：已授权/未授权`；`故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）`（或 `无`）；`观测：… · 最近退出：73 · 恢复状态：… · 尝试：… · 启动：N 回退：N 重开：N`；`待确认任务 p10-task：已提交待确认（未重派） · 任务票据：有效/Stale（已拒绝） · 重派检查：未测试/Pending（不重派）`；`服务票据：有效/未激活/已失效 · 旧回调：已接受/未注册/已拒绝（执行 N 次）`；`无关任务 运行中 · 个人数据：完整`。门禁取值：`无`、`需确认旧进程已停止`、`需显式启用`、`需授权`、`隔离中（无回退）`。

## 实窗步骤（三个独立进程，同一隔离 `TMPDIR`）

`PAWKO_SERVICES_PHASE=fault-crash`（进程 1）：

1. 初始化 `pawko-service-p10/`：写入合成个人数据 `personal.json` 与无关任务 `peer.json`；主作用域 `p10-task` 与无关作用域 `p10-peer` 均授权；`AlbumSupervisor::new` 接管真实本机子进程（`/bin/sh` 等待标志文件后 `printf 73` 并 `exit 73`）；`AlbumRuntime` 为 `画册` 激活票据、注册监听 77 并在崩溃前成功派发一次回调；`Lease` 提交 `export`（43 位摘要）进入 `Submitted` 并落盘；无关 `AlbumRuntime` 实例（`p10-peer`）激活并渲染。界面：`故障定位 选中：画册 · 生效：画册 · 阻塞：否 · 门禁：无`、`故障项：无`、`恢复状态：运行中 · 启动：1 回退：0 重开：0`、`服务票据：有效 · 旧回调：已接受（执行 1 次）`、`个人数据：完整`。
2. `fault-crash-child` 写入标志文件使子进程以 73 退出；`fault-poll` 调用 `poll_and_recover`：真实退出被 `try_wait` 健康检查发现；初始化 `画册` 返回 `InitOutcome::Failed` → `画册` 隔离为 `RestartFailed`；回退初始化 `紧凑` 返回 `InitOutcome::Ready(Some(/bin/sleep 30))` → `Recovery::Recovered("紧凑")`，`selected` 仍为 `画册`。旧 `AlbumTicket` 失效（`current=false`、`render` 拒绝、`dispatch` 拒绝且回调仍 1 次）；待确认任务重复 `submit` 返回 `Pending`、`write` 仍 `Submitted`；无关实例与 `peer.json` 继续正常；界面显示 `生效：紧凑`、`故障项：画册：重启失败（已隔离）`、`最近退出：73 · 恢复状态：已回退到 紧凑 · 尝试：画册、紧凑 · 启动：2 回退：1`、`任务票据：有效 · 重派检查：Pending（不重派）`、`服务票据：已失效 · 旧回调：已拒绝（执行 1 次）`。输出 `NATIVE_P10_CRASH_PASS`。
3. `fault-disable-compact`：`begin_disable("紧凑")` 先置阻断并记录 `DisabledByUser`，宿主终止并回收返回的真实子进程，再 `acknowledge_stopped`；界面显示 `生效：无`、`故障项：画册：重启失败（已隔离）；紧凑：用户停用（已隔离）`、`恢复状态：已停用 紧凑`。输出 `NATIVE_P10_DISABLE_PASS`。

`PAWKO_SERVICES_PHASE=fault-recover`（进程 2，重启后恢复与再次失败）：

1. `fault-restore`：新进程 `AlbumSupervisor::restore` 读取 `state.json`，`needs_check=true` 使 `blocked=true`，保留 `画册：RestartFailed` 与 `紧凑：DisabledByUser`；主作用域未授权，无关作用域授权；`Lease` 从文件恢复，换手推进 agent 代次后旧票据 `submit` 返回 `Stale`、新票据重复提交返回 `Pending`、写入仍 `Submitted`。界面：`生效：无 · 阻塞：是 · 门禁：需确认旧进程已停止 · 授权：未授权`、`任务票据：Stale（已拒绝）`、`服务票据：未激活 · 旧回调：未注册（执行 0 次）`、`个人数据：完整`。输出 `NATIVE_P10_REOPEN_PASS`。
2. 在未确认旧进程停止时按「关闭故障项 画册」：宿主拒绝，页面显示「故障操作已失效」，故障项与阻断保持；切到首页再切回「服务」页重开视图后，故障/停用决定与待确认任务显示保持一致。
3. 依次验证三道门禁：`fault-start`（未确认）→ `Blocked`，门禁 `需确认旧进程已停止`；按「确认旧进程已停止」→ 阻塞解除、`恢复状态：已确认旧进程停止`；`fault-start`（仍隔离）→ `Blocked`，门禁 `需显式启用`；按「关闭故障项 画册」→ 仅剩 `紧凑：用户停用（已隔离）`；`fault-start`（未授权）→ `Blocked`，门禁 `需授权`，`blocked=true` 持久化；再按「确认旧进程已停止」解除阻断。
4. `fault-grant` 显式授权并激活新服务票据/监听/回调（执行 1 次）；`fault-start-fail`（初始化返回 `InitOutcome::Failed`）→ `Blocked`，`画册` 再次隔离为 `RestartFailed`，无回退（`紧凑` 未启动、`生效：无`、`阻塞：否`、门禁 `隔离中（无回退）`），旧服务票据失效、旧回调拒绝，`启动：2 回退：1`。
5. 按「关闭故障项 画册」清除故障项后按「启动 画册」：`start` 初始化返回 `InitOutcome::Ready(Some(崩溃子进程 2))` → `Recovered("画册")`；新票据激活后旧票据 `current`/`render`/`dispatch` 均拒绝；界面 `生效：画册`、`观测：受监管本机进程`、`故障项：紧凑：用户停用（已隔离）`、`恢复状态：已恢复到 画册 · 启动：3 回退：1`、`服务票据：已失效 · 旧回调：已拒绝（执行 1 次）`。
6. 写入标志使恢复后的子进程再次以 73 退出；`fault-poll`：`poll_and_recover` 仅尝试 `画册`（`紧凑` 已因用户停用而隔离被跳过），`画册` 再次 `RestartFailed`，返回 `Blocked`，`阻塞：是`、`生效：无`、`尝试：画册`、`恢复状态：已阻断（无回退）`、`最近退出：73`，旧票据/旧回调保持拒绝，个人数据完整。输出 `NATIVE_P10_RECOVER_PASS`。

`PAWKO_SERVICES_PHASE=fault-restart`（进程 3，再次失败后的重启）：

1. `fault-restore` 读取上一次失败后的 `state.json`：`画册：重启失败（已隔离）；紧凑：用户停用（已隔离）`、`阻塞：是`、门禁 `需确认旧进程已停止`、`生效：无`、`重开：2`、`启动：3 回退：1`；旧任务票据再次 `Stale`，新票据 `Pending` 不重派；个人数据完整。输出 `NATIVE_P10_RESTART_PASS`。
2. 确认旧进程停止前 `fault-start` → `Blocked`（门禁 `需确认旧进程已停止`）；按「确认旧进程已停止」后 `fault-start` 仍因隔离阻断（门禁 `需显式启用`），不启动、不回退；故障项、停用决定与个人数据保持。

## 复测与计数

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-services.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

本轮私有离线缓存由已准备缓存加 `aes-0.9.4`、`inout-0.2.6` 的 crate/src 组成，全程未联网。实际运行 `test.8cz26gIw`（2026-12-30）退出 0：

- **子进程**：23 个全部退出 0（M03 13 + M02 5 + 服务 5）。M03 锚点变化 create 42 / reopen 8 / verify 6，十组拒绝零推进；M02 与 P01/P02 既有标记全部保持。
- **进程采样**：控制器每约 50 ms 遍历被测进程子孙。`read` 9 轮 `none`；`observe` 29 轮 `sleep`；`fault-crash` 14 轮观察到 `<defunct>,bash,sh,sleep`（`/bin/sh` 在 macOS 的 `comm` 为 `bash`；`sleep` 含崩溃脚本的短循环与回退 `/bin/sleep 30`；`<defunct>` 为崩溃子进程退出到宿主 `try_wait` 回收之间的短暂状态）；`fault-recover` 33 轮观察到 `<defunct>,bash,sh,sleep`；`fault-restart` 13 轮 `none`（不启动子进程）。全部进程树未见 Java/JVM 工具；结束无残留 `pawko-service-p10`、`crash-*.flag` 或 `/bin/sleep 30`。
- **持久状态**：最终 `state.json` 为 `faults: {画册: RestartFailed, 紧凑: DisabledByUser}`、`blocked: false`、`revision: 18`；`meta.json` 为 `crash_seq: 2, exit: 73, fallbacks: 1, restores: 2, spawns: 3, starts: 3, stops: 1`；`crash-1.txt`、`crash-2.txt` 均为 `73`。`personal.json` 与 `peer.json` 在三个进程前后 inode、mtime 与字节一致；`pawko-service-p10/` 与各视图目录均为 0700，状态/租约/个人数据文件为 0600。
- **构建**：两包 arm64、严格本地签名检查通过，各 3 文件（`Info.plist`、`CodeResources`、主程序）；锁定依赖树 620 / 655 行，直接动态链接 33 / 34 项（`otool -L` 输出 34 / 35 行，含文件头）；编译警告 0。正式包导出 `pawko_services_*` 0 个、`pawko_test_album_entries` 0 个，`NATIVE_P10_`、`fault-setup`、`fault-restore`、`fault-start-fail`、`pawko-service-p10`、`p10-task`、`故障隔离与恢复` 等扫描 0 命中；隔离包导出 `pawko_services_*` 7 个（`nm` 含内部符号共 23 行匹配）。构建日志、依赖树、包与链接项无 Java/JNI/JVM。`desktop/state.rs` 2/2 通过。

## 失败与修正

- 首次全量运行中 `fault-recover` 在页面切换阶段超时：`poll()` 顶部先要求 `servicesContainer` 非空且视图已见，切到首页后视图被销毁导致后续“切回服务页”阶段永不执行。把页面切换处理移到该守卫之前后重跑通过（`test.rWmqulhy`）。
- 该轮编译出现一条 `field peer_scope is never read` 警告；移除未读字段后重建，最终轮警告为 0（`test.8cz26gIw`）。
- 本轮未遇到编译错误或依赖缺失；`pawko-mac-split-9d2/cargo` 只提供 `aes 0.9.3`/`inout 0.2.5`，私有缓存合入 `~/.cargo` 已有的 `aes-0.9.4`、`inout-0.2.6` crate 与源码后按锁文件离线构建成功。

## 未验项

- **真实服务监督与崩溃形态**：子进程是测试宿主用 `Command` 启动的 `/bin/sh` 脚本（等待标志后 `exit 73`）和回退 `/bin/sleep 30`，不是真实内置服务进程或内存故障信号；未接系统服务管理器、真实服务健康检查协议或进程组清理。
- **持久存储认证与防回滚**：`state.json`/租约/个人数据在隔离 `TMPDIR` 的私有文件中，由测试宿主原子写入；不是经认证的加密存储或独立防回滚锚点，未验证断电/写入不确定时的恢复语义（共享层对应测试不计入 Mac 宿主结果）。
- **真实授权与用户操作**：`Policy` 作用域授予、撤销与恢复由测试操作触发；三个 NSH 按钮由应用内无障碍动作按下，非真人点按，未验证真实系统授权、身份或用户确认界面。
- **真实个人数据与第三方实现**：`personal.json`、`peer.json` 为合成文件；未接入真实用户数据、真实无关任务或第三方服务；第三方安装与正式动态加载保持关闭（统计 `installs`/`dynamic_loads` 为 0）。
- **正式配置运行时**：正式 `Pawko.app` 仅构建、签名和静态检查，未启动；真实平台发现、认证远端、真实系统授权、防回滚、真机与多桌面未验。
