## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `9ef3b29062536159d9013eaa7fab58cead3c0522`（2026-12-31 01:55:07 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：新增整份记录（`9ef3b29`）：P03 相册待确认时切换内置 Agent、同一访谈子进程持续写入的隔离证据。

# Mac P03 · 相册待确认时切换内置 Agent，访谈持续写入

**Mac 隔离合成场景通过。** 起点 `92260bc`，代码 `f62ef6a`。完整回归和同包两次定向复跑共 3 个独立根，各自产生一份受保护导出。每轮各有同一父进程和同一访谈子进程贯穿切换。正式包保持锁定。

## 原文、历史与失败对照

事项 77 e1279，`Pawko-PRD-v0.9.md` SHA-256 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。第 22 章第 767 行如下。

> 相册待确认时切换 Agent，再确认导出。访谈并行转写。保留封面、草稿和确认状态。旧 Agent 不能再提交，访谈不被暂停。只有一份导出文件

第 694 行提到第二张封面、草稿、授权范围和已在途的操作。第 740–744 行区分候选预览、交接和旧回调失效。第 761 行先用两种内置实现和测试资料。此次只检验待确认交接，写后退出另见旧 [P04](../test/mac-album-task/README.md)。

- [`ac09ea9` 旧测试](../test/mac-album-task/host.rs) 用两个线程共用 Interview，在切换回调中等第二段。它有 Agent 交接，访谈为独立明文夹具。
- [`faf3bb5` 执行器和 `81f171b` 记录](MACOS_V09_M05_EXECUTOR.md) 已在 PawkoTest 运行同签名的真实 Rust 子进程，按 M05 在两段后暂停。两份旧记录无法证明一轮内同时完成 P03。对照事项 96 的 [索引](MACOS_V09_NATIVE_TASK_VIEW.md)，原 B 选择、A 确认和历史结果读取均可沿用。
- **基线失败**　先在 `92260bc` 空目标构建并复跑，旧套件退出 0。对其原签名包只换本轮控制器，`PAWKO_P03_ONLY=1` 的 `agent-switch` 在应用内报 `NATIVE_TEST_FAILED: M02 mode`，控制器报 `test missed key or head`，退出 1。旧驱动未识别组合入口。失败样本保留在此，见后文定向命令。
- **接线修正**　初次隔离接线在待确认时尝试构造写入宿主（应用报 `album fixture step 2`），`NativeAlbumHost::new` 拒绝，探针未到旧令牌检查。改在新确认后、真正调度前探测旧令牌。按假设的任务修订定位旧令牌也失败（`album fixture step 4`），改用实际退役菜单票号。新进程直接交付恢复态报 `NATIVE_TEST_FAILED: album fixture step 7`。核心要求恢复后重新绑定视图，沿用 `rebind_view` 和真实检查点。初版日志解析把阶段词当作键值，已改成跳过阶段词。未改共用源码或撤掉权限检查。

## 同一个隔离宿主中的实际操作

| 操作与预期 | 本轮观察 |
|---|---|
| B 待确认选第二张，切换时不提交 | [AppKit 驱动](../mac/Main.swift) 先触发任务列表与相册 NSH 真实按钮，等「当前封面：第 2 张」、任务摘要和 A 确认项一致。随后由宿主程序调用 Rust 切换，选择第二张有真实控件，切换实现没有在此新增用户界面。 |
| 两种内置实现在同一任务交接 | [Rust 隔离接线](../mac/nsh-host/album_control_fixture.rs) 用原版实现回答封面，调用共用 `switch_agent`。交接时加密存档头 3→4。只允许快照修订递增，交接前后均为待确认、未确认、无回执，进度 2/2，封面 2，计划顺序 0/1，原草稿完整。比对恢复出的快照、租约、计划、进度、预览绑定和草稿。新实现用新令牌回应同一草稿并重新预览，预览内容一致，头 5。交接动作由测试入口触发，复用 `original-first` → `date-first` 接口 1。 |
| 不扩大原授权 | 原相册的 album.read、export.confirm、export.write、cover.select、session.rebind 五份作用域票在切换后仍由同一策略认定有效。跨任务写入、额外联网和结果核对范围未获授予。任务资源、所有者与执行设备一致。后续回读另在受限模拟会话中单独授权。 |
| 同一个执行器不断写 | [M05 执行器](../mac/nsh-host/desktop_chat_fixture.rs) 用现有私有 IPC 传合成片段，子进程在子会话写入，宿主每回合释放独占锁后再打开同一保护库并经 Rust 读回。第一段回执先于切换，第二段在 `switch_agent` 持久化回调内完成，收到相符版本、进程与回读结果才执行候选检查点。函数返回并发布新代次后才发第三段。没有另起访谈、暂停事件、调度切换或等待固定秒数。第三段落盘后执行器正常回收，转写仍处于 Accepting。 |
| 旧 Agent 不能再提交 | 交接后旧令牌确认用当前版本得到 Stale，检查点闭包没进。旧实现的继续生成与确认应答都拒绝。旧菜单票交给宿主及退役回调各拒一次，版本与写数未变。新菜单确认后把旧令牌按当前任务版本交给真实执行路径，`reject_dispatch` 要求 Denied 且写宿主调用为 0。 |
| 仅显式确认导出一份 | 重新绑定 B 的 NSH 页面，切开再回看第二张。收 B 后比对 C 摘要及 A 菜单。此时尚无导出文件，写入次数 0。程序调用 A 的 NSMenu 动作确认一次。确认后先在执行器处暂留，旧请求拒绝后用当前令牌写 1 份。重复菜单回调和原票直送均拒绝，头 8 不动。B 任务记录拒绝无交付权读取，显式回读经独立模拟授权，核对回执摘要、两张图各一次、第二张在前及封面预览。 |
| 重开后复核结果与访谈，不重写导出 | 第二个独立进程禁用 export.write，沙箱拒绝对原输出的文件写入。恢复已完成态、第二张及新 Agent，确认入口为空。会话重绑会让任务检查点 8→9，结果文件不变。通过原 NSH 历史回读入口读取相同摘要、第二张和顺序。再起第三进程拒读两个正文目录、禁写两相册，只读摘要，检查点仍为 9。 |

[控制器](../test/mac-m03-restart.py) 要求全程同一个访谈任务、同一父子 PID、唯一启动与退出记录、三次输入开放、无阻断、无暂停回执。转写从 0 到 3，每次版本与事件数各加 1。主进程及重开核对事件号、全局次序、来源次序、流标识和合成文本。独立 SQLite 锚点从主会话初始化、创建子会话到三次发布恰至 V5。重开要求访谈锚点无新发布。控制器实际比对的相册文件集来自两任务，共 7 份文件，唯一输出归属该任务。回读前后比较输出的 inode、纳秒 mtime 及全部密文，核对同级任务和访谈密文未变。最后一次进程前后全部相册文件逐个比较。

## 可核对的程序记录

最终空目标全量轮，按驱动输出保留顺序。`NATIVE_M05_WORKER` 是共用执行器原始标记，`NATIVE_P03_FENCE` 由相册宿主在同一日志流标记交接。Unix 毫秒供对时，程序以阻塞回执、检查点和落盘读数判断顺序。PID 采样独立观察到两者均来自同一 PawkoTest 可执行文件。

```text
NATIVE_P03_PID parent=44843 child=44870 segments=3 pauses=0
M02 agent-switch pid 44843 exit 0
NATIVE_M05_SPAWN parent=44843 child=44870 unix_ms=1798652861303
NATIVE_M05_WORKER {"base":0,"blocked":0,"input_closed":false,"op":"segment","parent":44843,"pid":44870,"result":[1,1,false],"task":"sub-1","unix_ms":1798652861379}
NATIVE_P03_FENCE begin head=3 old=original-first new=date-first
NATIVE_M05_WORKER {"base":1,"blocked":0,"input_closed":false,"op":"segment","parent":44843,"pid":44870,"result":[2,2,false],"task":"sub-1","unix_ms":1798652861393}
NATIVE_P03_FENCE published head=4
NATIVE_M05_WORKER {"base":2,"blocked":0,"input_closed":false,"op":"segment","parent":44843,"pid":44870,"result":[3,3,false],"task":"sub-1","unix_ms":1798652861495}
NATIVE_M05_REAP child=44870 status=0 unix_ms=1798652861495
NATIVE_P03_FENCE ready head=5 cover=2 progress=2 draft=same grants=5 stale=denied writes=0
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_M02_BEFORE: review=1 confirmed=0 summary_cover=2 writes=0
NATIVE_P03_MENU_PASS second=1 retired=denied accepted=1 duplicate=denied writes=1
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=8 other=2 writes=1
M02 agent-audit pid 44908 exit 0
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_P03_REOPEN pid=44908 transcript=3 review=none
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=9 other=2 writes=0
M02 verify pid 44940 exit 0
NATIVE_M02_PASS metadata-only-reopen checkpoints=9 other=2 writes=0
NATIVE_P03_DISK_PASS events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes=979
```

相册检查点 3、4、5 分别对应选图后、切换发布后、新预览生成后。第 2 段在 3→4 之间，第 3 段在 4→5 之间。主进程 44843 和访谈子进程 44870 的父子关系另由系统采样核对。回读进程 44908 和只读摘要进程 44940 使用同一签名包。结果回执摘要为明文 HTML 的 SHA-256 经 URL 安全 Base64 无补位编码。979 字节密文的 SHA-256 为 `b73d8114a51623b3012f186df8dcbe213c3ba4fa5505c8158e4bd41b7815e36a`。

两轮定向新目录与 M05 单项复跑如下。

```text
NATIVE_M05_CHILD_PASS parent=47001 child=47012 accepted=2 executor_denied=1 host_denied=1 exit=0
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_P03_PID parent=46718 child=46737 segments=3 pauses=0
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_P03_DISK_PASS events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes=979
NATIVE_P03_PID parent=46903 child=46920 segments=3 pauses=0
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_P03_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947
NATIVE_P03_DISK_PASS events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes=979
```

**反例**　只对定向日志副本在内存中分别删第二段、将第二段移到交接开始前、复制第二段、替换中段 PID、改中段回执为已暂停，五项均触发控制器失败。该组只验证断言辨别力，执行过程和持久化证据取上面实际应用。

## 离线复跑

原 Mac 仓库根，独立后台图形会话。按 [缓存准备](MACOS_V09_M05_EXECUTOR.md#复跑入口与联测对时) 预置 NSH 0.11.1 `9b9260c` 源码私有副本与已核 CLI，Rust 1.98.1 arm64 和只含锁定输入的独立离线缓存副本。以下路径变量使用绝对路径。脚本会执行签名、依赖树、进程、存储及正式包测试字符串检查。

```sh
set -eu
umask 077
base=$(mktemp -d /private/tmp/pawko-p03.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" \
  PAWKO_NATIVE_TEST_BUILD=1 CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6 \
  PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh > "$base/native.log" 2>&1
work=$(sed -n 's@^Native test app: \(.*\)/PawkoTest.app$@\1@p' "$base/native.log")
test -d "$work/PawkoTest.app"
grep -E '^NATIVE_P03_|^M02 agent-|^NATIVE_M05_CHILD_PASS|^NATIVE_M06_PASS' "$base/native.log"
```

同包定向复跑，每次新建私有目录。仅冷构建加 P03 可将 `PAWKO_P03_ONLY=1` 加入上一条 env 命令。完整命令保留 M05 和 M06。

```sh
profile=$(sed -n "s/^profile='\(.*\)'$/\1/p" tools/test-mac-native.sh)
app="$work/PawkoTest.app/Contents/MacOS/Pawko"
codesign --verify --deep --strict "$work/PawkoTest.app"
out=$(mktemp -d "$base/single.XXXXXXXX")
PAWKO_P03_ONLY=1 /usr/bin/python3 test/mac-m03-restart.py "$app" "$out" "$profile" > "$out/test.log" 2>&1
grep -E 'NATIVE_P03_|NATIVE_M05_WORKER' "$out/test.log"
```

用 `PAWKO_M05_ONLY=1` 替代单项变量可在全新根复跑 M05。后续若有外部时序对照，可观察独立的 `$out/agent-switch.log` 中交接标记和三笔 WORKER，不共享目录、锚点或密钥。本轮无外部联测。

## 回归及产物

隔离新目标全量退出 0。M03 13 个、M02 驱动 17 个、服务 5 个主进程均退出 0，另有 P03 和 M05 各 1 个同签名子进程。另起的 M05 回归仍通过原有指定停止和迟到拒写。M06 原八个后台观察点通过。P03 目录只有一份导出，M05、M02 正向、P07、P09、M04 各在自己的隔离目录写 1 份。全量共 6 份，定向两轮 P03 各 1 份，定向 M05 另 1 份。测试系统授权面板跳过。预期 P10 故障退出 73。以下为同轮日志。

```text
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_M06_PASS chat=main draft=preserved sent=0 active=guided muted=retained
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_M05_CHILD_PASS parent=44953 child=44974 accepted=2 executor_denied=1 host_denied=1 exit=0
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
```

构建和受测应用由脚本的沙箱阻止联网与 JVM 工具，Cargo 离线锁定，环境和 HOME 隔离。另每隔约 120 ms 从本轮根进程采样自己的子树，未见 JVM，采样可能漏过短生命周期工具。双包签名为本机临时签名。文件清单、依赖树、直接动态库与 nm、strings 单独复核，未见 Java、JNI 或 OpenUI。正式 Pawko 只审计，未运行。P03 标记为下列命令的匹配行数。

```text
test.OsWzRmiU run.bxWhvDfU
2026-12-31T01:43:58.879+08:00 2026-12-31T01:48:02.746+08:00 243.87 0 Counter({'rustc': 3234, 'sh': 1877, 'cargo': 916, 'Python': 403, 'Pawko': 403, 'clang': 196, 'ps': 154, 'build-script-build': 97, 'swift-driver': 31, 'swift-frontend': 21, 'sleep': 21, 'ld': 17, '<defunct>': 9, 'nsh': 4, 'build-script-bui': 4, 'strings': 4, 'grep': 4, 'xcrun': 2, 'cc': 2, 'cp': 2, 'codesign': 2, 'bsdtar': 1, 'find': 1})
warnings 0
tree [('desktop-view-test.tree', 655), ('desktop-view.tree', 620)]
agent-switch log.sha256 4d5a5d1e33f70979dbcbeed6570c12397e5d32d7b8fdbe452330ba2ba5f836a2
agent-audit log.sha256 586a76de42bf40b289ab31308de578eb8b65bf4f390eb10319309690bb45a7de
voice-interview log.sha256 53447e12aa9801f1830c5f7e452bdb58bea10983b040e0b5f5886af7a880e179
voice-switch log.sha256 51dd4b34054ea0280782ba9e112ceab9ba6f2164919e4e8e3878f8f4f3693c02
M03 13 Counter({'0': 13})
M02 17 Counter({'0': 17})
SERVICES 5 Counter({'0': 5})
M02 agent-switch pid 44843 exit 0
M02 agent-audit pid 44908 exit 0
M02 voice-interview pid 44953 exit 0
M02 voice-switch pid 44304 exit 0
sampled test PIDs 37 formal samples 0
active owned apps 0
parent and child in samples [True, True]
Pawko local.pawko.native.Pawko.runbxWhvDfU
Mach-O 64-bit executable arm64 f470a03412228a4e20a69e4127da2ed935a7e21a09dca2af91b3aa921bedc3e7
files ['Contents/Info.plist', 'Contents/MacOS/Pawko', 'Contents/_CodeSignature/CodeResources']
verify=0 ['Signature=adhoc']
links 33
nm p03 matches 0
strings p03 matches 0
openUI matches 0
PawkoTest local.pawko.native.PawkoTest.runbxWhvDfU
Mach-O 64-bit executable arm64 03ff6a566d389818a3cc276d5844480c249b6906690a5073fb06fb163601b75d
files ['Contents/Info.plist', 'Contents/MacOS/Pawko', 'Contents/_CodeSignature/CodeResources']
verify=0 ['Signature=adhoc']
links 34
nm p03 matches 10
strings p03 matches 13
openUI matches 0
core task/agent/handoff/interview/vault pinned sources match
Mac fixture sources match
```

```sh
wc -l "$(dirname "$work")"/*.tree
for name in Pawko PawkoTest; do
  app="$work/$name.app"
  bin="$app/Contents/MacOS/Pawko"
  codesign --verify --deep --strict "$app"
  codesign -dv --verbose=4 "$app"
  shasum -a 256 "$bin"
  otool -L "$bin"
  for tool in nm strings; do
    "$tool" "$bin" | grep -Ec 'NATIVE_P03_|agent-switch|agent-audit|interview_handoff|agent-dispatch|agent-events' || true
  done
done
```

原生 Mac 仅改隔离入口和回归。`tools/build-nsh-macos.sh` 的私有归档固定相册 `9992965`，覆盖任务 `023bf6d`。task、agent、handoff、interview、vault 的构建输入均与对应 Git 对象逐字节一致。正式归档仍为 `6d8991e`。报告保留本次原始标记、失败片段、摘要和复跑命令。双包附加探针 `libjvm|libjava|JavaVM.framework|openui|gradlew|jpackage|JNI_CreateJavaVM` 均未命中。仅清理本轮自建临时根，原有改动、离线缓存及固定输入保留。

## 模拟与未验

真实 AppKit 窗口、NSH 控件、A 菜单、Rust 子进程、受保护转写和输出文件均由本机实际执行。输入为合成 PNG、转写文本和内置规则 Agent，权限、会话证据和防回滚锚点由隔离测试提供。覆盖同一次切换和访谈持久化的同步交错，未量测连续语音采集或转写时延。未验正式切换入口、真人审批、真实模型与麦克风、系统相册和目录授权、真实照片、配对设备、已提交外部请求的插件替换及完整生命周期清理。未改调度或暂停用例，未启正式加载。
