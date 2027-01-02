## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `81f171b392f67a6bcc0032c1254064003ccb9162`（2026-12-31 00:16:40 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：在开头补充后续复测指引（`81f171b`），指向 M05 Rust 执行子进程记录。

# Mac M05　插话后只暂停访谈转写

> 后续复测见 [M05 Rust 执行子进程与对时记录](MACOS_V09_M05_EXECUTOR.md) `faf3bb5` 复测播报中插话。执行端仍能追加第 2 段，点名后等待回执。子进程关闭输入、持久化暂停、拒绝迟到片段并退出。A/B/C 等到匹配结果才显示「已暂停」。合成片段、模拟授权、本地地图替身，正式录音转写与 Android 配对下载待验。 下文为 `984f03d` 旧宿主的模拟回执记录。

**隔离客户端通过合成场景，双端真机待验。** 基线 `d6cc487`，本地代码 `984f03d`。旧播报的完成回执到达时，访谈仍可写第 2 段。随后指定暂停，三个入口在未回执、错任务回执、过期回执下连续显示「暂停中」。目标回执到达并回读暂停版本后才显示「已暂停」。同一相册完成导出 1 次，离线地图替身继续写到 56 字节。

## 原文与已有证据

只读对照事项 77 的 e1279 附件 `Pawko-PRD-v0.9.md`，SHA-256 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。第 20 章 M05 在第 604 行。以下为本行原文。

| 编号 | 操作 | 通过条件 |
|---|---|---|
| M05 | 播报中插话，随后指定「暂停访谈转写」 | 插话先停旧播报。只有明确指定的转写任务暂停，相册和地图不受影响。没有停止回执时不得显示已停 |

第 20 章的环境要求原文如下。

> **验收场景**　用一台 Mac 同时运行相册和访谈转写，另用已配对的 Android 下载离线地图。按授权开启语音。用下列场景检验三个窗口的状态是否一致，分别记录模拟、原生客户端和双端真机的证据。

另对照第 150 行的暂停显示条件和第 206 行的 LIVE-06。M01 和 M06 的实窗收放见 [任务索引](MACOS_V09_NATIVE_TASK_VIEW.md)，封面与菜单链沿用 M02，子会话和保护锚点沿用 [M03](MACOS_V09_M03_RESTART.md)。[P06](MACOS_V09_P06_INTERACTION.md) 已验打断及旧音票，[M04](MACOS_V09_M04_VOICE.md) 已验原会话继续。上次 [相册控制](MACOS_V09_M04_ALBUM_CONTROL.md) 暂停的是相册，清单作为独立对照。本轮的目标是独立访谈 `sub-1`，无清单替代。P03 [旧宿主](../test/mac-album-task/README.md) 已验合成访谈多来源顺序，未重做 Agent 交接。

## 修正前

在 `d6cc487` 的私有归档中，仅在 [Main.swift](../mac/Main.swift) 原 `voice-cross` 驱动找到「暂停相册」后、按下前加入下列断言。该轮已确认的相册已进入调度。实窗缺访谈状态，进程退出 1。

```swift
guard containsCaption(root, "访谈转写 进行中") else { nativeTestFailure("M05 no interview on interaction page") }
```

```text
NATIVE_TEST_FAILED: M05 no interview on interaction page
```

预期失败只定位页面缺口。为复现本轮归档探针，按下文环境准备后将 `git archive d6cc487 mac desktop tools shared test/mac-interaction test/mac-m03-restart.py` 展开到独立目录，副本 `build-mac-native.sh` 的归档和模拟根仍指向本地原仓库。临时控制器保留 run、anchor 及其辅助函数，末尾仅执行以下步骤，沿用工具脚本的签名与沙箱。

```python
folder = Path(RUN) / "red"
folder.mkdir(mode=0o700)
(folder / ROOT.name).mkdir(mode=0o700)
run("voice-cross", "NATIVE_M04_ALBUM_PASS", folder, anchor(folder / "cross.sqlite"))
```

共用核心本轮仅从本仓库读固定对象，未写入共用目录。组合接线复用 NSH 交互页现成状态组件与宿主刷新通知。旧语音执行走原 `interrupt`。正式包没有新增外部入口。

## 程序触发与本机实测

1. 独立签名的 PawkoTest 进程在主会话开启双路合成语音，使用模拟授权。共用 [会话夹具](../mac/nsh-host/desktop_chat_fixture.rs) 从该进程的私有安装目录开加密簿，给独立子会话绑定转写读写范围。共用 Rust `View::record` 提交第 1 段，旧回答在途。B 主窗按 NSH 第 2 张封面、切走再返回。A 状态栏旧确认失效。后续沿用同一张封面及原任务确认票据校验。
2. [语音测试宿主](../mac/nsh-host/interaction_fixture.rs) 在旧播放尚未完成时向同一收音请求注入「等一下」，走原打断处理和合成播放完成。旧票再次完成及迟到片段被拒，收音继续。转写又写进一段，版本 1→2。下一次合成收音返回完整「暂停访谈转写」才请求暂停。整个流程主对话保持空历史，相册的版本与写入统计在插话期间保持不变。
3. 暂停请求绑定转写子会话及转写版本 2。先不给回执，再依次给地图回执及版本 1 的旧回执，读取加密访谈仍为 Accepting，只显示「暂停中」。此时 A 菜单明确确认同一份相册，锚点 3→4，写入 0。模拟执行端给匹配回执后，经 `Speech::Phase(Phase::Paused)` 落盘并通过独立授权视图回读版本 3，三处才显示「已暂停」。重送回执版本不变。再从原采集票输入地图问题，第三段访谈真实调用返回 Denied，迟到的旧播报仍被拒绝。原生加密簿独立锚点版本 5，包含建会话与子项、两次追加、一次阶段变化。
4. [相册执行端](../mac/nsh-host/album_entries_fixture.rs) 复用既有提交前等待点。暂停回执后调度先前显式确认的请求进入原 Rust 执行和原生写入宿主，锚点到 6，核对封面二和两张素材顺序，导出恰好 1 份。另一个相册头 2。合成离线地图每轮交错落一块并同步到独立文件，父进程核对从 A 到 H 的完整字节和大小。地图进度来自文件长度，任务暂停不改变这条写路径。

### 界面读数与操作顺序

在 AppKit 主队列读取 A 状态栏下的 NSMenuItem 标题、B 主窗实际装载的 NSH 交互页控件文字及 C 伴随窗状态字段。B 通过 AppKit 自身视图树查找该标签，并核对仍挂在可见主窗。A 和 C 必须与 B 相符。程序检查静音和结束可用、继续按钮禁用、主会话未换代。等待期间离开 B 交互页，从 A 确认以后再挂载，旧版本回执仍显示暂停中。未调用系统截图、屏幕录制或其他应用的辅助功能。以下为程序读数，A 的状态条目由应用内读取，未实测真人拉开菜单。

```text
NATIVE_M05_UI status A=正在回答 · 访谈转写 进行中 · 地图 7/56 B=正在回答 · 访谈转写 进行中 · 地图 7/56 C=正在回答 · 访谈转写 进行中 · 地图 7/56
NATIVE_M05_UI m05-barge A=继续听 · 访谈转写 进行中 · 地图 14/56 B=继续听 · 访谈转写 进行中 · 地图 14/56 C=继续听 · 访谈转写 进行中 · 地图 14/56
NATIVE_M05_UI m05-target A=继续听 · 访谈转写 暂停中 · 地图 21/56 B=继续听 · 访谈转写 暂停中 · 地图 21/56 C=继续听 · 访谈转写 暂停中 · 地图 21/56
NATIVE_M05_UI m05-wrong A=继续听 · 访谈转写 暂停中 · 地图 28/56 B=继续听 · 访谈转写 暂停中 · 地图 28/56 C=继续听 · 访谈转写 暂停中 · 地图 28/56
NATIVE_M05_CONFIRM head=4 writes=0 stale=refused current=approved
NATIVE_M05_UI m05-stale A=继续听 · 访谈转写 暂停中 · 地图 35/56 B=继续听 · 访谈转写 暂停中 · 地图 35/56 C=继续听 · 访谈转写 暂停中 · 地图 35/56
NATIVE_M05_UI m05-ack A=继续听 · 访谈转写 已暂停 · 地图 42/56 B=继续听 · 访谈转写 已暂停 · 地图 42/56 C=继续听 · 访谈转写 已暂停 · 地图 42/56
NATIVE_M05_EXPORT head=6 cover=2 writes=1 readback=verified
NATIVE_M05_UI m05-repeat A=继续听 · 访谈转写 已暂停 · 地图 49/56 B=继续听 · 访谈转写 已暂停 · 地图 49/56 C=继续听 · 访谈转写 已暂停 · 地图 49/56
NATIVE_M05_UI m05-late A=继续听 · 访谈转写 已暂停 · 地图 56/56 B=继续听 · 访谈转写 已暂停 · 地图 56/56 C=继续听 · 访谈转写 已暂停 · 地图 56/56
NATIVE_M05_PASS entries=3 receipt=synthetic cover=2 writes=1
```

同一私有控制器按顺序校验语音文件日志。插话片段 `barge` 之后，旧播报先提交结果回执，才出现 `target`。唯一播报结果逐字回读，内容只含初始样本和「地图进度」。主会话收音请求和代次保持一致，暂停后仍可接收 `after`。

```text
序号 事件 请求 片段或回执类型
1 activated - -
2 capture_started old-capture -
3 playback_started old-play -
4 captured old-capture old
5 played old-play old
6 played old-play answer
7 captured old-capture barge
8 result_stored old-play playback
9 captured old-capture continued
10 captured old-capture target
11 captured old-capture after
```

访谈回读与地图文件采样如下。表中目标始终是待核对的访谈，wrong 的输入回执来自地图。事件数仅统计已提交访谈片段。程序另核对 [独立控制器](../test/mac-m03-restart.py) 的进程退出状态、独立密文锚点和实际文件数量。voice-interview.log 的本轮 SHA-256 为 `4ba97384d2fe7d566640d92bc316b59a9425e213229cf2de98a4bccb84fa5368`。

```text
事件 目标 语音代次 状态 转写版本 事件数 地图字节
begin sub-1 1 进行中 1 1 7
barge sub-1 1 进行中 2 2 14
target sub-1 1 暂停中 2 2 21
wrong sub-1 1 暂停中 2 2 28
stale sub-1 1 暂停中 2 2 35
ack sub-1 1 已暂停 3 2 42
repeat sub-1 1 已暂停 3 2 49
late sub-1 1 已暂停 3 2 56
isolated export byte counts [('interview', 979), ('live', 979), ('m02-approval', 979), ('p07', 979), ('p09', 979)]
m03-private-install/conversations_v1 0o600 649 837a30cd4afa6577375a4ab012d331c49497f3007e7ff1c9c053f4c4ca9b3e47
m02-01234567-89ab-cdef-0123-456789abcdef/body/out_01234567-89ab-cdef-0123-456789abcdef 0o600 979 a43f8bc9655495d9f3381de50930fc71b4382538744c210032332141d312e09a
map.offline 0o600 56 131fc3a96dec7a8fe510d6f9d641133dbad7de3d74d1e01a17d884e69f096989
pawko-p06-interview/log 0o600 1985 b4b08c328bbe6ea3894b460c26bbcd2146a5de5d755f0279eb21be52d56466fd
pawko-p06-interview/results/EVjtG9aVEJIS1ZjAFNBm33QOhkHtVuxszN8hbgRfpOI 0o600 49 5af24301d4bbbb1337aa7215de1a8a1b7c2bb9721ce8abce4980c3315e21ee7f
```

仅保留上述脱敏控件读数和操作记录。日志与两包哈希只标识本轮。独立锚点和密钥随机，文件名、密文哈希与本地签名可随复测变化。

## 模拟与未验

- **模拟**　收音和播报使用共用 VoiceRuntime 的纯文本片段，输入直接指定合成插话和完整目标句。由隔离夹具匹配固定短语并按任务、版本投递模拟回执。身份、权限、信任锚点及设备均为试验输入。执行端回执由固定事件注入，模拟会话中请求与匹配条件只驻留在该进程。地图为同一 Mac 进程顺序交错写入的本地合成块，共 56 字节。
- **执行边界**　共用 `interview.rs` 的 `set_phase` 只持久化阶段意图。转写内容、阶段检查、加密写入回读、迟到追加拒绝、AppKit 与 NSH 渲染、相册实际写入均在本机执行。请求待回执及错票投递由测试宿主模拟，录音设备的真实停止没有执行。本项仍缺正式访谈执行器和跨设备回执，P03 真实执行端缺口保留。
- **未验**　真人插话、语音识别及意图歧义、物理录放、旧音残留时间、系统授权、真实素材和目录、另一台已配对 Android 及其实际离线地图下载、双端时序、人工焦点切换、遮挡和正式身份链。M06 的跨桌面场景另列。保留原播报、系统设置和其他联测进程。

## 失败与离线回归

旧页缺访谈控件的失败如上。初次构建离线副本缺 aes 0.9.4、inout 0.2.6，旧 P06 的专用锁也有缺项，均从既有本机离线归档补齐到临时副本。接线时先触发原 `B hidden and A active` 保护，随后在 B 可见时被 A 拒绝导出，控制器也曾把播放回执事件名写成 playback_completed。将会话同步推迟到原任务摘要核对以后，回相册投影再收窗，派发当前 A 票。完播以实际 `result_stored` 中的播放请求和类型为依据。最终全新目录构建及下列回归均通过。

隔离应用 32 次退出 0，M03 13 次，M02 宿主 14 次，服务 5 次。M01、M02、M03、M04、M06 沿原入口复跑，P01/P02、P06、P07、P09、P10 同轮运行。P10 子进程 73 为注入预期。主套件不同用例目录分开计数，M02 授权、P07、P09、M04 显式继续相册、M05 各 1 份，均为 979 字节。P06 原待确认轨迹、M04 静音与等待恢复阶段 0 份。独立旧 P06 的四条标记列在末尾。

```text
NATIVE_ENTRIES_PASS: NSH select, hide B, A summary, reopen C, C to B, invalidate hidden B
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic
NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_M04_ALBUM_DISK_PASS initial=1 blocked=9 peer=7 queued=denied resumed=explicit exports=1
NATIVE_M02_PASS M05-interview checkpoints=6 other=2 writes=1
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_SERVICES_CATALOG_PASS: entries=4 builtin=1 disabled=1 incompatible=1 remote=1 local_install=3 remote_local=0
NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS
P06_CLOSED_VIEW_SYSTEM_MENU_PASS
P06_JOURNAL_REOPEN_DEDUP_PASS
P06_JOURNAL_TWO_PROCESS_RACE_PASS
```

### 两包与进程

正式包只构建核查，主入口仍锁定。正式和隔离包采用同一组本机工具，代码入口限定在隔离编译分支。正式 shared/album 对照 `6d8991e`，测试包对照 `9992965` 并沿用原 M04、P06 与 P09 构建选择。访谈和会话源文件逐字相同。两包均本机 ad hoc 签名，`codesign --verify --deep --strict` 通过。构建和应用沙箱拒绝远端 IP 与 Java 工具，检查构建日志、包文件、锁定的普通及构建依赖树和动态库。进程采样从本轮构建父 PID 向下追踪，间隔约 200 ms，应用驱动另作子树检查。未见 JVM、Java、JNI 或 OpenUI，抽样可能遗漏瞬时进程。正式包 `nm` 与 `strings` 对 M05、合成交互、语音和隔离对话夹具匹配行数均为 0，测试包为阳性对照。两行十六进制长串分别为本次二进制 SHA-256。

```text
Pawko Mach-O 64-bit executable arm64 strict ad-hoc 33 links 3 files 7a0135282e912b049d79fc1a8c5b82d4d7ad0429d9769235a5c51395a37997c2
nm 0
strings 0
PawkoTest Mach-O 64-bit executable arm64 strict ad-hoc 34 links 3 files 475981dea5b2ff09061843474fd001e4add1f8bb43fd5ff86b521073a5b4bdd1
nm 167
strings 13
desktop-view-test.tree 655
desktop-view.tree 620
6d8991e 43 []
9992965 47 ['src/lib.rs', 'src/render.rs', 'src/services.rs', 'src/supervisor.rs', 'src/task.rs']
src/interview.rs 694c329ee65d9618476e777127addb928bb7d0683e5051203aae97aab3f4f4b0
src/vault/conversation.rs dd2908861838a7e824ef8d18e4812b065457ed4296110a056496f2607ccccde8
voice core identical before journal
warning count 0
app exits Counter({'M02': 14, 'M03': 13, 'SERVICES': 5})
offline activity 1277 ['<defunct>', 'Pawko', 'Python', 'ar', 'bsdtar', 'build-script-bui', 'build-script-build', 'cargo', 'cc', 'clang', 'codesign', 'cp', 'find', 'git', 'grep', 'ld', 'libtool', 'nsh', 'otool', 'ps', 'rustc', 'sh', 'sleep', 'strings', 'swift-driver', 'swift-frontend', 'xcrun']
```

本轮两个包的 CFBundleIdentifier 分别为 `local.pawko.native.Pawko.runVoxSSNhf` 和 `local.pawko.native.PawkoTest.runVoxSSNhf`。M05 进程号取自本轮记录 `M02 voice-interview pid 99001 exit 0`，末轮检查 AppKit 未激活。本轮进程退出后按私有路径复查，剩余应用进程 0 个。 从隔离构建副本抽查四个改动过的 Rust 文件，均与工作区逐字吻合。单独缩窄到 M05、交互测试入口及对话夹具标记，正式包 nm/strings 命中行数 0/0，测试包 5/9。

## 离线复测

在原 Mac 仓库根运行，工具和输入沿用 [P06 离线准备](MACOS_V09_P06_INTERACTION.md#离线复测)。NSH 0.11.1 的源码副本与 CLI 固定在 `9b9260c`，本机 Rust 1.98.1。先设置绝对路径 `NSH_SOURCE`、`NSH_BIN`、`RUST_TOOLCHAIN_BIN` 和含两份锁定依赖的独立缓存副本 `CARGO_HOME`。保留当前后台图形会话，关闭系统素材选择测试。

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
grep '^NATIVE_M05_' "$base/native.log"
work=$(find "$base/runs" -type d -name PawkoTest.app -prune | sed 's@/PawkoTest.app$@@')
for package in "$work/Pawko.app" "$work/PawkoTest.app"; do
  codesign --verify --deep --strict "$package"
  bin="$package/Contents/MacOS/Pawko"
  otool -L "$bin"
  shasum -a 256 "$bin"
  strings "$bin" | grep -Ec 'NATIVE_M05_|m05-dispatch|voice-interview|interview_sample|interaction_fixture|pawko_nsh_test_interaction|voice_service|interview_event|desktop_chat_fixture' || true
  nm "$bin" | grep -Ec 'NATIVE_M05_|m05-dispatch|voice-interview|interview_sample|interaction_fixture|pawko_nsh_test_interaction|voice_service|interview_event|desktop_chat_fixture' || true
done
```

原驱动保留 `voice-interview.log`、`interview/` 及两个依赖树。独立宿主沿用 [上轮 P06 副本复测](MACOS_V09_M04_VOICE.md#离线复测) 和原归档 `84db04e`，临时副本将激活策略设为禁止，窗体仅 `orderBack(nil)`，去掉激活调用。正式包没有启动。本地报告保留阶段读数、任务版本、原始信号及本次摘要，临时应用、构建目录、合成导出与缓存副本均可重建。
