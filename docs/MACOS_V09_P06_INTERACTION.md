## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `64da0401a72254a4b36607656fbe602090df12f6`（2026-12-30 18:53:49 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac P06 内置交互切换与关页控制

> 后续 [M04 同会话静音与继续](MACOS_V09_M04_VOICE.md) 更新静音一项。以下为原基线记录。

PRD v0.9 第 22 章 P06。Mac 基线 `e1ccb9b`，本地代码 `390489a`，驱动直接启动隔离 `PawkoTest.app`。两个独立进程分别导出 **0、0 份**，相册始终处于待确认。相册检查点、语音事件日志和合成播放结果另计。

## 现有覆盖和接入范围

- `58f2e46` 在旧宿主窗口故障后验证菜单，沿用历史记录。原生独立应用 `b22ff94` 已在 `ac09ea9` 记过四项复测。它用 `5c22d83` 引入、`84db04e` 增加持久领取的 `Interaction`，自身建测试窗口和菜单，覆盖独立停机回执、关页菜单、跨进程去重和竞争。本轮复用[该 NSH 页面](../test/mac-interaction/App.tsx)，补同一隔离包、在途双资源、跨代回调和待确认相册共存。
- [构建脚本](../tools/build-mac-native.sh) 正式相册取 `6d8991e`，隔离相册取 `9992965`。[隔离构建](../tools/build-nsh-macos.sh) 从本地对象 `1d0f984` 取出公开 Rust 模块 `voice_service.rs`。比对两版旧交互模块内容相同。共用 `FileJournal` 在私有单测模块内，外部依赖只能拿到 `Journal` 契约。脚本仅在测试副本提取原有文件日志并提供关闭故障注入的构造入口。实际切换、去重、授权、旧票隔离及停止回执校验由原 `VoiceRuntime` 执行。
- [测试宿主](../mac/nsh-host/interaction_fixture.rs) 串行调用两种内置实现，按同一模拟身份和同一作用域使用合成文本作为收音与播报片段。清晰版回传原文并产生合成播报标记，引导版的两种标记均有引导前缀。日志在本次私有 TMPDIR 内，使用独占创建、文件同步和目录同步。每个矩阵格采用全新会话。只有重开用例复用同一日志目录。

## 程序触发与实测

[AppKit 驱动](../mac/Main.swift) 复用 M02。B 中按 NSH 待确认任务、第二张封面，切到另一任务再回到原相册。收 B 后在 A 派发过期确认，拒绝且未推进。驱动在 P06 中没有派发当前有效的 A 导出动作。每格结束重新调用 [相册保留检查](../mac/nsh-host/upgrade_fixture.rs)，核对封面二、原始顺序、草稿相同、进度 2、Review、未确认、无回执、可写步骤仍为 Ready，写端调用 0。检查点和同伴任务头保持不变。

驱动从 B 进入 NSH，按“切换交互方式”，依次读取“synthetic-clear 已生效”“等待收音与播报停止后生效 · synthetic-guided”“等待播报停止后生效 · synthetic-guided”“synthetic-guided 已生效”。切换请求立即隔离旧代。收音回执只能解除收音等待，第二份播报回执落盘后新票才激活。另验播报先回的顺序。部分回执重复被拒，最终回执重放过期，两个资源序号都进入共用停止记录。模拟撤权立即取消候选，旧请求和回调被拒，分两次确认停止后重新授予也保持已停。

退出交互页时实际卸载 AppView，关闭主窗和伴随窗。程序在本应用的 NSStatusItem 菜单派发动作，校验窗口隐藏、菜单项可用和处理结果。下表各格独立，动作前两个资源都在途。

| A 菜单动作 | 切换前 | 等待两份回执时 | 生效后 |
|---|---|---|---|
| 打断 | 结束清晰版当前播报，收音可继续 | 模拟播报先停，仍等收音回执，之后引导版生效 | 结束引导版当前播报，收音可继续 |
| 静音 | 立即封住旧票，按两份回执转已停 | 取消候选并等两份回执，最终已停 | 引导版两路均停 |
| 紧急停止 | 立即隔离并等两份回执 | 取消候选，旧票即刻失效 | 引导版两路均停 |

共用接口提供 `complete_playback`、`stop`、`emergency_stop` 和 `revoke`。打断由合成播报端完成当前段，在切换中提供独立播报停止回执。静音使用整场 `stop`，收播都停，恢复需另开新会话。紧急停止直接调用 `emergency_stop`。收播仍在等待时明确显示生效条件。当前接口缺少可恢复的独立静音和真实设备打断命令。

共用核心在切换开始、部分回执后和新代激活后都拒绝旧票发起的收播请求、迟到片段、完成事件及监听回调。新代注册同一监听 ID 被拒，新监听派发两次只执行一次。独立 [进程控制器](../test/mac-m03-restart.py) 检查主切换目录中只有两代各一条收音开始、播报开始和对应片段，10 个持久事件声明。新进程先验证两代共 4 个请求和 2 个监听重复，再用两个新测试请求探测 4 个旧片段。日志只增加激活及两个新请求开始，收音和播报片段各新增 0。两个进程检查点分别 3、5，无关相册头 2 且文件一致，待确认存档保留，输出目录零新增。

## 离线复测

在本工作区使用本机已校验的固定 NSH 0.11.1 源码副本、CLI 和独立 Cargo 离线缓存副本。应用测试需图形会话。跳过系统选择面板。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-p06.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" \
  PAWKO_NATIVE_TEST_BUILD=1 CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

旧四项用 `sh test/mac-interaction/run.sh` 复测，测试根与离线缓存分别传 `PAWKO_INTERACTION_TEST_ROOT`、`PAWKO_INTERACTION_CARGO_HOME`。本轮只在临时副本中移除抢前台调用，归档输入指向本仓库。签名检查和四条断言通过。

旧四个信号在独立 `InteractionTest.app` 内产生。固定包可用如下脚本检查。变量 work 是本次离线输出中唯一的两包父目录。

```sh
work=$(find "$base/runs" -type d -name PawkoTest.app -prune | sed 's@/PawkoTest.app$@@')
for bundle in "$work/Pawko.app" "$work/PawkoTest.app"; do
  codesign --verify --deep --strict "$bundle"
  nm "$bundle/Contents/MacOS/Pawko" | grep -Ec 'pawko_nsh_test_interaction|interaction_fixture|voice_service|interactionControl|testInteraction' || true
done
```

## 完整回归与产物

`tools/test-mac-native.sh` 在全新目标、独立 HOME 和离线缓存副本中退出 0，构建警告 0。Rust 1.98.1，官方 NSH 0.11.1（9b9260c）。一次只启动自己的一个隔离应用，29 个应用进程退出码均为 0。M02 控制器管理的相册进程包含 P06、P07、P09。

| 验收项 | 应用进程 | 观测 | 新增受限导出 |
|---|---:|---|---:|
| M03 | 13 | 创建、重开、验证的模拟锚点变化为 42、8、6。十组拒绝零推进，主子草稿与合成回调归属通过 | 0 |
| M02 原集 | 5 | 拒绝、创建、续开确认、摘要重开和多任务发现。第二张封面，重复确认拒绝，回读唯一结果 | 0、0、1、0、0 |
| P06 | 2 | 同目录第一次运行与新进程重开。日志保留，磁盘无导出 | 0、0 |
| P07 | 1 | 缺失、超时、拒绝、目录撤权及迟到回调均零写，新授权和新确认后读回第二张 | 1 |
| P09 | 3 | 拒绝与失败阻断，显式回退后写入且丢失回执，核对阶段同一 inode、时间和密文 | 0、1、0 |
| P01/P02 | 2 | 清单读取无启动，健康观测、依赖恢复一次、局部循环隔离、可选缺失与远端等待 | 0 |
| P10 | 3 | 子进程两次退出 73，显式恢复、阻断与隔离持久，旧回调被拒，无关任务继续 | 0 |

磁盘实查 3 个独立目录各新增 1 份 979 字节非空密文。P06 的两个相册目录各 0 份。11 个私有语音日志中，切换前和切换后打断各有一条合成播报完成结果，其他 9 个目录结果为空。

```text
P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS
P06_CLOSED_VIEW_SYSTEM_MENU_PASS
P06_JOURNAL_REOPEN_DEDUP_PASS
P06_JOURNAL_TWO_PROCESS_RACE_PASS
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_P06_MENU_PASS stage=before action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=before action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=before action=emergency hidden=1 writes=0
NATIVE_P06_REVOKE_PASS waiting=cancelled regrant=stopped late=denied
NATIVE_P06_SWITCH_PASS clear->guided capture=1 playback=1 late=stale duplicate=refused callback=1
NATIVE_P06_MENU_PASS stage=during action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=during action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=during action=emergency hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=after action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=after action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=after action=emergency hidden=1 writes=0
NATIVE_P06_REVIEW_PASS cover=2 draft=verified progress=2 review=1 confirmed=0 writes=0
NATIVE_M02_PASS P06-pending checkpoints=3 other=2 writes=0
NATIVE_P06_REOPEN_PASS duplicate_requests=4 listeners=2 segments=4 replay=0
NATIVE_M02_PASS P06-reopen checkpoints=5 other=2 writes=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
```

两包均为 arm64、临时 ad hoc 签名，各 3 个文件，`codesign --verify --deep --strict` 成功。离线锁定依赖树正式 620 行，隔离 655 行，含重复边。`otool -L` 直接依赖为 33 / 34 项。构建与应用沙箱禁止远端 IP 和 Java 工具执行，应用驱动只采样受测进程树。构建开始后另补 1162 次自有树采样，包含 Swift、Rust、签名、Pawko、Python 与受监管子进程。两包内容、依赖、动态库、构建日志和进程采样中 JVM 命中 0。采样存在间隔，短命进程可能漏采。两包各自筛选 `pawko_nsh_test_interaction|interaction_fixture|voice_service|interactionControl|testInteraction`，`nm` 为 0 / 162 行，`strings` 的 P06 模式为 0 / 20 行。正式构建副本 43 项逐文件与正式 pin 相同。隔离原 47 项中，lib 增加模块，其他差异限于既有 P09 三个文件，新增语音模块的运行代码与固定原件逐字节一致。正式包仅构建与静态验证，未启动。

## 边界和失败

- 程序实测为本机签名隔离包、真实 NSH/AppKit 控件、私有目录、持久领取日志、加密相册检查点及独立进程重开。回执、设备、授权、身份、数据和文字片段来自程序。打断产生的播报完成标记只在该控制格的私有结果目录内。
- 开发期第一次编译因 crate 根的可见性限定报错，改回原有私有函数。Rust 试验初稿还出现闭包签名不匹配和返回局部借用错误，精简适配器后通过。临时增量构建曾缺状态库，构建脚本调整中一次模块头有多余字符。首轮新宿主 UI 通过后，磁盘驱动多写一段目录前缀导致查找失败，已对齐实际目录。
- 真实麦克风、扬声器、音频资源释放、听感与延迟、真人操作、系统授权与撤权、系统级后台独占、生产日志防回滚和双端均未验。关页使用正常卸载和隐藏，通过正常退出后重开检查持久领取，未模拟应用崩溃或强杀。正式包维持锁态，真实语音服务和正式加载仍待平台接线。

本轮已回收独立构建目录、两个应用副本、离线缓存副本、合成数据和临时日志。原固定输入与原有工作区改动保留。
