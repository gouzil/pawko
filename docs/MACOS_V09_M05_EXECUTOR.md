## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `81f171b392f67a6bcc0032c1254064003ccb9162`（2026-12-31 00:16:40 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：新增整份记录（`81f171b`）：M05 Rust 执行子进程关闭输入、持久化暂停、拒绝迟到片段、退出并交付匹配回执的隔离证据。

# Mac M05　访谈执行端关输入、退出与回执交付

**本轮通过 Mac 隔离合成转写子进程验证。** 代码 `faf3bb5`，基线 `28f824f`。正确停止结果来自无窗口 Rust 子进程。主进程独立回读加密访谈、等待子进程退出并核对待处理请求。执行端已经退出但正确回执还扣在投递队列中时，A 菜单、B 主窗和 C 伴随窗仍显示「暂停中」。本轮只有合成执行器，真实设备接入和已配对 Android 下载尚待验证。

## 依据与基线失败

核对事项 77 的 e1279，附件 `Pawko-PRD-v0.9.md` 的 SHA-256 为 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。原文第 604 行 M05、150–151 行的执行状态、206 行 LIVE-06 及第 20 章的真机前提见 [上轮记录](MACOS_V09_M05_INTERVIEW.md#原文与已有证据)。本次复用同一 B 交互页、A 菜单、C 状态字段与待确认第二张封面。

在 `28f824f` 私有归档只跑旧 `test_interview()`，在应用退出后检查 `voice-interview.log` 至少有一行以 `NATIVE_M05_WORKER ` 开头。程序虽有原成功标记，新增断言退出 1。

```text
NATIVE_M05_PASS entries=3 receipt=synthetic cover=2 writes=1
M05 no executor evidence
```

固定版 `9992965:shared/album/src/interview.rs` 第 78 行说明 `set_phase` 只持久化意图。Rust `vault/conversation.rs` 的 `Speech` 接口调用同一个 `Interview::open` 与 `append/set_phase`。现有 Mac 旧访谈宿主负责合成片段追加，P10 的独立进程做保活和故障注入。两者都缺少 Mac 转写输入停止、退出和回执交付的组合路径。

## 实际执行顺序

- [测试包专用入口](../mac/NativeEntrypoint.swift) 在初始化 NSApplication 之前处理 `--m05-executor`。PawkoTest 从自己的签名可执行文件启动一次无窗 Rust 子进程。任务指令走私有有序 Unix 流。子进程借用原测试控制器的模拟授权通道，密钥不经命令行、环境或记录传递。父端逐次让出独占目录锁，子端在授权后使用原绑定的 `View::record`。回合结束父端重新取得锁并验证主对话、独立锚点及密文回读。
- [语音驱动](../mac/nsh-host/interaction_fixture.rs) 在原回答中注入「等一下」。共用 VoiceRuntime 完结旧播报并拒绝旧票，第一段之后访谈子进程仍写入第 2 段，收音票和语音代次保持不变。随后完整指定「暂停访谈转写」才向 `sub-1` 的转写版本 2 请求暂停。合成音频日志从 `barge` 到 `result_stored(old-play)` 再到 `target`，旧输出只落一份，后续收音仍使用 `old-capture`。
- [Rust 执行端与宿主](../mac/nsh-host/desktop_chat_fixture.rs) 在有序输入流读到该请求时先返回 `queued`，等待单独的 `drain`。此时共用阶段仍为 Accepting。三个入口都读出「暂停中」后，B 收起，A 确认第二张封面的导出请求，锚点 3→4，写入 0，重新挂载 B。程序再放行这次暂停。同步依赖队列、控件读回和子进程操作顺序，轮询间隔和超时用于界面就绪及故障保护。
- 子端先关闭唯一输入方向，提交 `Phase::Paused`，释放并重开同一加密簿，实际尝试写入序号 3，得到 Denied，并回读版本 3、片段 2、暂停。只有这些条件成立才把任务、请求前版本、读回状态和 PID 写回私有通道并退出。父端锁定自己的子进程对象，要求回读一致、版本只加一、退出码 0。有效结果暂存在进程内，三入口仍等候投递。
- 错目标与过期版本只作为负向输入，分别替换实际收件封套里的任务或版本。绑定 `map/2` 和 `sub-1/1` 均无法消费等待项。交付子进程返回的原始 `sub-1/2` 后三处才显示「已暂停」。重复回执被拒。相册在交付后才执行已获确认的单次调度，写入并回读，核对第二张封面和两项素材顺序。再次投递第 3 段，已退出子进程的输入写失败，宿主本身也实际调用 Rust 转写写入并得到 Denied。加密簿发布头 5，转写版本保持 3，事件数保持 2。
- [主窗驱动](../mac/Main.swift) 从 A 的 NSMenuItem、B 已挂载 NSH 控件及 C 的 NSTextField 同轮读回。控制器还校验 B 可见、C 显示、同一主对话没有误发。末轮 AppKit 处于非激活状态。以下是应用自己的控件读数，未读取桌面上的其他窗口。控制配送是程序触发，前台应用焦点、人工菜单和实际说话未验。

**投递边界**　`wrong`、`stale` 只修改一份实际返回封套的负例副本。有效投递从未改写的子进程返回值取出。控制器在唯一一次有效匹配前持有原数据。错误样本不参与状态落盘。版本 2 指转写簿条目版本，独立锚点 5 指整个加密会话簿的发布代次。相册 head 是另一项任务的进度。

## 三入口与任务时间

本机初始记录 `2026-12-30T15:17:56.813+00:00`。下表的微秒取宿主单调时钟，从启动访谈会话开始。Unix 毫秒取程序核验 A/B/C 一致之时，与子进程、进程树采样共用本机时钟。两列采样点不同，不能作为声学打断或网络延迟。

| 事件 | 宿主相对 µs | A/B/C Unix ms | 持久版本 | 段数 | 三处显示 | 本地模拟图块字节 |
|---|---:|---:|---:|---:|---|---:|
| begin | 51667 | 1798643877541 | 1 | 1 | 进行中 | 7 |
| barge | 877639 | 1798643877830 | 2 | 2 | 进行中 | 14 |
| target | 1038598 | 1798643877990 | 2 | 2 | 暂停中 | 21 |
| wrong | 1607456 | 1798643878426 | 3 | 2 | 暂停中 | 28 |
| stale | 1618986 | 1798643878565 | 3 | 2 | 暂停中 | 35 |
| deliver | 1757500 | 1798643878711 | 3 | 2 | 已暂停 | 42 |
| repeat | 2045083 | 1798643878998 | 3 | 2 | 已暂停 | 49 |
| late | 2280054 | 1798643879233 | 3 | 2 | 已暂停 | 56 |

屏幕尚未收到合格结果时，存储的第 3 版已经可读。下列按同一隔离进程日志里的实际标记顺序摘录。结果数组依次为转写版本、片段数及暂停标记。UI 文本来自应用内读回，A 的状态项读取不要求真人将菜单展开。

```text
NATIVE_M05_SPAWN parent=14799 child=14827 unix_ms=1798643876813
NATIVE_M05_WORKER {"base":0,"blocked":0,"input_closed":false,"op":"segment","parent":14799,"pid":14827,"result":[1,1,false],"task":"sub-1","unix_ms":1798643876860}
NATIVE_M05_UI status unix_ms=1798643877541 A=正在回答 · 访谈转写 进行中 · 地图 7/56 B=正在回答 · 访谈转写 进行中 · 地图 7/56 C=正在回答 · 访谈转写 进行中 · 地图 7/56
NATIVE_M05_WORKER {"base":1,"blocked":0,"input_closed":false,"op":"segment","parent":14799,"pid":14827,"result":[2,2,false],"task":"sub-1","unix_ms":1798643877686}
NATIVE_M05_UI m05-barge unix_ms=1798643877830 A=继续听 · 访谈转写 进行中 · 地图 14/56 B=继续听 · 访谈转写 进行中 · 地图 14/56 C=继续听 · 访谈转写 进行中 · 地图 14/56
NATIVE_M05_UI m05-target unix_ms=1798643877990 A=继续听 · 访谈转写 暂停中 · 地图 21/56 B=继续听 · 访谈转写 暂停中 · 地图 21/56 C=继续听 · 访谈转写 暂停中 · 地图 21/56
NATIVE_M05_WORKER {"base":2,"blocked":1,"input_closed":true,"op":"pause","parent":14799,"pid":14827,"result":[3,2,true],"task":"sub-1","unix_ms":1798643878411}
NATIVE_M05_REAP child=14827 status=0 unix_ms=1798643878412
NATIVE_M05_RECEIPT event=wrong child=14827 task=map prior=2 accepted=false
NATIVE_M05_CONFIRM head=4 writes=0 stale=refused current=approved
NATIVE_M05_UI m05-wrong unix_ms=1798643878426 A=继续听 · 访谈转写 暂停中 · 地图 28/56 B=继续听 · 访谈转写 暂停中 · 地图 28/56 C=继续听 · 访谈转写 暂停中 · 地图 28/56
NATIVE_M05_RECEIPT event=stale child=14827 task=sub-1 prior=1 accepted=false
NATIVE_M05_UI m05-stale unix_ms=1798643878565 A=继续听 · 访谈转写 暂停中 · 地图 35/56 B=继续听 · 访谈转写 暂停中 · 地图 35/56 C=继续听 · 访谈转写 暂停中 · 地图 35/56
NATIVE_M05_RECEIPT event=deliver child=14827 task=sub-1 prior=2 accepted=true
NATIVE_M05_UI m05-deliver unix_ms=1798643878711 A=继续听 · 访谈转写 已暂停 · 地图 42/56 B=继续听 · 访谈转写 已暂停 · 地图 42/56 C=继续听 · 访谈转写 已暂停 · 地图 42/56
NATIVE_M05_RECEIPT event=repeat child=14827 task=sub-1 prior=2 accepted=false
NATIVE_M05_EXPORT head=6 cover=2 writes=1 readback=verified
NATIVE_M05_UI m05-repeat unix_ms=1798643878998 A=继续听 · 访谈转写 已暂停 · 地图 49/56 B=继续听 · 访谈转写 已暂停 · 地图 49/56 C=继续听 · 访谈转写 已暂停 · 地图 49/56
NATIVE_M05_DENY input=closed transcript=denied source_order=3
NATIVE_M05_UI m05-late unix_ms=1798643879233 A=继续听 · 访谈转写 已暂停 · 地图 56/56 B=继续听 · 访谈转写 已暂停 · 地图 56/56 C=继续听 · 访谈转写 已暂停 · 地图 56/56
NATIVE_M05_PASS entries=3 receipt=child cover=2 writes=1
```

### 交付文件与保护存储

Python 控制器校验语音日志次序、所有片段 ID、播放结果字节、三入口状态、相册确认先后及密文头。每轮地图替身实际写入 8 个有序本地块，在子进程运行、请求已发、退出待交付、已暂停后继续推进，父进程回读全量。导出由既有隔离 Rust 写入宿主交付，批准范围为模拟，密文回读与封面顺序经校验。以下为本轮主套件的 SHA-256，密钥和签名每次重建。

```text
interview/map.offline 0o600 56 131fc3a96dec7a8fe510d6f9d641133dbad7de3d74d1e01a17d884e69f096989
interview/m02-01234567-89ab-cdef-0123-456789abcdef/body/out_01234567-89ab-cdef-0123-456789abcdef 0o600 979 480e62b2969ddacccab513b9f59fb90f522e758fd64ac4338c65170e75db6af0
interview/m03-private-install/conversations_v1 0o600 655 ba206d50fbb84a9aa2449a18472a1eff5c382b85eab7a347ef4701efdf3f533e
voice-interview.log 8491ed30d0d91987e3c923f96c4686eb7cf4b6328e8824ac4eb33156840cbf3a
```

### 复跑入口与联测对时

沿用 [离线输入准备](MACOS_V09_M05_INTERVIEW.md#离线复测)，设置绝对路径 `RUST_TOOLCHAIN_BIN`、`NSH_SOURCE`、`NSH_BIN`、`CARGO_HOME`。两项缓存均为私有副本。需要有图形会话。脚本只对独立 PawkoTest 运行程序驱动，正式包仅检查。根目录运行下列命令，执行完整回归。

```sh
set -eu
umask 077
base=$(mktemp -d /private/tmp/pawko-m05.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" \
  PAWKO_NATIVE_TEST_BUILD=1 CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6 \
  PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh > "$base/native.log" 2>&1
grep -E '^NATIVE_M05_(CHILD_PASS|DISK_PASS|PASS)' "$base/native.log"
work=$(find "$base/runs" -name PawkoTest.app -type d -prune | sed 's@/PawkoTest.app$@@')
for name in Pawko PawkoTest; do
  package="$work/$name.app"
  codesign --verify --deep --strict "$package"
  bin="$package/Contents/MacOS/Pawko"
  shasum -a 256 "$bin"
  otool -L "$bin"
  for tool in nm strings; do
    "$tool" "$bin" | grep -Ec 'pawko_m05_executor|m05-executor|InterviewWorker|interview_read|voice-interview|m05-dispatch|NATIVE_M05_' || true
  done
done
```

同一签名包复跑 M05 时，每次分配全新目录。若仅需第一次冷构建加 M05，可在上方 env 命令的变量部分加入 `PAWKO_M05_ONLY=1`。在另一个终端可事先准备对时程序，读取此驱动独享的 `$out/voice-interview.log`。每次读取控件后刷新输出。可监听本轮日志的标记同步，勿用固定秒数判断转写是否暂停。下面的 `out` 由命令现场生成。不要向对端复制锚点、私钥和访谈密文。

```sh
set -eu
umask 077
profile=$(sed -n "s/^profile='\(.*\)'$/\1/p" tools/test-mac-native.sh)
app="$work/PawkoTest.app/Contents/MacOS/Pawko"
test -n "$profile"
codesign --verify --deep --strict "$work/PawkoTest.app"
out=$(mktemp -d "$base/single.XXXXXXXX")
echo "$out"
PAWKO_M05_ONLY=1 /usr/bin/python3 test/mac-m03-restart.py "$app" "$out" "$profile" > "$out/run.log" 2>&1
grep '^NATIVE_M05_' "$out/voice-interview.log"
grep 'NATIVE_M05_.*PASS' "$out/run.log"
```

适合联测的标记为 `NATIVE_M05_UI m05-barge`、`m05-target`、`NATIVE_M05_REAP`、`m05-deliver` 和 `m05-late`。保留一次运行的 PID、任务、请求版本、UTC 毫秒、本机单调偏移及对端独立任务进度。跨端比较需记录两端时钟偏差。这里没有 Android 连接、对端屏障或真实离线下载。本轮完整回归一次和按此入口单独复跑三次，各次均使用独立安装及新进程。下表顺序为子进程 PID、插话、指定、回收、交付、迟到检查的 Unix 毫秒和末次单调微秒，时间来自应用日志。

```text
pass 14827 barge 1798643877830 target 1798643877990 reap 1798643878412 deliver 1798643878711 late 1798643879233 last_us 2280054
pass 16478 barge 1798643968028 target 1798643968248 reap 1798643968541 deliver 1798643968835 late 1798643969328 last_us 2283749
pass 16551 barge 1798643971672 target 1798643971829 reap 1798643972118 deliver 1798643972402 late 1798643972892 last_us 2146281
pass 16628 barge 1798643975150 target 1798643975307 reap 1798643975593 deliver 1798643975883 late 1798643976368 last_us 2095162
```

单轮时间原始标记另有 `NATIVE_M05_STEP` JSON 行，携带同代次、实际片段数、任务、转写版本和磁盘字节。完整复测命令中的 `base` 为新主目录。主套件日志位于 `$base/runs/test.*/voice-interview.log`，单项位于 `$out/voice-interview.log`。本地全量命令未接入外部设备。未来模拟器复测可独立启动地图任务，取以上标记与其单独日志作对齐。

## 离线回归与隔离

Mac 完整回归启动 32 个 PawkoTest 主进程（M03 13、M02 驱动 14、服务 5）均退出 0，其中 M05 另起 1 个同签名无界面子进程并回收。P10 子进程退出 73 是故障注入预期。主套件 M02 批准、P07、P09、M04 相册显式继续、M05 各导出 1 份，分目录共 5 份。三次 M05 单项各自独立写入及回读 1 份。旧 P06 的独立宿主四项见 [前轮记录](MACOS_V09_M05_INTERVIEW.md#失败与离线回归)，本轮复测主套件 P06。独立 Rust 库复验用未改的 `git archive 9992965 shared/album`，在私有副本执行 `cargo test --frozen --offline --locked --manifest-path "$base/core/shared/album/Cargo.toml" --features experimental-native-vault --lib`。

```text
test result: ok. 93 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.03s
NATIVE_ENTRIES_PASS: NSH select, hide B, A summary, reopen C, C to B, invalidate hidden B
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic
NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_M04_ALBUM_DISK_PASS initial=1 blocked=9 peer=7 queued=denied resumed=explicit exports=1
NATIVE_M05_CHILD_PASS parent=14799 child=14827 accepted=2 executor_denied=1 host_denied=1 exit=0
NATIVE_M02_PASS M05-interview checkpoints=6 other=2 writes=1
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor

```

**构建检查**　NSH 0.11.1 固定 9b9260c，Rust 1.98.1，arm64。正式包和隔离包均通过深层严格签名检查。隔离入口在 Swift 条件编译及 Rust 测试特性之后，正式包检查专门增加子进程符号拦截。表中 nm 与 strings 仅匹配 M05 入口、角色、执行器、轨迹标记。代码签名、程序文件、动态链接库、离线普通与构建依赖以及构建日志均核查。沙箱限制远端 IP 与 Java 家族。进程从本轮构建 PID 向下采样，每轮间隔约 180 ms 加 ps 耗时，另由原驱动检查子树，抽样不能证明瞬时进程完全不存在。正式原归档和隔离工作副本的 interview 与 vault/conversation 源逐字未改。

```text
Pawko local.pawko.native.Pawko.rune8s6yXkj 33 links 3 files 6ebb3969ba5bf6fa7dc0b3b02e02e7f4e8a7a57667fae5889e22edc44d334ff0
nm 0
strings 0
PawkoTest local.pawko.native.PawkoTest.rune8s6yXkj 34 links 3 files fbdab64d59db8423f6d756bae543673658e4f944ecc557a0764727f445bfeb6a
nm 11
strings 16
desktop-view 620 lines
desktop-view-test 655 lines
build warnings 0
6d8991e 43 changed []
9992965 47 changed ['src/lib.rs', 'src/render.rs', 'src/services.rs', 'src/supervisor.rs', 'src/task.rs']
src/interview.rs 694c329ee65d9618476e777127addb928bb7d0683e5051203aae97aab3f4f4b0
src/vault/conversation.rs dd2908861838a7e824ef8d18e4812b065457ed4296110a056496f2607ccccde8
M05_DESCENDANT unix_ms 1798643877011 pid 14827 parent 14799
samples 1215 ['(Pawko)', '(Python)', '(ar)', '(bash)', '(build-script-bui)', '(cargo)', '(cat)', '(cc)', '(clang)', '(codesign)', '(ld)', '(llvm-otool)', '(nsh)', '(otool-classic)', '(ps)', '(rustc)', '(sleep)', '(swift-frontend)', '(xcrun)', '<defunct>', 'Pawko', 'Python', 'build-script-build', 'cargo', 'clang', 'codesign', 'cp', 'grep', 'ld', 'nsh', 'ps', 'rustc', 'sh', 'sleep', 'strings', 'swift-driver', 'swift-frontend']
JVM tools set()
exits Counter({'M02': 14, 'M03': 13, 'SERVICES': 5})
exports [('interview', 979), ('live', 979), ('m02-approval', 979), ('p07', 979), ('p09', 979)]
```

进程树采样从本轮 `sh tools/test-mac-native.sh` 的 PID 开始，用 `/bin/ps -axo pid=,ppid=,comm=` 按 PPID 递归过滤。只记录本组进程名、父子关联和本机时钟。子进程由主进程 `wait` 回收，测试末尾按本轮完整路径检查，存活数 0。系统素材选择面板使用既有 `PAWKO_SKIP_PANEL=1` 关闭。其他工作区、端口、现场和共用固定输入未参与。

对固定 Rust 版本的主体逻辑没有另外写入文件。独立核心复跑先用下列命令在私有目录准备源文件及构建输出。版本用本地固定输入，脚本取隔离宿主的构建限制。

```sh
mkdir -m 700 "$base/core"
git archive 9992965 shared/album | tar xf - -C "$base/core"
CARGO_TARGET_DIR="$base/core-target" CARGO_NET_OFFLINE=true RUSTC="$RUST_TOOLCHAIN_BIN/rustc" \
  /usr/bin/sandbox-exec -p "$profile" "$RUST_TOOLCHAIN_BIN/cargo" test --frozen --offline --locked \
  --manifest-path "$base/core/shared/album/Cargo.toml" --features experimental-native-vault --lib
```

调试期对照各用独立目录，旧版红灯 1 份、早期接线探针 3 份、新驱动初跑 1 份，每次均在程序确认后输出 1 份。上面主套件和专项回归数字均已剔除这些调试目录。

### 共用接口与测试范围

`interview.rs`、`vault/conversation.rs` 和共用锁文件均取本仓库对象。当前测试宿主复用共用核心的写入转写能力，专用子进程只负责编排合成输入和关闭流程。测试包的模拟会话在两个进程分别绑定。原宿主与子进程串行占有簿锁，共用同一独立 Python 锚点，未验证多宿主同时写入或正式密钥托管。本轮没有签发正式能力或启用正式加载。禁用 Java，未增加 OpenUI 或依赖项。离线联测记录已嵌入本文件，用户原工作区、共享核心和其他端均保留。

## 失败及未验

- 旧包基线 `M05 no executor evidence` 是预期失败。增量接线初次在执行端退出后写关闭的 socket 收到 SIGPIPE，父应用退出 -13。仅给该 IPC 端点设 SO_NOSIGPIPE 后，真实迟到投递得到写失败，保留双重拒绝断言。最初离线库缓存缺锁定归档，在本轮私有缓存补齐已有归档后复跑通过。正式构建需要 aes 0.9.4、inout 0.2.6，独立 Rust 库还需要 syn 3.0.10。最后一套和三次单项无失败。
- [共用 Rust](../mac/nsh-host/desktop_chat_fixture.rs) 的执行、加密转写和真实子进程退出、错误回执拒绝以及相册导出属于本机实测。身份和权限均为合成授权。隔离子进程实际消费两段固定文本，能够停止这条测试输入。固定口令、地图文件和错票投递由测试宿主驱动。录音转写设备、正式访谈服务、真实声学识别和停止、双端授权、配对下载、跨端断线重试、暂停后恢复及真实时间延迟未验。正式停设备仍须另有设备执行端与可核对凭据。
