## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `d6cc48792b8482f3d794237e4457a94804caf2a3`（2026-12-30 20:26:13 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac LIVE-06　语音继续与相册暂停

本地代码 `a9bb60e`，基线 `64da040`。PRD v0.9 M04 的关页控制与任务继续、V04 的静音后恢复收音、D04 的相册执行端暂停和清单推进，在隔离 PawkoTest 中组合复测。首进程导出 **0**，新进程显式继续相册并重新确认后导出 **1**。

## 已有覆盖与失败对照

[同会话继续](MACOS_V09_M04_VOICE.md) 和 [P06](MACOS_V09_P06_INTERACTION.md) 保留待确认相册，旧轨迹第二张封面、零导出。本轮重跑。共用语音用例只比较清单步数，D04 旧场景的私有相册进度也不能证明 Mac 的 AlbumTask 会拒绝有效写入。

在隔离归档 `9992965` 的 shared/album/src/task.rs 单测内使用下列探针。先只放第一项，运行下文 cargo 命令并加过滤器 `mac_control_probe -- --nocapture`，观察 `MAC_D04 ready=Running write=Ready confirmed=true revision=4 choose=0`。再加入第二项，编译出现 E0433 缺 TaskControl 和 E0599 缺 control。两次使用临时副本。

```rust
    #[test]
    fn mac_control_probe() {
        use crate::scheduler::Candidate;
        let (mut album, policy, confirm, ctx) = fixture();
        let mut rr = crate::scheduler::built_in("round-robin", 1).unwrap();
        assert_eq!(rr.choose(&[Candidate{task:&album,priority:0}]),None);
        album.confirm(&policy,&confirm,1,3,&album.lease().token(),&ctx.access(),|_|Ok(())).unwrap();
        assert_eq!(rr.choose(&[Candidate{task:&album,priority:0}]),Some(0));
        println!("MAC_D04 ready={:?} write={:?} confirmed={} revision={} choose=0",album.snapshot().status,album.lease().write(),album.snapshot().confirmed,album.snapshot().revision);
    }
    fn mac_pause_contract(album:&mut AlbumTask, policy:&Policy, ctx:&Context) {
        let s=album.snapshot();
        let _=album.control(policy,&scope("task.pause"),s.term,s.revision,&album.lease().token(),
            crate::task::TaskControl::RequestPause,&ctx.access(),|_|Ok(()));
    }
```

隔离包在原 `9992965` 上从 `023bf6d` 逐字取 task.rs、checklist.rs，scheduler.rs 同版。P06 语音主体仍为 `34b46f6`。沿用 P09 的内置服务接入。正式包共享目录逐文件对比 `6d8991e` 全相同。见 [构建选择](../tools/build-nsh-macos.sh) 和 [执行端](../mac/nsh-host/album_control_fixture.rs)。

## 程序操作和实际回读

1. [AppKit 驱动](../mac/Main.swift) 程序按 B 第二张封面、A 菜单确认。任务已完成 2/2 个素材步骤且写入就绪，下一步可导出。共用调度器选中 0，先保留排队票。NSH 按「暂停相册」后显示暂停中，旧版本回执拒绝。关闭交互页并收起窗口，执行端另发确认才显示已暂停。三种命令逐项模拟授权 task.pause、task.pause.ack、task.resume，带当前任期、版本和返回票，逐次写完整加密检查点并回读。
2. 同进程从 A 静音，先回播报停止，再回收音停止，显式继续收音，送入新段，最后结束。每次调度对齐日志字节位置。两轮各有一次收音与播报，片段顺序仅 old、fresh。静音时零新片段，未发送半句的密文指纹和重开后的语音目录均一致。暂停中及已暂停共 9 次未选中，同时用当前票和当前版本直接调用 AlbumTask.execute，全部 Denied，真实写入宿主调用 0 次。确认后任务版本 7、锚点 6 一直保持到退出。
3. 同宿主每轮检查共用 scheduler 的相册候选，独立给共用 Checklist 一次 step 机会。清单从 0 到 7，七份独占新建并同步的文件逐项核对内容、编号、版本及完成状态，重开从末份回执恢复后再无下一步。两类任务由测试程序顺序交错驱动，清单没有参加相册候选排序。
4. 第二进程绑定原相册仍暂停，语音未自动重启。NSH「继续相册」才换票并重新入选。重启已失预览授权，重新进入待确认页核对第二张并经 A 再确认，旧排队票被拒，新票写一次，重复菜单确认被拒。独立授权 export.reconcile 回读同一输出及第二张封面，检查两张素材与无关任务文件。详见 [跨进程逐行断言](../test/mac-m03-restart.py)。

首进程与冷启动隔离日志分别在运行目录的 `voice-cross.log` 与 `voice-cold.log`。

## 运行记录

下表来自两份 NATIVE_M04_DISPATCH 日志。selected 为单个候选下标，横线表示未选中。bypassDenied 只统计首进程暂停窗口的直接执行探针，重开后的旧票另验。voice 日志长度取每次操作时的文件大小，冷启动列 0 表示未挂载语音记录器。

```csv
op,status,revision,head,selected,bypassDenied,writes,peer,voice,generation,journalBytes
tick,running,5,4,0,False,0,1,active,1,1031
pause,pause_pending,6,5,-,True,0,1,active,1,1031
tick,pause_pending,6,5,-,True,0,2,active,1,1031
ack,paused,7,6,-,True,0,2,active,1,1031
tick,paused,7,6,-,True,0,3,active,1,1031
tick,paused,7,6,-,True,0,4,stopping,1,1113
tick,paused,7,6,-,True,0,5,muted,1,1426
tick,paused,7,6,-,True,0,6,active,3,1666
tick,paused,7,6,-,True,0,7,active,3,2469
hold,paused,7,6,-,True,0,7,stopped,3,2864
restore,paused,8,7,-,False,0,7,-,-,0
resume,running,9,8,0,False,0,7,-,-,0
tick,running,9,8,0,False,0,7,-,-,0
review,review,11,10,-,False,0,7,-,-,0
dispatch,done,13,13,-,False,1,7,-,-,0
verify,done,13,13,-,False,1,7,-,-,0
```

**离线结果**　共用 `023bf6d` 的 171 项库测试全过，含 `d_scenarios::album_pause_fences_dispatch_until_executor_ack_and_user_resume`。隔离包 31 个应用进程均退出 0，M03 13 个，M02 驱动 13 个（含 P06、P07、P09 和本组合），服务 5 个（含 P01/P02 和 P10）。P10 故障子进程退出 73 为预期注入。旧 P06 独立宿主另过四项。四个不同隔离目录各一份 979 字节输出，M02、P07、P09、本组合各 1，原 P06 待确认组 0。

```text
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic
NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_M04_ALBUM_PASS same_process=1 hidden=1 peer=7 draft=unsent exports=0
NATIVE_M04_ALBUM_COLD_PASS paused=1 explicit=1 reconfirmed=1 stale=denied cover=2 writes=1
NATIVE_M04_ALBUM_DISK_PASS initial=1 blocked=9 peer=7 queued=denied resumed=explicit exports=1
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
P06_WAIT_AND_SEPARATE_STOP_RECEIPTS_PASS
P06_CLOSED_VIEW_SYSTEM_MENU_PASS
P06_JOURNAL_REOPEN_DEDUP_PASS
P06_JOURNAL_TWO_PROCESS_RACE_PASS
```

**签名与隔离**　两个 arm64 应用均通过 `codesign --verify --deep --strict`，签名为本机 ad hoc。正式包只构建核查。用 `otool -L`、包文件、构建日志、锁定离线依赖树与本轮进程树采样交叉核对，未见 JVM、JNI、Java 工具或 OpenUI 依赖。下列 nm 和 strings 为匹配语音、相册控制、测试入口标记的行数，正式包另过脚本全量标记拒绝检查。SHA-256 对应本轮文件，采样约每 210 毫秒一次。

```text
6d8991e sources 43 changed []
9992965 sources 47 changed ['src/lib.rs', 'src/render.rs', 'src/services.rs', 'src/supervisor.rs', 'src/task.rs']
src/task.rs 52f1e3e41bf5cf74b8753d747608632bfca03c920e3f18337c43089462896d86
src/checklist.rs d87ffd837ddfa8205ce22683985e0844fbb7c53f1ab7def73bf8ee9cda27e2be
voice core 1f893adae50ba339021e16b720c71097b43c681a2137eceed68000b4f4efe3b6
locked trees [('desktop-view-test.tree', 655), ('desktop-view.tree', 620)]
Pawko links 33 files 3 sha256 2cd6488e769151aad97e88a541c6cdc83456b468f5aa3584ff98e1ffa042c62f
Mach-O 64-bit executable arm64
nm 0
strings 0
PawkoTest links 34 files 3 sha256 d099dfd6b6cc5eb4e05ae586d9afe72157256869493320902220ce662781f654
Mach-O 64-bit executable arm64
nm 164
strings 18
build warnings 0
outputs [('live', 979), ('p09', 979), ('p07', 979), ('m02-approval', 979)]
tasks Counter({'M03': 13, 'M02': 13, 'SERVICES': 5})
p06 sections 15
dispatch rows 16
1059 ['<defunct>', 'Pawko', 'Python', 'bash', 'build-script-bui', 'build-script-build', 'cargo', 'clang', 'codesign', 'cp', 'find', 'grep', 'ld', 'nsh', 'ps', 'rustc', 'sh', 'sleep', 'strings', 'swift-driver', 'swift-frontend', 'tr']
```

**模拟及未验**　合成音频、两路执行回执、清单素材、用户身份、范围授权与锚点均由隔离输入提供。实际执行了应用内程序按键、Rust 状态转换、文件写入及回读。未验真人口令、物理收播与释放、系统授权、切至其他应用、并行线程竞争、Android 双端、正式加载和签发。M05 指定访谈仍缺完整场景。

**失败与修正**　首次离线缓存副本缺 skrifa 0.50.0，改用本机已有完整缓存副本。开发中发现 Rust 缺写入 trait 导入、NSH 暂停控件等待超时、重开预览时提前执行以及旧测试没有步骤回执，分别修正导入、主队列视图绑定、确认与执行分开及回执断言。最终全量运行无失败，旧版契约探针保留预期失败。

## 离线复测

沿用 [P06 离线环境](MACOS_V09_P06_INTERACTION.md#离线复测) 的固定 NSH 0.11.1、本地工具链 Rust 1.98.1、独立离线 Cargo 缓存副本和图形会话。先设置绝对路径 NSH_SOURCE、NSH_BIN、RUST_TOOLCHAIN_BIN、CARGO_HOME。以下在仓库根执行，脚本生成独立目录，保留每行调度、进程和构建日志。

```sh
set -eu
umask 077
base=$(mktemp -d /private/tmp/pawko-m04task.XXXXXXXX)
mkdir "$base/home"
export HOME="$base/home" PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin"
export PAWKO_NATIVE_BUILD_ROOT="$base/runs" PAWKO_NATIVE_TEST_BUILD=1 PAWKO_TEST_ENTRIES=1 PAWKO_SKIP_PANEL=1
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6
sh tools/test-mac-native.sh >"$base/native.log" 2>&1
git archive 023bf6d shared/album | tar -xf - -C "$base"
profile='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javaw|javac|jar|jarsigner|jpackage|jlink|javadoc|jmod|gradle|gradlew|kotlinc|kotlin|jvm)$"))'
/usr/bin/sandbox-exec -p "$profile" cargo test --offline --locked --manifest-path "$base/shared/album/Cargo.toml" --features experimental-native-vault --lib
```

独立旧 P06 四项沿用 [上轮副本操作](MACOS_V09_M04_VOICE.md#离线复测)，使用 `64da040` 的交互目录，保持旧版 `84db04e` 归档，禁止抢前台。应用与测试目录均为本轮私有副本，复测后仅清理新建目录。
