## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `d6cc48792b8482f3d794237e4457a94804caf2a3`（2026-12-30 20:26:13 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac M04 与 P06　关页后静音和同会话继续

基线 `356eb1e`，本地代码 `b545691`。范围是隔离 PawkoTest 的内置合成交互。以 [P06 切换和菜单](MACOS_V09_P06_INTERACTION.md) 为历史对照。本轮替换其中「静音落到整场停止」一格，保留其余切换、打断、急停和重开断言。

[LIVE-06、M04、V04 与 D04 组合验证](MACOS_V09_M04_ALBUM_CONTROL.md) `a9bb60e` 补验已获确认且可调度的相册。静音和继续收音期间相册零导出，独立清单完成七步。重开后显式继续相册并再确认才写出一份。

## 规则与失败对照

PRD v0.9 第 22 章 M04、P06，对照 LIVE-01 至 03、06 至 07。

| 用户动作 | 对象和恢复条件 | 本端观测 |
|---|---|---|
| 隐藏或重开 B、C | 只改显示 | 静音期间离开交互页、隐藏 B、开关 C 后保持静音。结束后重开仍停 |
| 打断 | 当前旧播报结束，收音仍可用 | 合成完成回调只结算播报，另起收音报忙，原收音可接下个片段。切换中已隔离两路，打断只交播报回执，仍须等收音 |
| 静音、继续 | 原会话两路停止，半句话放进未发草稿。授权仍有效且用户点继续，才恢复交互资格 | 切换前、中、后都等各路回执，旧监听、旧票和旧请求失效。继续后用新请求和新片段对话 |
| 暂停指定任务 | 指定执行端确认才显示暂停，语音继续没有恢复任务的作用 | 相册留在原 Review，同伴检查点未动。指定任务暂停和独立执行端回执未验 |
| 结束语音、紧急停止或撤权 | 取消语音恢复资格。全任务停令另按任务核对 | 模拟终止、急停、撤权重授及外部授权换代四格均拒绝原恢复票。单独结束语音仍保留相册 |

旧版固定 `1d0f984`。在私有归档的语音单测模块内用原 setup 建立双路在途后调用旧静音路径 `stop()`，分别送收音、播报回执。执行 `cargo test --offline --locked --lib mac_same_session_mute_probe -- --nocapture`，期望同会话仍为 Active 的断言失败。旧宿主的三份静音日志均以 stopped 结束。同绑定切换的反例在没有「继续」时直接接受新请求。两个探针仅在临时归档内，基线观测如下。

```text
M04 stopped=Ok(Stopped) capture=Err(Stale) playback=Err(Stale) next=Err(Stale)
VOICE_SAME_BINDING active=1 capture=accepted playback=accepted explicit_continue=0
```

## 实测与程序触发

PRD 中暂停针对点名任务，要等执行端回执。打断仅结算当前旧播报，静音同时约束收播，结束释放语音占用。系统紧急停止与个人语音结束分别触发。全任务停止以及指定任务暂停超出个人会话控制范围。

- [离线构建](../tools/build-nsh-macos.sh) 仅隔离测试构建固定共用语音 `34b46f6`。沿用已有单测文件日志，移除该私有日志片段中对单测子模块 mute 的引用。正式相册 `6d8991e`、隔离相册 `9992965` 保持原固定值。共用测试补充 `c0b486e` 的语音运行文件与固定版相同。
- [Rust 测试宿主](../mac/nsh-host/interaction_fixture.rs) 每个场景独立。一次静音和继续持有同一 VoiceRuntime 和原票。切换在途静音取消候选。调用 mute 后迟到的片段、结束、回调和新请求都被隔离。先到的回执只确认对应资源已停，重复回执拒绝，最后一条回执重放过期。取得 Muted 后仍要显式继续。resume 复核当前授权、实例和一次性恢复凭据，同绑定换代。重放继续、复用请求和监听、拿新票喂旧资源、重复片段和迟到旧监听均拒绝。显式输入新片段才有新答，新监听派发两次只执行一次。
- [AppKit](../mac/Main.swift) 驱动原相册 NSH 选择第二张封面，卸载交互页并收起 B。切换前和切换后用 A 菜单静音、继续，切换中从 A 开 [C](../mac/Companion.swift) 点击静音、继续。三组均由 C 结束。检查 A、C 状态同步，部分回执禁用继续，重新展开仍保持静音；结束后两路分开停止，重开无继续。四种取消场景再打开 C 后也保持已停。未切换其他应用前台。
- [进程驱动](../test/mac-m03-restart.py) 独立读私有日志。三组都只有初次和显式恢复两次激活，显式继续后绑定分别为 clear、clear、guided，旧代收音和播报的停止序号均在。恢复后各有一次新收、一次新播，两条请求各一片，结果目录空。四个取消目录中最后事件均为停止，额外收播 0。新进程显式探测主切换日志，4 个旧收播请求、2 个监听和 4 个片段重复，新增片段 0。
- 切换前静音这一格由 Rust 的收音片段返回合成半句，收到第二条独立停止回执后写入原会话的未发草稿。逐次核对主会话代次、B/C 草稿、空历史、第二张封面、Review、进度 2、未确认、同伴头和写入次数。独立进程重开，模拟锚点零推进，草稿文件 inode、时间和密文相同。运行目录（排除构建目录与构建日志）扫描无合成半句明文。两个进程相册导出均 0。

## 离线复测

沿用 [P06 离线环境](MACOS_V09_P06_INTERACTION.md#离线复测) 的本地 NSH、Rust 和独立缓存副本，目录均为本轮新建。应用驱动和构建使用脚本内的远端 IP 与 Java 禁止规则。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-m04.XXXXXXXX)
mkdir "$base/home"
export HOME="$base/home" PAWKO_NATIVE_BUILD_ROOT="$base/runs"
export PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 PAWKO_NATIVE_TEST_BUILD=1
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6
sh tools/test-mac-native.sh
git archive c0b486e shared/album | tar -xf - -C "$base"
cargo test --offline --locked --manifest-path "$base/shared/album/Cargo.toml" --lib voice_service:: -- --nocapture
```

复测前先在隔离目录复制 test/mac-interaction，将副本 run.sh 的 git archive 输入指向当前仓库，App.swift 的 regular 改为 prohibited，makeKeyAndOrderFront 改为 orderBack，删去 app.activate 调用。按旧脚本设置独立测试根与缓存变量。旧 P06 四项从副本的上两级目录运行 `sh test/mac-interaction/run.sh`。共用定向测试使用独立离线沙箱。共用语音定向测试 28 项通过，其中 mute 10 项。无关任务与已暂停任务的调度语义只在共用层测过，核心记录为 `unrelated_steps=3 paused_steps_added=0`。

### 基线反例的复现输入

仅在临时副本运行。以下片段摘自失败探针，放在旧版 voice_service.rs 末尾 tests 的闭括号前。共用核心源文件不参与写入。

~~~rust
    #[test]
    fn mac_same_session_mute_probe() {
        let room = Room::new("m04");
        let (p,mut v,t,_,_)=setup(&room,"synthetic-clear");
        v.begin_capture(&p,&t,"first").unwrap();
        v.begin_playback(&p,&t,"first-play").unwrap();
        let Transition::Waiting {stop, capture:true, playback:true, target:None}=v.stop() else {panic!()};
        assert!(matches!(v.acknowledge_stop(&p,&stop,StopAck{capture:true,playback:false}),Ok(StopOutcome::Waiting {playback:true,..})));
        let StopOutcome::Settled {transition,..}=v.acknowledge_stop(&p,&stop,StopAck{capture:false,playback:true}).unwrap() else{panic!()};
        assert_eq!(transition,Transition::Stopped);
        println!("M04 stopped={:?} capture={:?} playback={:?} next={:?}", v.status(&p),v.begin_capture(&p,&t,"resume"),v.begin_playback(&p,&t,"resume-play"),v.switch(&p,&t,"synthetic-clear",CAPTURE_CAPABILITY,1,PLAYBACK_CAPABILITY,1));
        assert!(matches!(v.status(&p),Ok(Transition::Active(_))));
    }
~~~

## 证据

全新目标中 29 个隔离包进程退出 0。M03 13 个，M02 系列驱动 11 个，服务组 5 个。下表只计相册受限导出，实查三个独立目录各一份 979 字节密文。M04 与 P06 复用同一对进程。

| 回归 | 进程数 | 观测 | 新增导出 |
|---|---:|---|---:|
| M03 | 13 | 草稿、合成转写归属、旧票及十个拒绝场景 | 0 |
| M02 | 5 | 创建、续开、仅摘要重开、拒绝和多任务。一次确认后第二张回读 | 0、1、0、0、0 |
| M04 / P06 | 2 | 停续三格、取消四格、控制九格、重开去重 | 0、0 |
| P07 | 1 | 失败和迟到均拒绝，模拟新授权和新确认后回读 | 1 |
| P09 | 3 | 故障阻断、回退、只核对。文件 inode、时间、字节一致 | 0、1、0 |
| P01 / P02 | 2 | 清单、观测、依赖恢复和局部循环 | 0 |
| P10 | 3 | 模拟子进程退出 73，旧回调拒绝，再次故障隔离 | 0 |

15 个语音日志中仅切换前打断与生效后打断两格各留一条合成播报完成记录。切换前、中、后恢复代次依次为 3、3、4。UI 驱动、磁盘复核、独立旧四项与 Rust 结果摘录如下。

~~~text
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic
NATIVE_M04_RESUME_PASS stage=before same_session=1 replay=0 sent=0 writes=0
NATIVE_P06_MENU_PASS stage=before action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=before action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=before action=emergency hidden=1 writes=0
NATIVE_M04_CANCEL_PASS action=end resumed=0 writes=0
NATIVE_M04_CANCEL_PASS action=emergency resumed=0 writes=0
NATIVE_M04_CANCEL_PASS action=revoke resumed=0 writes=0
NATIVE_M04_CANCEL_PASS action=replace-grant resumed=0 writes=0
NATIVE_P06_REVOKE_PASS waiting=cancelled regrant=stopped late=denied
NATIVE_P06_SWITCH_PASS clear->guided capture=1 playback=1 late=stale duplicate=refused callback=1
NATIVE_M04_RESUME_PASS stage=during same_session=1 replay=0 sent=0 writes=0
NATIVE_P06_MENU_PASS stage=during action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=during action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=during action=emergency hidden=1 writes=0
NATIVE_M04_RESUME_PASS stage=after same_session=1 replay=0 sent=0 writes=0
NATIVE_P06_MENU_PASS stage=after action=mute hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=after action=interrupt hidden=1 writes=0
NATIVE_P06_MENU_PASS stage=after action=emergency hidden=1 writes=0
NATIVE_P06_REVIEW_PASS cover=2 draft=verified progress=2 review=1 confirmed=0 writes=0
NATIVE_M04_DRAFT_PASS process=switch same_chat=1 sent=0
NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0
NATIVE_P06_REOPEN_PASS duplicate_requests=4 listeners=2 segments=4 replay=0
NATIVE_M04_DRAFT_PASS process=reopen draft=sealed sent=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_SERVICES_RESTART_PASS: catalog snapshot consistent across two fresh processes; sampling observed supervised child only in observation phase
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS
P06_CLOSED_VIEW_SYSTEM_MENU_PASS
P06_JOURNAL_REOPEN_DEDUP_PASS
P06_JOURNAL_TWO_PROCESS_RACE_PASS
test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 141 filtered out; finished in 2.57s
~~~

两包均为独立标识的 arm64 临时 ad hoc 签名，codesign 深度严格校验通过。正式包锁定，未启动。离线树、otool 直接链接、包内容、构建日志和受测进程抽样中 Java 命中 0，动态依赖与离线树无 OpenUI。下列 nm / strings 按同一组交互入口和语音符号筛选。另执行脚本的完整正式包标记拦截。二进制摘要包含本次临时签名。核心摘要只取语音模块单测分界前的运行源码。正式归档逐文件比较，隔离侧差异为模块声明和既有升级测试接缝。

~~~text
6d8991e 43 []
9992965 47 ['src/lib.rs', 'src/render.rs', 'src/services.rs', 'src/supervisor.rs']
pinned voice core sha256 1f893adae50ba339021e16b720c71097b43c681a2137eceed68000b4f4efe3b6
offline trees [('desktop-view-test.tree', 655), ('desktop-view.tree', 620)]
Pawko.app
links 33 files 3
nm 0
strings 0
sha256 3cc13807d7bb47802cf5527d0374773fde8d8da5a2a11f9844450dc5351ce47a
PawkoTest.app
links 34 files 3
nm 168
strings 10
sha256 d6ce62cceea11cd7e699400682cf09e6de5efd37fcfa8c8b953373655354482e
warnings 0
exits Counter({'M03': 13, 'M02': 11})
pawko-p06-after-mute [1, 4] ['synthetic-clear', 'synthetic-guided', 'synthetic-guided'] ['old-play', 'new-play', 'fresh-play']
pawko-p06-before-mute [1, 3] ['synthetic-clear', 'synthetic-clear'] ['old-play', 'fresh-play']
pawko-p06-during-mute [1, 3] ['synthetic-clear', 'synthetic-clear'] ['old-play', 'fresh-play']
voice journals 15
848 ['<defunct>', 'Pawko', 'Python', 'ar', 'bash', 'build-script-bui', 'build-script-build', 'cargo', 'clang', 'find', 'git', 'grep', 'ld', 'libtool', 'ps', 'rustc', 'sh', 'sleep', 'strings', 'swift-driver', 'swift-frontend', 'xcrun']
~~~

包检查在本轮独立目录中执行。自有进程树采样间隔约 230 毫秒，可能漏掉短命子进程。

~~~sh
work=$(find "$base/runs" -type d -name PawkoTest.app -prune | sed 's@/PawkoTest.app$@@')
for app in "$work/Pawko.app" "$work/PawkoTest.app"; do
  codesign --verify --deep --strict "$app"
  exe="$app/Contents/MacOS/Pawko"
  otool -L "$exe"
  for tool in nm strings; do
    "$tool" "$exe" | grep -Ec 'pawko_nsh_test_interaction|interaction_fixture|voice_service|interactionControl|testInteraction|NATIVE_M04_|presentSyntheticVoice|resumeForTest' || true
  done
done
~~~

一次隔离回归从本机固定源 `9b9260c` 与本地 CLI 取 NSH，构建警告 0。两包各含 Info.plist、程序和签名资源。用 `ps` 按父 PID 递归取本次脚本的后代，所有主进程均由驱动 wait 回收。升级故障的哨兵只出现在注入阶段。复测结束后已移除本次私有构建、离线缓存副本和模拟安装目录，保留此处记录。

## 失败和未验

- 开发中首轮提取日志把新增的单测模块一起编入，报 E0583。首次继续后结束时重放旧恢复票，检查误期望 Stale，实际等待停止仍返回 Busy。另一次整套测试在构建途中修改了驱动，运行旧二进制遇到新增 replace-grant，返回 Invalid。已修正并用新目录重新构建。独立旧四项第一次外层再次套沙箱失败，使用脚本内置沙箱复跑。
- 程序操作真实 NSH、AppKit、Rust、检查点、日志和本地文件。设备、音频片段、停止回执、身份、权限与锚点均为合成或模拟。未验真人跨应用操作、系统授权、实际录音与扩音、后台音频释放与听感、真人转写、任务执行端暂停、外部插件、生产加载、崩溃恢复或双端。正式包只做离线构建、签名和静态核对。
