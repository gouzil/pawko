## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `3fbbec55303318b31ecd2a93549e7ed8bc6c369a`（2026-12-31 02:32:33 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：新增整份记录（`3fbbec5`）：P04 写后丢失回执时由本机替换相册调度、重连核对与重开回读的隔离证据。

# Mac P04 · 回执未知时由本机替换相册调度

事项 77 e1279，第 22 章 P04，事项 96。Mac `9ef3b29` → `01d47c4`。**隔离包三轮通过，每轮一份导出。** 原生窗口 B 选第二张，A 明确批准后写入并读回。Mac 丢弃成功回执，在同一进程、同一任务内换调度。断线查询失败仍待核对，重连匹配后才展示原件。再启动回读同一结果。每轮独立私有数据根，以下主记录取完整回归一次。

## 条件和基线

归档 `Pawko-PRD-v0.9.md` SHA-256 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。第 768 行原文

> | P04 | 替换调度插件，让旧执行端迟到回执，再断线重连 | 只有一个可写执行端。回执未知先核对，重启后也不重复写入 |

按第 761 行先用内置实现与测试数据。第 740–744 行要求换手前说明影响，旧回调失效，未知先核对。既有三条路径各自覆盖了一部分。

- [独立相册宿主](../test/mac-album-task/host.rs#L115) `ac09ea9` 在确认**前**换成优先级，写后退出再恢复沿用已选实现。[P03](MACOS_V09_P03_AGENT_EXECUTOR.md) 切 Agent 时相册仍待确认，访谈子进程持续运行。
- [P09](MACOS_V09_P09_ALBUM_UPGRADE.md) 在本机执行升级回退、写后丢回执与恢复，变化的是导出实现。
- [旧轮双窗](MACOS_V09_NATIVE_TASK_VIEW.md#相册与双窗口联测) Android `af6b25a` 配 Mac `714a4bd`，由模拟器端发起切换后重开，Mac 接收 109 字节查询、核对并回读。该记录保留为接收端证据。

基线完整离线套件退出 0。给原签名隔离包单独送入新增控制阶段，首次失败如下。缺口位于 Mac 隔离入口。复用 [预检菜单](../mac/Main.swift)、[相册执行和回读](../mac/nsh-host/album_entries_fixture.rs)、[切换和回调](../mac/nsh-host/album_control_fixture.rs)、[原 P09 核对路径](../mac/nsh-host/upgrade_fixture.rs)。正式开关与共享源码无改动。旧轮双窗只读参考，本轮全量复跑 P03、P09。

```text
M02 scheduler-switch pid 83334 exit 1
NATIVE_TEST_FAILED: M02 mode
Native test failed: scheduler-switch
```

接线过程中首次离线重开报 `initial task identities`，两个运行中任务须按封面和不同 ID 区分。首次核对匹配后报 `album fixture step 0`，回读前须收回写权。驱动初版 `P04 missing control or repeated callback` 源于预期标记与实际菜单不同，现按原始事件次序检查。最终冷构建及两次定向复跑无遗留失败。

## 程序操作与检查点

B 的 NSH 实控件、A 的 AppKit 菜单均由测试程序在后台触发。确认前选第二张并核对草稿、进度、封面和待确认。确认后对本轮唯一候选调用两种共享内置调度的 `choose`。轮询返回索引 0，驱动沿现有确认路径调用 `AlbumTask::execute`，真实 `NativeAlbumHost` 写入并读回。保留本次操作号和真实摘要至私有迟到通道，向上层返回未知。旧菜单项、重复点击均无法再写。测量的是单任务可派性和写入围栏，未比较多任务排序。菜单项由隔离驱动临时插入，执行前后均核实应用未激活。

回执未知后，原写会话被阻断。从私有库还原已提交操作，先 `rebind_view`，在同一次 Mac 菜单操作内再调用 `switch_scheduler`。两步均持久保存。第 6→7 步视图相同，Agent 代次保持 2，调度代次 2→3，实际调度由轮询 v1 变优先级 v1。第 5→6、7→8、8→9 和 10→11 的代次变化来自重绑视图。日志中 — 为未选中，0 为候选数组首项。表中 unix_ms 为本机记录，顺序由检查点和进程退出约束。

```text
head | revision | unix_ms | view | scheduler | Agent | scheduler_epoch | operation | rr | priority
4 | 5 | 1798654930564 | view-first | round-robin | 1 | 1 | ready | 0 | —
5 | 5 | 1798654930625 | view-first | round-robin | 1 | 1 | submitted | — | —
6 | 6 | 1798654930664 | mac-handoff | round-robin | 2 | 2 | submitted | — | —
7 | 7 | 1798654930701 | mac-handoff | priority | 2 | 3 | submitted | — | —
8 | 8 | 1798654930971 | offline-check | priority | 3 | 4 | submitted | — | —
9 | 9 | 1798654931378 | query-only | priority | 4 | 5 | submitted | — | —
10 | 10 | 1798654931418 | query-only | priority | 4 | 5 | verified | — | —
10 | 10 | 1798654931424 | query-only | priority | 4 | 5 | verified | — | —
10 | 10 | 1798654932425 | query-only | priority | 4 | 5 | verified | — | —
11 | 11 | 1798654932470 | receipt-readback | priority | 5 | 6 | verified | — | —
```

- 任务 `01234567-89ab-cdef-0123-456789abcdef`，执行设备 `fixture-device`，任期 1，Agent `original-first`。相册进度 2/2，计划 [0,1]，第二张封面，私有草稿、预览绑定及已确认状态保持。另一任务检查点 2 和文件不变。原操作 `fixture-menu-export` 的提交代次始终 1/1。检查点 4 对应确认后的内存 revision 5，5 才持久记录已提交。
- 撤下素材读取后，换手前后逐票检查原任务选封面、确认、写出和重绑四项授权。换手无新增读取、查询、联网或其他任务写权。恢复核对另给限本任务的模拟授权，匹配后撤写，再按独立回读授权打开结果。
- 对持久化租约的副本，以真实操作和摘要传入原写者回执两次、重绑旧票一次，均返回过期。原票、重绑票、当前票对已提交操作均拒绝派发。检查点仍为 7，无回执。迟到和重复由程序调用共享租约接口，未启动第二个远端写者。
- 冷开 8 对输出禁读，实际核对 1 次失败，仍为 submitted，B 显示第二张且无确认入口。再开 9 先拒绝 execute，核对 1 次匹配，10 才 verified。重复核对零新增查询，重复回执返回已完成。三次冷开均禁止写导出文件。查询轮及复审轮各回读一次原件，核实 HTML 两张各出现一次且第二张在前。最后仅看元数据，沙箱禁读正文、禁写任务，检查点停在 11。
- **每轮累计** 写及内部回读 1 次，回执未知后核对 2 次（失败 1、匹配 1），重派 0，补写 0。首次授权交付 1 次，另一个进程复审 1 次。会话检查点会变，磁盘上唯一的 out 文件从换手结束至各次冷开，逐次比较设备号、inode、权限、长度、mtime、ctime 和全文密文字节。摘要字段为宿主返回的结果摘要，磁盘 SHA-256 对应密文。

## 原始标记与产物

```text
M02 scheduler-switch pid 29504 exit 0
NATIVE_P04_WRITER head=5 digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 write_readback=1 ack=dropped
NATIVE_P04_MENU cover=2 explicit=1 receipt=unknown retired=denied repeat=denied writes=1
NATIVE_P04_CHOICE 调度 轮询 1 → 优先级 1 · 当前相册 · 本机 · 无新增权限 · 先核对
NATIVE_P04_HANDOFF head=5->6->7 rebind=1 switch=1 late=3 dispatch=0 grants=4 source=0 lookup=0 writes=1
NATIVE_M02_PASS P04-pending checkpoints=7 other=2 writes=1
NATIVE_P04_TIME scheduler-switch unix_ms 1798654930717
M02 scheduler-offline pid 29622 exit 0
NATIVE_P04_CHECK matched=false reads=1 writes=0
NATIVE_P04_OFFLINE head=8 checks=1 matches=0 writes=0 receipt=none
NATIVE_P04_PENDING cover=2 receipt=none approval=none
NATIVE_M02_PASS P04-unknown checkpoints=8 other=2 writes=0
NATIVE_P04_TIME scheduler-offline unix_ms 1798654931130
M02 scheduler-query pid 29630 exit 0
NATIVE_P04_CHECK matched=true reads=1 writes=0
NATIVE_P04_MATCH head=10 checks=1 matches=1 duplicate=denied writes=0
NATIVE_P04_AUDIT head=10 writes=0 approval=0 source=0
NATIVE_P04_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947 deliveries=1 cover=2
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=10 other=2 writes=0
NATIVE_P04_TIME scheduler-query unix_ms 1798654932211
M02 scheduler-audit pid 29652 exit 0
NATIVE_P04_AUDIT head=11 writes=0 approval=0 source=0
NATIVE_P04_RESULT digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 bytes=947 deliveries=1 cover=2
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=11 other=2 writes=0
NATIVE_P04_TIME scheduler-audit unix_ms 1798654933285
M02 verify pid 29683 exit 0
NATIVE_M02_PASS metadata-only-reopen checkpoints=11 other=2 writes=0
NATIVE_P04_DISK_PASS outputs=1 same_inode_mtime_bytes=1 size=979 inode=349203242 mtime_ns=1798654930609474222 ctime_ns=1798654930609474222 mode=600 sha256=d97616cf5c669023061b04d25070ca1c57090d43188586dcd87650c7305d7fe9 elapsed_ms=4847
```

两次同包新根复测，以下依次为五个进程和首写、磁盘记录。

```text
run 1
M02 scheduler-switch pid 31152 exit 0
NATIVE_P04_WRITER head=5 digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 write_readback=1 ack=dropped
M02 scheduler-offline pid 31308 exit 0
M02 scheduler-query pid 31331 exit 0
M02 scheduler-audit pid 31385 exit 0
M02 verify pid 31433 exit 0
NATIVE_P04_DISK_PASS outputs=1 same_inode_mtime_bytes=1 size=979 inode=349204212 mtime_ns=1798654983167534905 ctime_ns=1798654983167534905 mode=600 sha256=a9b084677d0cf45aa2431b26d966ed0ff2977def3bfa6aed04a1f450e28fc17a elapsed_ms=4949
run 2
M02 scheduler-switch pid 31448 exit 0
NATIVE_P04_WRITER head=5 digest=9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20 write_readback=1 ack=dropped
M02 scheduler-offline pid 31483 exit 0
M02 scheduler-query pid 31491 exit 0
M02 scheduler-audit pid 31531 exit 0
M02 verify pid 31545 exit 0
NATIVE_P04_DISK_PASS outputs=1 same_inode_mtime_bytes=1 size=979 inode=349204399 mtime_ns=1798654988180874870 ctime_ns=1798654988180874870 mode=600 sha256=73a442b9cbed05b19cabec183f923a2969d4c94d08da955250893075b4da8d49 elapsed_ms=4950
```

## 离线回归及隔离

本次复用原隔离包固定输入。services 沿用 P09 私有副本移除三处测试门，保留单测模块边界。`tools/build-nsh-macos.sh` 的私有归档固定相册 `9992965`，覆盖任务 `023bf6d`。task、scheduler、handoff、vault 的构建输入均与对应 Git 对象逐字节一致。正式归档仍为 `6d8991e`。

全量 40 个主应用进程均退出 0（M03 13、M02 22、服务 5），其中 P04 占 5 个。P10 两次故障注入子进程退出 73 符合预期。全套独立场景共 7 份导出，P04 目录仅 1 份。P03 子进程、M05、M06、P09 单列复测。

```text
NATIVE_M06_PASS chat=main draft=preserved sent=0 active=guided muted=retained
NATIVE_P03_DISK_PASS events=3 cover=2 outputs=1 same_inode_time_bytes=1 bytes=979
NATIVE_M05_CHILD_PASS parent=29740 child=29768 accepted=2 executor_denied=1 host_denied=1 exit=0
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_P09_DISK_PASS blocked=0 rollback=1 query=0 outputs=1 same_inode_time_bytes=1 cover=2
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
```

`Pawko.app` 在前，`PawkoTest.app` 在后。两包均 arm64 临时签名，各三文件。双包逐个核对依赖与符号，正式包通过脚本全量隔离检查。额外扫描 libjvm、libjava、libjli、JavaVM.framework、OpenUI、gradlew、jpackage、JNI_CreateJavaVM 均零命中。进程采样范围为本轮私有构建子树，采样外有脚本执行限制及包依赖检查。脚本禁止远程 IP 和 Java 工具，独立 HOME，跳过系统面板。下列为本轮核验摘录。

```text
work test.lsJsHTFJ run.FhGhtLRv
start 2026-12-31T02:18:19.805+08:00
finish 2026-12-31T02:22:31.515+08:00 251.71 0 Counter({'rustc': 3223, 'sh': 1912, 'cargo': 929, 'Python': 435, 'Pawko': 435, 'clang': 194, 'ps': 171, 'build-script-build': 97, 'swift-driver': 42, 'swift-frontend': 37, 'sleep': 20, 'ld': 19, 'build-script-bui': 8, '<defunct>': 8, 'strings': 5, 'grep': 5, 'nsh': 3, 'xcrun': 3, 'codesign': 3, 'cp': 2, 'bash': 1})
links and Rust trees [('desktop-view-test.tree', 655), ('desktop-view.tree', 620)]
sampled 42 42 formal 0
remaining 0
warnings 0
scheduler-switch.log sha256 8103f08787546af10f4a7e1963843d3cde1a143b98b5b8dabb0f4eb6a708e444
scheduler-offline.log sha256 a2afaeeae25d048f985a0bc5fa056b54aa75051c97a04c6faaca892f18849584
scheduler-query.log sha256 6c124ec20ad08b08ec2b01c92253f2c7663938c96fee4cd596f134c41f8fa4ba
scheduler-audit.log sha256 30fdf973f96b313b13c69a66c80447b278a32cb7e4d34bec7bc15954feff05ee
M03 13 Counter({'0': 13})
M02 22 Counter({'0': 22})
SERVICES 5 Counter({'0': 5})
M02 scheduler-switch pid 29504 exit 0 sample True
M02 scheduler-offline pid 29622 exit 0 sample True
M02 scheduler-query pid 29630 exit 0 sample True
M02 scheduler-audit pid 29652 exit 0 sample True
task 023bf6d 52f1e3e41bf5cf74b8753d747608632bfca03c920e3f18337c43089462896d86
vault 9992965 269807b26872060407492d22dcce0020b8d2acc67f1c76c699bbef5dc4e6c887
scheduler 9992965 17a2193f1a7b07c31f608ac88b3bc5dc96a7cff6950fcb3e2d99937779b27f23
handoff 9992965 ed7b1455bad903274a04c71ea84266474d77f708914379a6f9859605a34e0a92
services 9992965 8d40835edadfba4fa65f1c27c2f480f3d9c1a00866cb3972089b6595d0185428
fixture sources match current workspace
id local.pawko.native.Pawko.runFhGhtLRv
Mach-O 64-bit executable arm64 sha256 6d113c0a766cc549314b1def82b0b3599c8ceda3d32190e472573cf6f0962bcb
deep/strict OK files=3 ['Signature=adhoc']
links 33
strings P04 0
P03/P04/M05/M06 [0, 0, 0, 0]
nm P04 0
id local.pawko.native.PawkoTest.runFhGhtLRv
Mach-O 64-bit executable arm64 sha256 ff425ba4d47c251bbc01ba57275613ea282158ca35d8b71fe30586bdadba9b8a
deep/strict OK files=3 ['Signature=adhoc']
links 34
strings P04 20
P03/P04/M05/M06 [6, 11, 10, 2]
nm P04 9
p04/m02-01234567-89ab-cdef-0123-456789abcdef/body/out_01234567-89ab-cdef-0123-456789abcdef size 979 st_ino 349203242
file metadata 16777234 1798654930609474222 1798654930609474222 0o600
suite disk outputs 7
```

## 离线复跑

原 Mac 仓库根，独立后台图形会话。按 [缓存准备](MACOS_V09_M05_EXECUTOR.md#复跑入口与联测对时) 预置 NSH 0.11.1 `9b9260c` 源码私有副本与已核 CLI，Rust 1.98.1 arm64 和只含锁定输入的独立离线缓存副本。以下路径变量使用绝对路径。脚本会执行签名、依赖树、进程、存储及正式包测试字符串检查。

```sh
set -eu
umask 077
base=$(mktemp -d /private/tmp/pawko-p04.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" \
  PAWKO_NATIVE_TEST_BUILD=1 CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6 \
  PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh > "$base/native.log" 2>&1
work=$(sed -n 's@^Native test app: \(.*\)/PawkoTest.app$@\1@p' "$base/native.log")
test -d "$work/PawkoTest.app"
grep -E '^NATIVE_P04_|^M02 scheduler-|^NATIVE_M05_CHILD_PASS|^NATIVE_M06_PASS' "$base/native.log"
```

同包定向复跑，每次新建私有目录。仅跑 P04 可将 `PAWKO_P04_ONLY=1` 加入上一条 env 命令。完整命令保留 P03、M05 和 M06。

```sh
profile=$(sed -n "s/^profile='\(.*\)'$/\1/p" tools/test-mac-native.sh)
app="$work/PawkoTest.app/Contents/MacOS/Pawko"
codesign --verify --deep --strict "$work/PawkoTest.app"
out=$(mktemp -d "$base/single.XXXXXXXX")
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" PAWKO_P04_ONLY=1 /usr/bin/python3 test/mac-m03-restart.py "$app" "$out" "$profile" > "$out/test.log" 2>&1
grep -E 'NATIVE_P04_|M02 scheduler-' "$out/test.log"
```

在单项的 `$out` 查看 `scheduler-switch.log`、`scheduler-offline.log`、`scheduler-query.log`、`scheduler-audit.log`。如需复跑 P03，另建空目录并将单项变量换成 `PAWKO_P03_ONLY=1`。核对方法如下。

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
    "$tool" "$bin" | grep -Ec 'NATIVE_P04_|scheduler-(switch|query|handoff|offline|audit)|p04-late|scheduler_(handoff|selected|state)|p04-result' || true
  done
done
```

## 模拟与未验

实测本机签名隔离进程、AppKit 和 NSH 动作、共享 Rust 调度选择与换手、持久检查点、真实受保护文件写出与回读。两幅 PNG、策略授权、锚点、回执通道均为测试输入，断线通过沙箱拒读原结果模拟。未验真人点按、真实相册与系统授权、物理断网、跨设备多写者竞争、第三方调度生命周期和正式入口。外部暂停组合及 Android M05 同场另计。临时包、合成库和本轮缓存副本已清理，固定输入、原离线缓存及先前改动保留。
