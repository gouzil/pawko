## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `42d116815c41aac865333289d6bf1f4933820013`（2026-12-30 03:34:30 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac v0.9 P01 可信服务清单、观测与 P02 依赖组合（隔离 Mac 证据）

## 结论与范围

代码 `d8de824`（基于 `d8127fd`，共用相册 `6d8991e` 固定归档，未升级或改写共用核心）。隔离 `PawkoTest.app` 新增仅测试编译的「服务」页与 Rust 宿主模块 [services_fixture.rs](../mac/nsh-host/services_fixture.rs)，接入共用 `services`、`discovery` 与 `lifecycle` 契约。正式 `Pawko.app` 不编译该模块与页面，构建检查无相关符号或标记，正式配置保持锁定；未启用第三方安装、正式动态加载、正式服务启动或授权扩展。

本记录只覆盖 Mac 端隔离测试包内 P01 清单/观测与 P02 相关依赖子集。声明、选择、远端报告、依赖组合和观测均为合成或可信宿主模拟，不接入真实平台发现、远端认证或真实插件进程。

## 接入的共用核心契约

- `pawko_album::services::{built_in_album_declarations, inspect, Availability, Location, Declaration, Service, Registry, ResolveError}`：以两个真实内置包（`画册`、`紧凑`）作为清单声明模型；`inspect` 给出 `Available` / `Disabled` / `Incompatible` / `Remote` 与 `effective: Option<bool>`。
- `pawko_album::discovery::{discover, RemoteReport, Selection}`：`discover` 合并本机声明与远端报告，给出按位置的 `selected`、`actual: Option<bool>` 与 `installed_locally`。`inspect.selected` 不区分位置，故清单的选择与实际状态取自 `discover`，可用性取自 `inspect`；本机条目逐项交叉核对 `inspect.effective == discover.actual`，不一致时整份快照不可用。
- `pawko_album::lifecycle::{AlbumLifecycle, RemoteDependency, RemoteObservation}` 与 `Registry::{register, resolve, unregister}`：驱动依赖等待、恢复、可选移除、局部循环和远端等待。

## 清单 profile（同一时刻列出四项）

| 条目 | 包 / 能力 | 位置 | 来源 | 启用 / 兼容 | 依赖（必需 / 可选） | 用户选择 | 可用性与实际状态 | 本机安装 |
|---|---|---|---|---|---|---|---|---|
| `画册（本机）` | `画册` / `album.export@1`，1.0.0 | Local | built-in | true / true | `album.auth@1` / `album.notes@1` | 已选 | `Available`；观测驱动：未观测 / 已选未运行 / 已观测生效 / 已停用 | 是 |
| `紧凑（本机）` | `紧凑` / `album.export@1`，1.0.0 | Local | built-in | false / true | 无 / 无 | 未选 | `Disabled` → 已停用 | 是 |
| `画册（远端 remote-mac）` | `画册` / `album.export@1`，1.0.0 | Remote(`remote-mac`) | built-in | true / true | `album.auth@1` / `album.notes@1` | 未选 | `Remote` → 仅远端可用；远端报告已生效 | 否 |
| `紧凑（远端 legacy-platform）` | `紧凑` / `album.export@1`，1.0.0 | Remote(`legacy-platform`) | built-in | true / false | 无 / 无 | 未选 | `Incompatible` → 平台不兼容；远端未观测 | 否 |

清单只用共用核心定义的两个内置包名，不虚构第三方包；本机为启用的 `画册` 与用户停用的 `紧凑`。远端条目来自两个不同设备的独立 `RemoteReport`，位置分别标注 `remote-mac` 与 `legacy-platform`，`installed_locally=false`，页面显示「位置：远端 …」「本机安装：否」，不当作本机安装。`legacy-platform` 声明 `compatible=false` 表示平台不兼容。远端观测是合成的可信远端报告，不是已认证的远端发现。

## 状态语义与观测来源

- `actual` / `effective` 严格保留三态：`None` 未观测；`Some(false)` 已观测但该实现未生效（已选未运行或已观测未生效）；`Some(true)` 已观测生效。停用、平台不兼容、仅远端由 `Availability` 优先显示；「已停用」与「未观测」不混用。
- 页面逐项显示来源、位置、版本（包版本与接口版本）、必需与可选依赖、用户选择、实际状态、观测来源和本机安装。
- 观测来自可信宿主：`未观测`（尚无观测）；`宿主健康检查`（`observe-probe` 或读前 `try_wait` 报告无提供方）；`受监管本机进程`（测试宿主以 `Command` 启动并持有子进程 `/bin/sleep 30`，读取时仅 `try_wait` 健康检查，停止时 `kill` + `wait` 回收）。仅显式测试操作启动进程；读取清单、切换展示只对已有进程做健康检查，不创建进程、不调用 `Policy::grant`、没有安装或动态加载路径。统计字段 `spawns`、`stops`、`grants`、`installs`、`dynamic_loads` 分开计数；`lifecycle_grants: 1` 是生命周期演示在初始化时授予的一个合成 `album.read` 作用域，清单读取与切换不增减。

## 实窗步骤

`PAWKO_SERVICES_PHASE=read`（独立进程）：打开测试包 B 主窗「服务」页，同时断言四行、来源/位置/版本/接口/依赖/选择/实际状态/本机安装、初始依赖组合与统计；按 `服务 紧凑（本机）` 与 `服务 画册（本机）` 切换「当前查看」并断言统计不变。输出：

```text
NATIVE_SERVICES_READ_PASS: entries=4 builtin=1 disabled=1 incompatible=1 remote=1 switch=no-spawn spawns=0 stops=0 grants=0 installs=0 dynamic=0
```

`PAWKO_SERVICES_PHASE=observe`（独立进程）：

1. 初始：`画册（本机）` 已选/未观测，`紧凑（本机）` 已停用，远端两条为仅远端可用（观测：远端主机报告已生效）与平台不兼容（观测：远端未观测）；统计 `spawns=0 stops=0 grants=0 installs=0 dynamic_loads=0`。输出 `NATIVE_SERVICES_CATALOG_PASS`。
2. `observe-probe`（宿主健康检查，无进程）：观测来源变为 `宿主健康检查`，`画册（本机）` 已选未运行；`spawns=0`。
3. `observe-start:画册`：启动受监管子进程，观测来源 `受监管本机进程`，`画册（本机）` 已观测生效，`紧凑（本机）` 观测字段为受监管进程未生效而状态仍为已停用；`spawns=1`。按 `服务 紧凑（本机）` 切换展示后 `当前查看` 改变，统计不变。
4. `observe-stop`：回收子进程，观测来源回到 `宿主健康检查`，`画册（本机）` 已选未运行；`stops=1`。再 `observe-start:画册` 恢复已观测生效（`spawns=2`）。
5. `disable-builtin`：`画册（本机）` 显示已停用（`Availability::Disabled`）；`restore-builtin` 后恢复已观测生效。输出 `NATIVE_SERVICES_OBSERVE_PASS`。
6. P02 依赖组合：初始 `画册依赖` 为等待本机依赖 `album.auth@1`（启动 0）、`紧凑独立` 运行中（启动 1）、`画册循环` 成环 `album.export@1`（启动 0）、`紧凑远端` 等待远端 `remote-mac:album.export@1（unknown）`（启动 0）。`dep-register` 仅登记未激活，仍等待（启动 0）；`dep-active` 后运行（启动 1）；`dep-refresh` 再刷新两次仍启动 1（只注册一次）；`dep-optional-remove` 移除可选提供方后仍运行（启动 1），`dep-optional-add` 重新登记仍启动 1；`dep-remote-online` 后远端报告 `online` 仍等待（启动 0），独立 `紧凑` 仍运行、循环组合仍只阻断自身。输出 `NATIVE_SERVICES_DEPENDENCY_PASS`。
7. 读中观测变化：受监管子进程存活时 `arm-change-during-read`；下一次读取在取完输入后回收子进程并推进观测代次，整份快照返回 `unavailable`，页面清空旧行并显示「服务清单暂不可用」；再读恢复为 `宿主健康检查` / 已选未运行，`spawns=2 stops=2`。输出 `NATIVE_SERVICES_READ_WINDOW_PASS`。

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

本轮私有离线缓存副本由已准备缓存加 `aes-0.9.4`、`inout-0.2.6` 及对应索引组成，全程未联网。实际运行 `test.CptsBdgu`（2026-12-30）退出 0：

- **子进程**：20 个全部退出 0（M03 13 + M02 5 + 服务 2）。M03 锚点变化 create 42 / reopen 8 / verify 6，十组拒绝零推进；全部既有标记与新增服务标记通过。
- **进程采样**：控制器按约 50 ms 间隔遍历被测进程子孙。服务 `read` 阶段 10 轮，子孙 `none`；服务 `observe` 阶段 31 轮，观察到 `sleep`（仅受监管观测阶段）。两阶段及全部子进程均未见 Java/JVM 工具。
- **构建**：两包 arm64、严格本地签名检查通过，各仅含 `Info.plist`、`CodeResources` 与主程序（3 文件）；锁定依赖树 620 / 655 行，直接动态链接 33 / 34 项（`otool -L` 输出 34 / 35 行，含文件头）；编译警告 0。正式包测试/服务标记扫描 0 命中，`nm` 中 `pawko_services_*` 与 `pawko_test_album_entries` 均 0 个；隔离包 `pawko_services_*` 7 个。构建日志、依赖树、包与链接项无 Java/JNI/JVM。`desktop/state.rs` 2/2 通过。测试结束无残留 `/bin/sleep 30` 子进程，`pawko-service-*` 视图目录均为 0700。
- **证据边界**：清单与快照仅暴露摘要字段（Swift 测试断言根、条目、依赖、生命周期、统计键均在白名单内）；日志只输出通过标记。

## 失败与修正

- 首次构建在宿主编译阶段报 `file not found for module services_fixture`：`tools/build-nsh-macos.sh` 用显式文件列表复制宿主源码，未包含新模块。把 `services_fixture.rs` 加入复制列表后编译通过；该次提前终止的构建根已删除并重跑，未复用其任何产物。
- 第二次构建通过，但出现一条 `never read` 警告（`compact_*`、`cycle_*` 注册表字段仅初始化使用）；移除这些多余字段后重新构建，警告为 0，全量回归通过。
- 服务展示与观测初版即包含健康检查、受监管进程和读中变化三条路径；按补审要求把 `observe-probe` 作为独立首次观测步骤纳入实窗断言（未观测 → 宿主健康检查已选未运行 → 受监管进程已观测生效），随后重跑通过并更新本文数字。

## 未验项

- **真实平台发现与真实服务生命周期**：系统插件/服务注册、真实本机服务进程与健康检查（本轮为受监管 `/bin/sleep 30` 合成子进程和宿主健康检查）、真实服务启动/停止/崩溃/重启不纳入；P01 的真实平台发现与认证发现源仍缺。
- **远端认证与真实远端发现**：`RemoteReport` 及其观测为合成可信输入，未验证远端身份、签名、真实网络或跨设备发现。
- **第三方安装与正式动态加载**：未启用也未测试；清单只读，不安装、不加载代码、不扩大授权。
- **真实依赖事件与跨端等待**：`Registry`/`AlbumLifecycle` 的依赖注册和激活由测试操作触发；真实系统依赖事件、跨设备传输及端上服务生命周期未验。P02 的完整端上场景仍缺。
- **人工界面与无障碍**：页面由程序化辅助功能动作驱动，未做人眼视觉、键盘与 VoiceOver 检查。
- **正式配置运行时**：正式 `Pawko.app` 仅构建、签名和静态检查，未启动；真实系统授权、防回滚、真机与多桌面未验。P05、P07、P09、P10 等其余事项不在本轮范围。
