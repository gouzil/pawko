## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `92260bc1e4d9ef40929a913b31eefface0a0a8c1`（2026-12-31 01:04:46 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：新增整份记录（`92260bc`）：M06 伴随侧栏回到原对话的后台隔离复测，并保留未实测的屏幕授权、Spaces 与系统采集条件。

# M06 伴随侧栏回到原对话 · Mac 后台隔离复测

**部分通过。** 基线 `81f171b`，隔离验证 `15a398d`。本轮新增程序断言和记录，沿用宿主、NSH、Rust 及原合成会话。正式构建的会话与语音仍锁定。

## PRD 与基线

事项 77 e1279 附件 `Pawko-PRD-v0.9.md` SHA-256 `6ac6068f2ed397ec7d3380b39c88229fb2863ce333cd1a1947991af6a9c4ff8b`。第 20 章第 605 行 M06 原文如下。

> 关闭屏幕授权，打开 C，与另一应用并排，切换桌面或全屏再返回。未采集其他应用内容。语音状态可查，能回到原会话。记录焦点、遮挡和多桌面差异，不自动扩大权限

第 592 行要求收起后留下未发文字，窗口并排时不授予读取备忘录、屏幕或控制键鼠权限。第 596 行要求原生、模拟和双端真机证据分记。第 205 行 LIVE-06 解释了收起时的语音状态。

| 原文项目 | 截至基线的证据 | 本次复测 |
|---|---|---|
| 打开 C，收起后回原对话 | [R 三入口](MACOS_V09_NATIVE_TASK_VIEW.md) 有 A 开 C 和 C 按钮返 B。[M03](MACOS_V09_M03_RESTART.md) 有主子会话及独立草稿。 | 同一次合成语音开关 C 后点「打开主窗口」，再按 B「主对话」核实原会话。未发文字一致，历史为空。 |
| 语音状态可查 | [M04](MACOS_V09_M04_VOICE.md) 已验静音与显式继续。[M05](MACOS_V09_M05_EXECUTOR.md) 已读三入口执行状态。 | 在 C 展开、收起、重开与返回 B 的过程中，A 菜单标题和 C 文本逐次对照 Rust 状态，包括静音后重开。 |
| 关闭屏幕授权，未采集其他应用内容，不自动扩大权限 | R 只操作自有视图。 | 检查两包编译入口、产物和导入符号。未操作 TCC，屏幕授权初值及权限变化未验。 |
| 与另一应用并排，切桌面或全屏再返回，记录焦点、遮挡、多桌面差异 | 原 R 有收放路径，缺窗口读数。 | 仅记录本应用后台 B/C 的焦点、遮挡及活动空间标志。外部场景未验。 |

基线新根全量回归退出 0，`M02 voice-switch pid 22309 exit 0`，已有 `NATIVE_M04_DRAFT_PASS`。按新检查读旧日志，`NATIVE_M06_WINDOW` 和 `NATIVE_M06_PASS` 均为 0 条。缺的是同一轮记录。未复现需要改变正式功能的错误。调试时首次把 Python 控制器也放入构建沙箱，子进程检查 `/bin/ps` 遭拒，退出 1。恢复原脚本的沙箱边界，控制器在外部，构建和受测应用仍在沙箱内。

## 操作和实测

- **程序触发**　[Main.swift](../mac/Main.swift) 的 `testInteraction` 复用 P06 切换页的真实 NSH 按钮，通过应用内 `accessibilityPerformPress` 切换。模拟收、播回执到齐后关闭 B。从 A 的 NSMenu 程序打开 C，通过真实 NSWindow 的关闭动作收起，重开同一实例，触发 C 的 NSButton 返回 B。再程序点 B 导航的主对话，等真实 NSH 视图与输入框都挂在 B，且出现「会话 主对话」控件。这里显式选了主对话，未验自动导航。另在静音后收起并复开 C，再显式继续。
- **实测**　[Companion.swift](../mac/Companion.swift) 只在测试编译条件中提供自有窗口与语音字段挂载读数。先读 A/C，再独立请求 `voice:status`，避免用刷新后的标签掩盖旧值。八次核对同一主对话代次、两端合成草稿、空历史和同一 C。返回 B 后另从 Rust 回查。原 M04 日志和重开核实无重播或误交。程序只读取自己的控件，未取用户屏幕或其他应用窗口列表。
- **模拟**　Rust 语音运行时收到合成片段、模拟授权和停止回执。使用测试口令、合成草稿和独立加密目录，未开物理收播。A 是菜单项文字，C 是 AppKit 字段，B 的会话视图是 NSH。未要求真人点按或系统辅助功能授权。
- **窗口读数**　`B/C` 取 isVisible，`exposed` 取 occlusionState 的 visible 位，`space` 取 isOnActiveSpace。八次应用未激活，自有 B、C 都非键窗。最终轮两窗 exposed 均为 false。较早的增量试跑中，刚关闭 C 时仍读到 exposed=true。读数采自操作节点，窗口排序与合成器通知可能不同步，无法判断具体遮挡来源或可见像素。未取前台应用名称、屏幕图像或键盘事件。

本次最终构建的 `voice-switch.log` 摘录如下。后台可读取控件，真人可见性待验。

```text
NATIVE_M06_WINDOW open active=0 key=none B=false C=true B_exposed=false C_exposed=false B_space=true C_space=true voice=synthetic-guided 已生效
NATIVE_M06_WINDOW hidden active=0 key=none B=false C=false B_exposed=false C_exposed=false B_space=true C_space=true voice=synthetic-guided 已生效
NATIVE_M06_WINDOW reopen active=0 key=none B=false C=true B_exposed=false C_exposed=false B_space=true C_space=true voice=synthetic-guided 已生效
NATIVE_M06_WINDOW both active=0 key=none B=true C=true B_exposed=false C_exposed=false B_space=true C_space=true voice=synthetic-guided 已生效
NATIVE_M06_WINDOW returned active=0 key=none B=true C=false B_exposed=false C_exposed=false B_space=true C_space=true voice=synthetic-guided 已生效
NATIVE_M06_WINDOW muted active=0 key=none B=false C=true B_exposed=false C_exposed=false B_space=true C_space=true voice=语音已静音
NATIVE_M06_WINDOW muted-hidden active=0 key=none B=false C=false B_exposed=false C_exposed=false B_space=true C_space=true voice=语音已静音
NATIVE_M06_WINDOW muted-back active=0 key=none B=false C=true B_exposed=false C_exposed=false B_space=true C_space=true voice=语音已静音
NATIVE_M06_PASS chat=main draft=preserved sent=0 active=guided muted=retained
```

## 离线复跑与回归

用 [已有缓存准备](MACOS_V09_M05_INTERVIEW.md#离线复测) 的 NSH 0.11.1 `9b9260c`、Rust 1.98.1 及锁定缓存的临时副本。设置以下四个绝对路径变量，需有可后台运行的 Mac 图形会话。控制器要求本轮 M06 标记恰好一次。完整复跑同时包含 M05。

```sh
set -eu
umask 077
base=$(mktemp -d /private/tmp/pawko-m06.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH="$RUST_TOOLCHAIN_BIN:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$base/home" \
  PAWKO_NATIVE_TEST_BUILD=1 CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 \
  sh tools/test-mac-native.sh > "$base/native.log" 2>&1
grep '^NATIVE_M06_' "$base/native.log"
```

```text
NATIVE_M03_PASS: NSH split and switch, B/C drafts, transcript origin, stale events refused
NATIVE_M03_REOPEN_PASS: original references, B/C drafts, main-only synthetic transcript, old tickets rejected
NATIVE_ENTRIES_PASS: NSH select, hide B, A summary, reopen C, C to B, invalidate hidden B
NATIVE_PANEL_SKIPPED: no system picker requested
NATIVE_M04_DISK_PASS same_runtime=3 cancelled=4 fresh_capture=3 fresh_playback=3 exports=0
NATIVE_P06_DISK_PASS pending=1 cover=2 claims=10 replay_segments=0 exports=0
NATIVE_M05_CHILD_PASS parent=54476 child=54505 accepted=2 executor_denied=1 host_denied=1 exit=0
NATIVE_M05_DISK_PASS segments=2 late_denied=1 offline_bytes=56 outputs=1
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
```

本机本轮 00:48:35–00:53:04（+08:00），269 秒，退出 0。独立 HOME 与空目标，Cargo 离线锁定，沙箱禁止外部 IP 和 Java 工具，面板跳过。M03、相册及服务驱动的 32 个主进程全部退出 0。M05 另起一个同包执行子进程，P10 的 73 是预期注入。约 220 ms 一次的构建树采样覆盖 31 个测试包 PID，短进程可能漏采。控制器另核对被测子树，未见 JVM 工具。正式包仅审计，未启动。两包 codesign 读取的 entitlements 为空。两包仅有 Info.plist、签名资源与主程序，本机临时签名通过 `codesign --verify --deep --strict`。依赖树和链接未见 Java、JNI、OpenUI。测试标记检查包含 M06，构建脚本同时拦截既有测试入口。

```text
run test.xns2iFxs run.7Mmf3ngs
M03 13 Counter({'0': 13})
M02 14 Counter({'0': 14})
SERVICES 5 Counter({'0': 5})
voice-switch M02 voice-switch pid 53923 exit 0
transitions 8
build warnings 0
desktop-view-test.tree 655 0
desktop-view.tree 620 0
Pawko local.pawko.native.Pawko.run7Mmf3ngs e53c02f7600015a899ee47fef170ceab5b2b16332fb1eed5f53ee8815a075154
Mach-O 64-bit executable arm64
files ['Contents/Info.plist', 'Contents/MacOS/Pawko', 'Contents/_CodeSignature/CodeResources']
['Signature=adhoc', 'TeamIdentifier=not set']
links 33 unexpected []
nm screen/input [] M06 0 M05 0
strings screen/input [] M06 0 M05 0
test-symbols 0
PawkoTest local.pawko.native.PawkoTest.run7Mmf3ngs ee536a8be89867fdc9ee43040d4d345e4fb7a574fd1e2f6add513c75777c5839
Mach-O 64-bit executable arm64
files ['Contents/Info.plist', 'Contents/MacOS/Pawko', 'Contents/_CodeSignature/CodeResources']
['Signature=adhoc', 'TeamIdentifier=not set']
links 34 unexpected []
nm screen/input [] M06 0 M05 0
strings screen/input [] M06 2 M05 10
test-symbols 21
app PIDs sampled 31
formal samples 0
live after 0
voice-switch log sha256 51dd4b34054ea0280782ba9e112ceab9ba6f2164919e4e8e3878f8f4f3693c02
```

审计可在清除构建根之前执行。树文件由同一脚本生成。基线与新包共用上级目录时，旧 find 命令会拼接两条路径，已改为按本次日志定位并重验。下面的 test-symbols 统计使用 nm，M06/M05 计数使用 strings。正式包的测试符号和标记均须零命中。

```sh
work=$(sed -n 's@^Native test app: \(.*\)/PawkoTest.app$@\1@p' "$base/native.log")
test -d "$work/PawkoTest.app"
wc -l "$(dirname "$work")"/*.tree
for app in "$work/Pawko.app" "$work/PawkoTest.app"; do
  codesign --verify --deep --strict "$app"
  bin="$app/Contents/MacOS/Pawko"
  shasum -a 256 "$bin"
  otool -L "$bin"
  nm "$bin" | grep -Ec 'testWindow|hasVoiceLabelForTest|testInteraction|observeSide|pawko_m05_executor' || true
  strings "$bin" | grep -Ec 'NATIVE_M06_' || true
  for cmd in 'nm -u' strings; do
    $cmd "$bin" | grep -E 'CGWindowListCreateImage|CGWindowListCopyWindowInfo|SCShareableContent|ScreenCaptureKit|CGPreflightScreenCaptureAccess|CGRequestScreenCaptureAccess|CGDisplayStream|SCContentSharingPicker|CGDisplayCreateImage|AXUIElementCreateSystemWide|CGEventPost|CGEventTapCreate|AVCaptureScreenInput' || true
  done
done
```

[构建文件](../tools/build-mac-native.sh) 只链接 Main、Companion、NativeAlbum、NativeEntrypoint 和指定静态库，独立的 WindowGrant 工具没有编入两包。两包均未见上述屏幕或输入调用标记。检查覆盖直接导入与可见字符串，动态路径和系统层采集行为没有独立审计。

## 尚缺条件

M06 仍为部分。需要独立可控的图形登录会话和授权核对条件，在关闭屏幕授权的前提下由真人用合成备忘录并排操作，切换桌面或全屏再返回，记录焦点、遮挡、语音和原会话，并独立核对跨应用读取和权限变化。真实语音、模型和第 20 章相册、访谈、配对端地图同场仍缺相应设备与授权。本轮没有操作用户桌面、外部应用、Android 或原播报，未测试正式解锁。已保留上列脱敏读数与产物摘要，本轮自建构建根、缓存副本、合成簿与临时日志在取证后清理，固定输入保留。
