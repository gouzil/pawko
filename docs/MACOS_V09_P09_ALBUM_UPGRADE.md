## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `e1ccb9bda0d9d3c7fa8f066ede3bb1abc96c52b3`（2026-12-30 16:31:45 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac P09 相册升级、停用与手动回退

PRD v0.9 第 22 章 P09。代码 `c1b122a`，基于本地 Mac `13688ab`。独立临时安装内三个 `PawkoTest.app` 进程，共写入 **1 份**受保护导出。拒绝、停旧、注销重装、升级失败和重新打开待确认任务均为 **0 份**。测试驱动触发真实 AppKit 菜单与 NSH 控件。新增的 A 菜单项由隔离测试临时插入并校验标题，在本机程序内触发，无真人操作。

## 版本和接口

- [正式构建](../tools/build-mac-native.sh) 继续固定 `6d8991e`。它已有 M02 的第二张封面、A 菜单确认、单次实际导出和 B 回读，P07 的鉴权拒绝与旧请求检查，P10 的故障隔离与持久恢复。此前的隔离包没有接入 P09 升级预检与候选启动通路。
- 核对 `c726f1f` 的升级用例、`543df7d` 的范围记录与 `9992965` 的旧窗口记录检查。后二者相册差异限于任务索引与记录测试。[测试构建脚本](../tools/build-nsh-macos.sh) 从固定 Git 对象 `9992965` 导出测试专用相册库，正式、隔离宿主分目录与锁定依赖树。两包原始工作区共享源码均无改动。
- 共用候选、新增授权范围和渲染摘要只在库内部 Rust `cfg(test)` 下可用，外部宿主拿不到私有版本启动入口与运行票。隔离构建副本只解除 `services.rs` 的 3 处和 `render.rs` 的 1 处候选编译条件，并在 `supervisor.rs` 追加[固定内置候选桥](../mac/nsh-host/upgrade_bridge.rs)。逐文件对照两个 Git 归档，正式相册副本差异 0，测试副本仅这 3 个文件不同。P07 的固定模拟鉴权文件也与原对象一致。无页面传入的代码、版本包或额外权限算法。
- [Rust 测试宿主](../mac/nsh-host/upgrade_fixture.rs) 使用共用声明、Registry、Policy、AlbumSupervisor、AlbumRuntime、任务和 NativeVault。[相册试验](../mac/nsh-host/album_entries_fixture.rs) 在同一个待确认任务上取监督器的实际访问票，沿用已有 NSH 选封面、状态栏审批、写入和交付。[P10 的磁盘存储和子进程](../mac/nsh-host/services_fixture.rs) 提供本机原子写与可等待的存活标记，`/bin/sleep` 只模拟进程存活，内置渲染运行在应用内。

测试归档差异可在完成下文复测后检查，预期恰为上列三个源文件。

```sh
work=$(find "$base/runs" -type d -name PawkoTest.app -prune | sed 's@/PawkoTest.app$@@')
mkdir "$base/reference"
git archive 9992965 shared/album | tar xf - -C "$base/reference"
diff -qr "$base/reference/shared/album" "$work/source/build/nsh-host-source-test/shared/album" || test "$?" = 1
```

## 三次启动与实际计数

| 进程 | 验证动作 | 目标检查点 / 无关任务 | 新增实际导出 |
|---|---|---|---:|
| upgrade | B 的 NSH 操作选第 2 张，切到其他任务再返回。隐藏 B 后从 A 拒绝、停用注销重装、同意后停旧、注入初始化失败 | 3 / 2 | 0 |
| rollback | 新进程读取故障与待确认草稿，手动选回 1.0.0。恢复后再次切换任务，B 核对封面，A 用新票确认。真实密文写入并读回后注入回执丢失 | 7 / 2 | 1 |
| reconcile | 新进程读取原操作和摘要，拒绝重发。经独立模拟核对权核实已存在结果，重复核对不再交付写入。B 历史页单独获准读回并检查封面 | 9 / 2 | 0 |

拒绝时菜单先展示原版、候选及由共用范围生成的新增联网动作。拒绝后原版仍能渲染，候选初始化 0 次，联网许可缺失。停用时移交、结束并等待本轮的子进程，注销后解析失败。重装同一声明后重复注册被拒，解析仅一个服务。注册表只管理试验内置声明，原版实际启停由同一监督器负责。复用监听编号 9，在各代次先验证无残留，再注册一次，重复注册失败，单次事件只调用一次。停旧前有效的票在停旧、重装和候选失败后都不能派发。重装后旧预览与故障后的原 A 票均拒绝。停旧操作在 P10 子进程句柄上执行 kill 和 wait，随后才确认停止。监听计数来自显式派发的合成事件。

模拟授予原任务的新增联网范围后，共用预检仍要求先停旧。结束并回收旧进程、确认停止、重新启用后才尝试 1.1.0。初始化函数从磁盘检查已先落阻断，再以两张夹具图执行共用候选渲染器和原图摘要检查，随后注入明确失败。磁盘保留 RestartFailed，自动启动原版被拒。新进程读取相同状态，在确认停止之前以及只确认停止但未显式启用时都无法启动。撤回模拟联网权，手动回退仅启用 1.0.0，旧预览不能确认。进度 2、第二张封面、原照片顺序、合成草稿、待确认且无回执状态保留。用户在菜单中能查看保留项和回退选择。

回退和重新预览没有触发导出。合成授权重新授予本任务本地导出范围，A 中新生成的导出确认票经明确确认进入实际 `AlbumTask::execute` 与 `NativeAlbumHost`。测试仅在写入和原生回读完成后丢弃成功回执。界面显示结果未知、只可核对，重复确认被拒。下一进程先核对 Submitted 和原操作，任务写入入口拒绝补发。单独的核对授权只能通过 `NativeAlbumHost::recover` 读结果并核对摘要。第二次核对拒绝，核对探针写入调用 0。结果交付另验无权拒绝，获准后检查封面标签、两图各一次、第二张在前与首图数据相符，B 的 NSH 回读控件显示当前封面第 2 张。

[独立驱动](../test/mac-m03-restart.py) 核对私有目录下仅新增唯一对应任务的非空 `body/out_*` 文件，核对前后文件集合、导出文件 inode、纳秒修改时间和密文字节相同，无关任务文件三阶段一致。计数只统计实际受限导出，元数据、草稿、检查点与故障状态另计。

## 复测与证据

用已核验固定 NSH 及私有离线 Cargo 缓存，准备原生工具链绝对路径和所需本地 Git 对象。测试在私有临时安装和空 HOME 下启动，保留工具链及缓存输入。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-p09.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

正式与隔离包另以 `codesign --verify --deep --strict`、`nm`、`strings`、`otool -L` 复核。符号筛选表达式为 `upgrade_fixture|staged_album|start_staged|fixture_runtime|fixture_access|staged_scope|upgradeChoice|chooseUpgrade|pawko_test_album_entries|pawko_services_`。复查签名和符号时可用下列命令。

```sh
work=$(find "$base/runs" -type d -name PawkoTest.app -prune | sed 's@/PawkoTest.app$@@')
for name in Pawko PawkoTest; do
  bundle="$work/$name.app"
  codesign --verify --deep --strict "$bundle"
  nm "$bundle/Contents/MacOS/Pawko" | grep -Ec 'upgrade_fixture|staged_album|start_staged|fixture_runtime|fixture_access|staged_scope|upgradeChoice|chooseUpgrade|pawko_test_album_entries|pawko_services_' || true
done
```

本轮 `tools/test-mac-native.sh` 退出 0，27 个应用进程全部退出 0。M03 为 13 个，创建、重开、验证分别 42 / 8 / 6 次锚点变更，十组拒绝零推进。M02 驱动 9 个，其中原 M02 五个、P07 一个、P09 三个。服务 5 个包括 P01 清单观测、P02 依赖子集及 P10 故障、恢复、再失败。独立安装的原 M02 新增 1 份、P07 新增 1 份、P09 新增 1 份，共 3 份，P09 无重复写入。

两包 arm64，均为本地临时签名且各 3 文件，严格签名复查通过。正式与隔离的离线锁定依赖树分别 620 / 655 行，直接链接清单含头 34 / 35 行。包内、链接、锁定依赖树、编译日志和进程树未发现 Java 工具，干净重建警告 0。上述符号扫描正式包 0 行、测试包 33 行。正式包测试标记和候选摘要字符串 0 命中，隔离包检出选择、回退、拟升级、初始化失败及候选摘要标记。

```text
M02 upgrade pid 64140 exit 0
NATIVE_P09_CHOICE 画册 1.0.0 → 1.1.0 新增联网 · network.画册@1.1.0 · 拒绝并保留旧版
NATIVE_P09_CHOICE 停用并注销画册 · 保留封面、进度和待确认草稿 · 重装原版
NATIVE_P09_REINSTALL old=refused callbacks=0 fresh=1 duplicate=refused writes=0
NATIVE_P09_CHOICE 模拟同意新增联网 · 停用旧版并尝试升级
NATIVE_P09_FAILURE old=refused stopped=1 init=1 persistent=1 auto=0 writes=0
NATIVE_M02_PASS P09-blocked checkpoints=3 other=2 writes=0
NATIVE_P09_PROCESS upgrade ['sleep']
M02 rollback pid 64170 exit 0
NATIVE_P09_CHOICE 确认已停用 · 保留草稿和任务 · 手动回退画册 1.0.0
NATIVE_P09_REVIEW explicit=1 cover=2 progress=2 draft=verified pending=1 writes=0
NATIVE_P09_UNKNOWN submitted=1 receipt=0 repeat=denied writes=1
NATIVE_M02_PASS P09-unknown checkpoints=7 other=2 writes=1
NATIVE_P09_PROCESS rollback []
M02 reconcile pid 64194 exit 0
NATIVE_P09_QUERY reissue=denied reconcile=verified repeat=denied writes=0
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=9 other=2 writes=0
NATIVE_P09_PROCESS reconcile []
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
```

开发期首次历史页回读未先选中首页任务，卡在第 6 步，已沿用 M02 第 5 步选中完成任务再转历史。结果未知的首次 UI 断言从内存任务判断提交失败，已改为核实会话阻断和已落盘的 Submitted。本机离线 Cargo 缓存预检缺 18 项，使用已有固定缓存副本补齐。核对路径首次编译遇到快照借用冲突，已在修改任务之前复制快照。调试命令漏传工具链路径时找不到 cargo，未指定保留符号时出现 rust-objcopy 缺动态库告警。最终按上面全量命令从空目标目录通过。编译与权限边界详见 [构建脚本](../tools/build-nsh-macos.sh) 和 [包与进程检查](../tools/test-mac-native.sh)。

## 未验边界

这里的注销、重装是隔离内置注册表的移除与重新登记。联网授权、用户选择、进程存活标记、初始化失败与回执丢失均为合成输入。任务文件、状态原子存储、渲染、真实加密导出与跨进程回读在本机完成。测试状态文件与锚点未提供生产级防回滚保证。此次候选没有成功上线，未知结果来自回退后的 1.0.0。未访问真实网络和系统权限。此次未验外部插件包安装卸载、平台真实同意与联网、真实用户数据、内置版之间的二进制迁移、跨设备交接和系统选择面板。正式包继续锁定，P09 仅记 Mac 隔离子集。复测后已清理本轮私有构建、调试安装、缓存副本与运行日志，保留本页摘录及已有固定输入。
