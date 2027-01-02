## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `1c3b2821b520a88b84d6cbbb3ec6b627a32d372a`（2026-12-31 15:04:11 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：追加“跨进程重开与撤权后旧确认”章节（`1c3b282`，代码 `b028102`）：补跨进程鉴权返回前后撤权、旧票/迟到回调/旧确认零写与显式复权后唯一导出的证据。

# Mac P07 隔离相册鉴权与唯一导出

PRD v0.9 第 22 章 P07，代码 `292ceef`，基线 `86979ad`。Mac M02 原有目录撤权、复权后旧确认拒绝、唯一写入与回读检查。新增 `PAWKO_M02_PHASE=auth` 独立安装，复用相同 [B 封面控件和 A 菜单](../mac/Main.swift)、[Rust 相册宿主](../mac/nsh-host/album_entries_fixture.rs) 和 [子进程与磁盘检查](../test/mac-m03-restart.py)。

## 输入和写入边界

两包共享相册仍取自 `6d8991e`。共用 `f2d4396` 的 `shared/album/src/lib.rs` 将 `mock_auth` 限于私有 `#[cfg(test)]` 模块，`vault.rs` 的单测直接调用库内部接口。Mac 是外部宿主，无法链接该单测模块。[测试构建](../tools/build-nsh-macos.sh) 只从本地固定提交提取原始 `mock_auth.rs`，用测试宿主的 `crate::policy` 别名绑定固定相册库，逐字节核对原文件。正式包维持锁定。

请求号来自 A 菜单绑定的 Rust 确认票。输入仅控制 `MockAuth.challenge` 的响应、回调时机和合成目录的 `Policy.revoke/grant`。复用 `Grant.current`、原票绑定的许可、任务快照和租约复核。唯一成功路径进入原 `confirm → execute → NativeAlbumHost`，由探针计数并转交真实加密写入。另经独立读取会话交付，核对 HTML、两张内置 PNG 各一次、第二张在前且首图内容相同。B 历史页回读显示第二张。

## 观测

B 的 NSH 控件从第 1 张切到第 2 张，切至其他任务再返回，收起窗口后由 A 菜单逐次提交。下表计数仅指本安装的受限导出。任务检查点和清单另计。

| 输入或事件 | 实际结果 | 累计导出 |
|---|---|---:|
| 鉴权缺失、超时、拒绝 | 分别返回 Missing、Timeout、Denied，改为通过后相同请求均 Replay | 0 |
| 已绑票，鉴权前撤目录权限 | Approved 得到 Directory，显式复权后原票 Replay | 0 |
| Approved 后暂存回调，撤目录权限 | 无关相册仍能预览、确认并推进至检查点 2，复权后原票 Replay、迟到回调失效 | 0 |
| 显式复权且新建票，A 再次确认 | 同一任务由检查点 3 到 6，唯一密文回读封面第 2 张 | 1 |
| 同一菜单重复回调及直接重交票据 | 拒绝，版本和写入计数保持，外部重新枚举仅一个对应任务的非空 `body/out_*` | 1 |

每个失败分支均检查实际写入次数、版本快照和目录中无输出。原无关任务检查点保持 2。M02 原批准安装独立写 1 份，拒绝安装和多任务发现各 0 份。P07 安装 1 份，本次全套合计 2 份受限导出。

## 复测

准备完整本地 Git 对象、已核验 NSH 0.11.1 源码与二进制、原生 Rust 工具链及私有离线 Cargo 缓存。使用空 HOME 和唯一目录，直接执行隔离包。构建、依赖与运行沿用沙箱，拒绝远端 IP 和 Java 工具执行。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-p07.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

## 离线回归与两包核对

本次干净重建通过，24 个隔离应用进程全部退出 0。M03 共 13 个，创建、重开、验证的锚点变更分别为 42、8、6，10 个禁止场景均为 0。原 M02 五个进程通过，另加上述鉴权安装。服务五个进程覆盖 P01 清单与观测、P02 依赖子集、P10 子进程退出 73、旧回调拒绝、恢复及再次失败。开发期第一次离线缓存缺 aes 0.9.4，复制现有完整缓存后补齐。测试模块最初的复制条件误放在信任审查开关下，已修到桌面测试开关，最终用仓库原命令从空构建目录复跑。

```text
NATIVE_P07_BLOCK Missing replay=refused writes=0
NATIVE_P07_BLOCK Timeout replay=refused writes=0
NATIVE_P07_BLOCK Denied replay=refused writes=0
NATIVE_P07_BLOCK Directory replay=refused writes=0
NATIVE_P07_BLOCK Pending replay=refused writes=0
NATIVE_P07_PASS late=refused peer=2 writes=0
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
```

两包均为 arm64，分别用 `codesign --verify --deep --strict` 复核通过，各 3 文件。正式、测试的离线锁定依赖树分别 620、655 行，`otool -L` 含文件头分别 34、35 行。包内容、依赖、构建日志及被测进程树检查通过，编译警告 0。对两包各自的 `Contents/MacOS/Pawko` 用 `nm` 检查 `mock_auth|pawko_test_album_entries|pawko_services_|testExportAuth|authReason|canReadAlbumResult`，正式 0 行、测试 36 行。正式包 `strings` 通过脚本全量隔离标记检查，隔离包可检出 `NATIVE_P07_` 和 `auth-callback`。结束后本轮目录下运行进程为 0。仅保留本页证据，私有离线缓存副本、两包、临时安装和日志随本轮目录清理。

## 验证范围

模拟响应和撤权使用合成身份与目录，迟到回调由同一进程显式延后。未验真实语音及其他语音命令、系统目录授权、正式鉴权、跨重启防重放、实际模型与个人数据。跳过系统面板。P07 仅记 Mac 隔离子集。

## 跨进程重开与撤权后旧确认

`b028102` 接续 `292ceef` 与 `3fbbec5`，补事项 96 记录 e1714 的跨进程缺口。新增 `PAWKO_M02_PHASE=auth-before|auth-after|auth-reopen|auth-audit`，复用同一隔离安装、[B 封面控件与 A 菜单](../mac/Main.swift)、[Rust 相册宿主](../mac/nsh-host/album_entries_fixture.rs) 和 [子进程控制器](../test/mac-m03-restart.py)，不涉及个人分账页或共用核心。

### 初始失败与单进程回归

先以 `3fbbec5` 构建的 PawkoTest 运行新控制器（`PAWKO_P07_ONLY=1`），首个进程因阶段未知退出 1，保留为该轮初始失败：

```text
M02 auth-before pid 33287 exit 1
NATIVE_TEST_FAILED: M02 mode
Native test failed: auth-before
```

`292ceef` 的单进程 `auth` 阶段保留并在完整回归中重跑通过：`NATIVE_P07_BLOCK` 五种拒绝、`NATIVE_P07_PASS late=refused peer=2 writes=0`，`auth.log` 检查点 6、写入 1。

### 两次撤权与退出

每个场景使用独立 0700 数据根和同一隔离安装。进程 1 由 B 经 NSH「选择第 2 张封面」选第二张，A 菜单绑定确认票后，在两种时点撤销模拟目录授权：

- `auth-before`：先 `auth-approved`，再 `revoke` 目录写授权，再触发 A 菜单。模拟鉴权返回 Approved 时 `policy.authorize(export.write)` 已为空，得到 `Directory`，检查点 3、写入 0。进程打印 `NATIVE_P07_STOP auth-before ticket=<id> writes=0` 后退出。
- `auth-after`：先 `auth-approved` + `auth-delay`，A 菜单调用后鉴权通过但回调暂存（`Pending`）；随后 `revoke` 目录写授权，检查点 3、写入 0 后退出。

两场景退出后目录内均为 6 个文件（另一任务 3、目标任务 3），无 `out_*`。

### 新进程核对（auth-reopen）

新进程只 `init-existing`（按只读清单注入模拟读取授权）与 `resume`。宿主在重绑前核对封存状态：版本 3、修订 4、未确认、无回执、草稿 `test-private-index-draft`、进度 2、计划顺序 `[0, 1]`；随后重绑并重渲染预览（检查点 4→5）。`auth-reopen` 冷启动策略不含 `export.write`（进程内 `Policy` 仍无写授权），`bind` 返回 `denied` 且不分配票，A 菜单不出现新的确认项。实测顺序与写入：

```text
NATIVE_P07_REVIEW cover=2 draft=2 pending=1 writes=0 old=refused late=refused other=2
NATIVE_P07_RECOVER renewed=1 old=refused late=refused fresh=1 writes=0
NATIVE_P07_CONFIRM digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 writes=1 readback=1
NATIVE_P07_READ digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947 cover=2
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=8 other=2 writes=1
```

- `REVIEW`：`auth-review` 复核 `check_preserved`（封面 2、进度 2、草稿、计划、待确认、写状态 Ready、写入 0）并确认策略仍无 `export.write`；重放进程 1 的旧票 `approve:<旧票>` 被拒（`reviews` 为空），迟到结果 `auth-callback` 返回 `accepted=false, reason=NoPending`（待回调只存在于进程 1 内存），版本不变。随后切到另一任务（进行中）再切回：另一任务检查点保持 2，界面与菜单跟随。
- `RECOVER`：按既有契约显式 `renew` 目录写授权。再次重放旧票与迟到回调仍被拒，版本不变；`bind` 才生成新票（票号加 PID 高位偏移，进程间不复用旧票号），写入仍为 0。
- `CONFIRM`：收起 B 后由 A 菜单对新票明确确认一次，确认→提交→核实推进检查点 6→7→8，写入 1；同菜单对象再次投递及直接重交新票均被拒，版本与写入保持。
- `READ`：经独立回读会话 `grant-result` → `result` → `deliver_result`，核对 HTML 中「封面 · 第 2 张」、两张内置 PNG 各一次且第二张在前，回读首图为第二张；NSH 历史页显示「当前封面：第 2 张」「已回读唯一导出」与预览控件。

### 再重开与只读重开

`auth-audit` 进程只恢复并重绑已完成任务（检查点 9），冷启动无 `export.write`，并撤销 `album.read` 以证明回读只用 `export.reconcile`：输出与上一步完全相同的 `NATIVE_P07_READ ...` 行，`checkpoints=9 other=2 writes=0`，目录 inode、mtime 与密文字节不变。随后 `verify` 元数据只读重开仍 `checkpoints=9 writes=0`，整组文件指纹不变。控制器另核对：导出唯一新增密文位于目标任务 `body/out_<id>`，另一任务 3 个文件与导出前 6 个文件中非目标任务的文件在导出前后 inode、mtime 与字节相同；目标任务与另一任务的 `task_` 体文件共 2 个。

### 本轮实测

完整离线回归中每个场景 4 个互不相同的进程 PID（撤权退出、重开确认、独立回读、元数据重开），退出码均 0；两场景各 1 份导出，重复确认、再重开与只读重开零新增：

```text
NATIVE_P07_COLD_PASS auth-before pids [56948, 56971, 57176, 57210] outputs=1 same_inode_mtime_bytes=1 size 979 sha256 296e0942cce45c412c6e62bcd26b8cf1a05bc1af15b02059bdb22916211f51ea
NATIVE_P07_COLD_PASS auth-after pids [57219, 57263, 57805, 57959] outputs=1 same_inode_mtime_bytes=1 size 979 sha256 c831ffffe6991376bd775ede9ee7aee3354aef8cef7c9e1fc32e8fdf91afdea3
```

完整回归 48 个应用进程（M03 13、M02 30、服务 5）全部退出 0，编译警告 0；P03 磁盘回读 `events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes=979`，P04 磁盘回读 `outputs=1 same_inode_mtime_bytes=1 size=979`。依赖树 620/655 行、`otool -L` 34/35 行、两包 arm64 且 `codesign --verify --deep --strict` 通过，正式包夹具与测试入口扫描 0 命中，进程树无 JVM 工具。开发中一次 Swift 编译失败（条件绑定非可选 `NSDictionary`）修正后通过。

### 持久状态与测试注入（分开列）

- **持久状态（安装目录内）**：加密任务体、索引槽、锚点头（检查点版本）与只读清单。进程 1 退出时目标任务封存为待确认（检查点 3、封面 2、草稿、进度 2、未确认、无回执、无 `out_*`）；`auth-reopen` 后唯一 `out_<id>` 密文 979 字节（独立回读摘要 947 字节 HTML，SHA-256 如上）；另一任务文件全程不变。
- **测试注入（不跨进程持久）**：`MockAuth.challenge` 的响应与延迟、`Policy.revoke/grant` 的目录写授权（`renew` 只在当前进程生效，新进程不恢复）、`init-existing` 仅按只读清单注入 `task.read` 模拟授权、票号（进程内 `NEXT` 加 PID 高位偏移）、`PAWKO_P07_OLD_TICKET` 传入旧票号、沙箱对 `out_*` 的写拒绝及 `auth-audit` 的只读约束。测试未为跨进程伪造持久授权。

### 复测入口

仅跑 P07 跨进程组：

```sh
PAWKO_P07_ONLY=1 /usr/bin/python3 test/mac-m03-restart.py \
  <PawkoTest.app>/Contents/MacOS/Pawko <独立空目录> "$(cat profile)"
```

完整离线回归（无 Java，沙箱拒绝远端 IP 与 Java 工具）：

```sh
PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 CARGO_NET_OFFLINE=true sh tools/test-mac-native.sh
```

### 验证范围

仍为模拟鉴权、合成目录与内置合成 PNG；策略许可只在进程内存在，跨进程不保留任何授权，旧票、迟到回调与旧确认均因新进程不识别或已无许可而被拒。未验真实系统目录授权、正式鉴权、真实照片、受保护密钥跨重启防重放、真实设备与双端。
