## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `1c3b2821b520a88b84d6cbbb3ec6b627a32d372a`（2026-12-31 15:04:11 +0800，该文件最后一次改动）。
- 文档日期：2026-12-31。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。
- 28f824f 之后有更新：更新 M05、M06、P03、P04、P07 的验收表格行与索引链接（`81f171b`、`92260bc`、`9ef3b29`、`3fbbec5`、`1c3b282`）。

# Mac v0.9 三入口验收与只读任务索引

## 第 20 章 M01–M06 验收索引 · 事项 96

**判定**　当前三入口可在隔离应用从可信只读发现清单列出多个任务，逐任务绑定只读元数据并读取原子快照，完成收起重开、同一相册跨入口确认和文字对话；隔离测试包另展示共用核心的可信服务清单与受监管观测状态，并验证内置服务故障隔离、恢复门禁与旧票据拒绝。完整桌面场景仍缺可信平台会话、正式导出和语音接线。PRD v0.9 第 20 章要求 Mac 并行相册与访谈、已配对 Android 下载地图、经授权开启语音。下表每项都缺这套完整环境。第 10、18、19、22 章相关 Mac 证据见表后。原 [50 项](MACOS_V07_ACCEPTANCE.md) 和第 13–16 章发布要求继续保留。

正式配置 `Pawko.app` 本次仅构建、检查签名和产物，未启动或安装。Swift/AppKit 承载 B 主窗、A 状态栏和 C 伴随窗，NSH 承担内置任务、相册、会话页面，Rust 核权。正式 [摘要源与发现源](../mac/nsh-host/desktop_view.rs) 均返回锁定，[对话桥](../mac/nsh-host/desktop_chat.rs) 拒绝读写。下表「实窗」指同源 `PawkoTest.app` 的应用内驱动程序操作 AppKit 与 NSH，使用合成输入、模拟授权和独立存储。另建的相册、交互和接收窗口分别注明。

| 场景与逐项结论 | 正式路径与最小缺口 | 本机证据与复测入口 |
|---|---|---|
| **M01 部分**　默认 B 三栏、首页无常驻输入或发送、C 按需开。隔离包从只读发现清单列出进行中、待确认及增删任务，可逐个选择，切换时详情和菜单跟随；删当前选中项、增删、撤权或读中变化时快照一致。 | 正式包缺可信解锁和认证发现源。测试清单及逐任务 `task.read` 授权标记由隔离发现源提供，未授权整份拒绝；正式业务名称、暂停继续操作待接。 | `c900e8b` 下文 E 在同一列表按发现顺序渲染，切走时卸载预览和确认项，切回保留第二张；增删 2→3→2 和删除当前选中项时完整替换快照并保留/重新选择有效任务；单任务撤权（确认项立即移除，迟到菜单动作零写）、读中撤权、读中清单变更和空清单读取期间变更均拒绝并清屏或显示不可用。原 R 的 A 收放 B、C 按需打开与返回、五状态失效清屏本轮一起重跑。 |
| **M02 部分**　同一个隔离应用内 B 选第二张，收 B 后由 A 确认，B 记录回读同任务唯一结果。C 同步待确认时的摘要。 | A 确认、B 记录交付和隔离发现清单由测试接入。正式包锁定，仍需可信身份、系统素材同意、受保护密钥、独立锚点和实际目的地授权。 | `c900e8b` 下文 E 记录待确认 1→0、已完成 0→1、唯一密文和回读，撤权、重复和旧动作均无新增导出；任务全部来自只读清单，每项独立元数据、锚点与授权标记，发布代次单调不复用。R 的内存选封面仍单列。独立 [相册宿主](../test/mac-album-task/README.md) `ac09ea9` 的 `sh test/mac-album-task/run.sh` 另验崩溃窗口恢复。 |
| **M03 文字和合成归属通过隔离回归**　主对话拆两项，可回查原话。B/C 三份草稿、选中项、迟到转写归属跨进程恢复。 | 正式会话需本机可信身份、密钥和独立防回滚依据。真人语音归属待验。 | `2807f82` R 重跑 [9d3d1fc 重开记录](MACOS_V09_M03_RESTART.md)。按 NSH 控件拆分和换会话，原生编辑委托输入，收起 C 后从 A 重开同一 C，先后通过 B/C 编辑，在 C 发送。新进程核对原话，子二只新增一条且仅其草稿清空。旧回调、换人、锁定和撤权等均拒绝，主会话发起的合成转写仅出现在主会话。 |
| **M04 隔离合成部分通过**　收 B、关交互页，从 A 或 C 静音和显式继续。切换前、中、后保留原会话与未发草稿，结束后重开无自动收播。 | 正式 A 无会话控制，C 静音和结束禁用。真实设备、切应用、资源释放及正式后台任务执行待验。 | [b545691 同会话继续与撤权](MACOS_V09_M04_VOICE.md)。模拟两路回执与授权，重开第二张封面、待确认、零导出。另见 [LIVE-06 / V04 / D04 组合](MACOS_V09_M04_ALBUM_CONTROL.md)。已确认相册暂停后 9 次调度及直接执行均受阻，清单 7 步，语音继续后仍暂停，重开后显式恢复并再确认才导出 1 份。 |
| **M05 Mac 隔离合成部分通过**　插话先停旧回答，访谈仍写第二段。指定暂停后，三入口等匹配的子进程回执。 | 隔离 Rust 子进程实际执行合成转写。真实访谈服务、物理收播、配对设备地图下载仍待验。 | [faf3bb5 进程与时间记录](MACOS_V09_M05_EXECUTOR.md)。进程已退出时错任务和旧版本仍显示暂停中，匹配后才显示已暂停。迟到第 3 段拒写，相册 1 份并回读，本机地图替身 7→56 字节。[上轮模拟回执](MACOS_V09_M05_INTERVIEW.md)。 |
| **M06 部分**　后台程序开关 C，查合成语音状态，回 B 选同一主会话。未发草稿保留。 | 屏幕授权关闭、并排另一应用、桌面或全屏切返、系统采集及授权变化待独立图形会话实测。正式语音仍锁定。 | [15a398d 八次自有窗口读数和包检查](MACOS_V09_M06_COMPANION.md)。A/C 与 Rust 一致，B 的 NSH 主对话已挂载。八次均未激活，两窗均非键窗。原 R、M03–M05 本轮重跑。 |

### 相册与双窗口联测

- **Mac 拒绝回执接续**　[隔离确认窗口新版](MACOS_V09_P08_WINDOW.md) `54446f4`、共用 `fef753b`，显式 `--refusal`。本机两个角色五组实窗通过，代次 2 和换手后 4 关闭后仍待核，明确拒绝经手机角色重开核验后才终止，拒绝导出 0，三组批准各 1。测试驱动、模拟授权。下方 Android `af6b25a` 旧轮单列；新版双端固定记录见下条，Mac 本轮未重复构建或重跑该快照。

- **新版 P08 双端固定记录（只读核对）**　Android `df86963` 与 Mac `54446f4` 固定共用 `fef753b`，按 Android `docs/ANDROID_P08_DECISIONS.md`、`ANDROID_P08_DECISIONS.pair.txt` 和 `.role.txt` 核对。Android 为 API 35 arm64 模拟器官方 NSH 实窗，由系统注入触摸；Mac 为真实 NSH 审核窗口，由应用内控件动作触发；本机 ADB 私管信箱与进程标准流中继，授权、素材和配对均为合成。独立进程轮与双窗口轮各跑七个场景，双窗口轮结束标记 `P08_NSH_WINDOW_ANDROID_MAC_OK window-receipts-pair`。
  - `deny` 手机本地拒绝，未发送素材、未建立提交，Mac 接收与导出均 0。
  - `direct` 原代次 2：Mac 明确拒绝，随后批准仍被阻止；手机仅核对后才显示已核实拒绝，重开仍拒绝且零重传；1 次 Mac 本机查询，导出 0。
  - `mac-withheld-v2` 原代次 2 决定丢失：第一次查询回答未送达；重开后裸状态、另一任务决定和截短数据均保持待核实；正确查询恢复终态，第二次重开零传送；4 次 Mac 本机查询加 1 次本地负例，导出 0。
  - `mac-close` 关窗：Mac 无决定，原审批仍可用；手机未决定及进程重开后均返回 unknown、保持待核实；2 次 Mac 本机查询，导出 0。
  - `stale` 旧代次：Mac 先在代次 2 拒绝，之后未受理换手而手机已登记变更；回查仍返回代次 2 的旧决定，手机以过期代次拒绝并退出 2，重开仍拒绝；2 次 Mac 本机查询及 1 次零素材换手请求，导出 0。
  - `switch` 新代次 4：手机切日期优先后 Mac 为 3 个检查点、修订 4；过期批准与拒绝均退出 2；新票明确拒绝，手机保留草稿、进度、封面和范围，重开后核实代次 4；1 次 Mac 本机查询及 1 次零素材换手请求，导出 0。
  - `approve-loss` 批准丢回执：写一次、退出 73、标准输出为空；检查点 1→5→7，导出 0→1→1；手机核对唯一结果摘要、封面 2 和同一导出。
  - 汇总：允许组各首次发送两张合成图共 138 字节，后续零素材；原操作查询共 11 次、1199 字节；模拟写仅批准轮一次。监听与中继不记原始审批或凭据。该记录为模拟器、程序触发控件、模拟授权和本机 ADB 中继；未验真实断网、系统授权、真机或真人点按。新版 `df86963`＋`54446f4` 双端固定联测已完成；若改用 Mac 当前提交重跑仍待统筹。本轮只读核对固定记录，未启动模拟器或操作 Android 工作区。

- **Mac 本机四组**　`714a4bd` 的 [P08 隔离窗口](MACOS_V09_P08_WINDOW.md) 使用同机两个进程角色、四组新安装。拒绝后零导出，批准后重复动作被拒且唯一文件回读第二张，写后丢回执不补写，换 Agent 后旧票拒绝。按文中 `tools/build-mac-p08-window.sh` 和 `test/mac-p08-window/check.py` 复测。接收确认窗口独立于 A 系统菜单。
- **Android 旧轮双实窗**　只读核对 Android `af6b25a` 的 `docs/ANDROID_P08_PAIRED.md`、`docs/ANDROID_P08_PAIRED.trace.txt`，固定 Mac `714a4bd` 和共用 `fbd0e94`。Android API 35 arm64 模拟器实窗通过系统注入触摸，Mac 的 NSH 实窗通过窗口内控件动作批准或拒绝，本机 ADB 私有信箱与进程标准流中继。配对、批准、两张合成 PNG、回执丢失与迟到回执均受控。Mac 本轮未启动模拟器或重复跑双窗口。复测由 Android 按该文的 `window-pair` 入口统筹。
  - 拒绝轮两图已传，查看和拒绝零导出，重开批准退出 2。Android 仍待确认，不能据此验收发送前拒绝零传输。
  - 换手轮旧窗口已触发批准且被拒，旧票再次挂载前拒绝，均零导出。新票点击批准丢回执，退出 73，累计导出 1。切换调度后模拟器应用换进程、源图离线，只发 109 字节查询。Mac 核对和授权回读各一次，封面 2，四次迟到零补写。检查点 1→3→7→9→11，累计导出仍为 1。未验真实断网、系统授权、真机或真人点按。

### P01 可信服务清单与 P02 依赖（Mac 隔离证据）

- **服务清单与观测**　`d8de824` 在隔离包新增仅测试编译的「服务」页与宿主模块，接入共用 `6d8991e` 的 `discovery::discover`、`services::inspect` 与 `built_in_album_declarations`。同一页列出本机启用已选的 `画册`（必需 `album.auth@1`、可选 `album.notes@1`）、本机停用的 `紧凑`、远端 `remote-mac` 的 `画册`（仅远端可用、本机安装：否）和远端 `legacy-platform` 的 `紧凑`（平台不兼容），每项显示来源、位置、包/接口版本、依赖、用户选择、实际状态和本机安装。实际状态来自可信宿主观测：测试操作启用受监管本机子进程 `/bin/sleep 30`，读取时以 `try_wait` 健康检查，停止时回收；`observe-probe` 与停止后健康检查显示 `宿主健康检查`。区分未观测、已选未运行、已观测生效与已停用；读取清单和切换展示不启动进程、不新增授权、不安装、不动态加载（`spawns/stops/grants/installs/dynamic_loads` 均 0，测试宿主仅预置一个合成 `album.read` 作用域供生命周期演示）。读中观测变化整份拒绝显示、清空旧行，再读恢复。详见 [服务清单证据](MACOS_V09_SERVICES_CATALOG.md)。
- **P02 依赖子集**　同一宿主用真实 `Registry`/`AlbumLifecycle` 驱动四组组合：必需依赖缺失时等待且启动 0，登记并激活后运行启动 1，重复刷新仍为 1；移除可选依赖提供方不阻断；循环组合 `画册` 只阻断自身，独立 `紧凑` 仍运行；声明远端依赖后远端报告在线仍等待。合成依赖事件与宿主观测，不等同真实事件、跨端或端上服务生命周期。
- **P10 故障隔离与恢复**　`3724e45` 在同一「服务」页新增故障隔离区与三个真实 NSH 控件，接入共用 `6d8991e` 的 `supervisor::AlbumSupervisor`、`handoff::Lease` 与 `services::AlbumRuntime`。真实本机子进程以 73 退出后 `画册` 隔离为重启失败，回退 `紧凑` 运行，独立实例与无关任务继续；旧服务票据、旧回调失效，待确认任务保持已提交且不重派。三个独立进程验证：重开视图与重启后保留 `画册：重启失败`、`紧凑：用户停用` 决定；未确认旧进程停止、未关闭故障项或未显式授权时启动均阻断；关闭故障项并授权后恢复到 `画册`，初始化再次失败与恢复后再次崩溃均保持隔离、不静默回退；合成个人数据与无关任务文件跨进程 inode、mtime 与字节不变。详见 [故障隔离证据](MACOS_V09_P10_FAULT_ISOLATION.md)。

### 事项 96 附加要求与证据边界

- **P07 模拟鉴权**　`292ceef` 在 B 选第二张、A 菜单确认的隔离应用中核对缺失、超时、拒绝、复权前后旧票及迟到回调零导出。`b028102` 补跨进程：鉴权返回前与通过后撤目录授权各退出，新进程重开核对封存待确认、旧票、迟到回调与复权后旧确认均零写，切另一任务再回；显式复权后仅 A 确认的新票写 1 份，重复确认、再重开与只读重开零新增，独立回读第二张与摘要，4 个进程/场景、PID 与文件身份见记录。见 [鉴权与导出证据](MACOS_V09_P07_EXPORT_AUTH.md)。其他语音指令、真实目录授权与正式鉴权未验。
- **P06 交互**　[隔离包 NSH 切换与系统菜单](MACOS_V09_P06_INTERACTION.md)。收音和播报各自回执后生效，切换前中后操作三项，撤权取消候选，重开不重放，两进程零导出。控件由程序操作，音频与授权模拟。 原静音终止路径已在 [M04 隔离包](MACOS_V09_M04_VOICE.md) 补同实例继续。
- **P09 内置相册升级**　[c1b122a 隔离相册升级证据](MACOS_V09_P09_ALBUM_UPGRADE.md)。联网扩权拒绝后旧版仍可渲染，测试注册注销、重装及失败阶段 0 份导出。重开后由 A 手动回退、B 重审封面和 A 新确认产生 1 份，下一次重开只核对，新增 0 份。外部安装、系统同意和跨版本进程仍未验。
- **P04 Mac 本机换调度部分通过**　[写后丢回执与调度换手](MACOS_V09_P04_SCHEDULER.md) `01d47c4` 由 Mac 在同一任务写出后从轮询切换到优先级。视图重绑 5→6，调度替换 6→7，迟到回执拒绝 3 次。断线核对失败仍待核，重连匹配后回读第二张。三轮各一份，重开无重派和补写。合成素材、模拟授权与沙箱断线，旧轮跨端接收另列。
- **P03 Mac 子进程组合部分通过**　[隔离包相册与访谈交接](MACOS_V09_P03_AGENT_EXECUTOR.md) `f62ef6a` 在 B 选第二张，待确认时切换内置 Agent。交接前、检查点内和发布后由同一访谈子进程各写一段。草稿、确认状态和五项任务授权保持，旧操作拒绝，A 确认前零写，确认后唯一导出。新进程回读第二张和同一摘要，导出密文、inode、修改时间一致。转写为合成输入，授权模拟，正式宿主、真人访谈与两端同场仍待验。
- **内置实现**　[相册任务](../test/mac-album-task/README.md) 的 P03 覆盖两种内置 Agent 切换、旧票拒绝和并行测试线程写入，P04 覆盖写后退出和只读恢复。[P06](../test/mac-interaction/README.md) 有两项模拟设备停止回执及菜单控制。[共用层对照](../test/mac-core-contract/README.md) `92c52cf` 的存储和故障结果仅属 Rust 回归。P01 的 Mac 隔离清单、观测与读中变化证据见上节 `d8de824`，P02 仅补上节依赖子集；真实平台发现、认证远端、真实服务生命周期与端上依赖事件仍未验。P10 的 Mac 隔离故障隔离、恢复与再次失败证据见上节 `3724e45`，真实服务监督、认证持久存储与真实授权仍未验。P05 的完整 Mac 生命周期仍缺证据。
- **个人应用**　[b119575 原包验签与加载前拒绝](MACOS_V09_DIRECT_PACKAGE_TEST.md)、[61edd83 在途回调拒绝](MACOS_V09_VERSION_FENCE_APPVIEW.md)、[7264055 同源候选跨进程升级](MACOS_V09_N08_APPVIEW.md) 的复测命令随各记录。独立根、测试批准和作用域受控。证书超时须拒绝。旧版已知可用版本恢复与系统级逐视图授权、正式失败回退仍需另验。正式动态加载和账目跨端传输关闭。
- **真实模型与真人条件**　此次 M01–M06 没有调用模型。历史 N08 只读使用上游模型结构和手工转译页面。未接真实录放、语音识别或中文播报环境。两端真机及第 20 章三任务同场未验。各独立测试的授权和素材不跨场景复用。
- **失败与历史**　[系统面板失败对照](MACOS_V09_PHOTO_PICKER_EVIDENCE.md) 保留未实现的自动确认，另见 [最小沙箱复测](MACOS_V09_PANEL_SANDBOX_DIAGNOSTICS.md) `bb55332` 只证明打开与取消。早期 [v0.8 三入口](MACOS_V08_DESKTOP_PROGRESS.md) 的旧引擎、A 导出与模拟控制仅供对照，旧脚本不在复测路径。前序 M03 滚动区取字超时见重开记录。

## E · c900e8b 多任务发现、原子快照与同一相册三入口

本地代码 `c900e8b`，接续 `b463365`、`25b991d`、`b82dbb0`、`f7911e7`，沿用下文 R 的离线工具、共用相册 `6d8991e` 和现有 NSH 页面。按 R 准备同样环境，在命令的 `sh tools/test-mac-native.sh` 前加 `PAWKO_TEST_ENTRIES=1`。完整入口如下，每次新建 0700 根。测试控制器会在同一图形会话先跑 13 个会话进程，再跑 5 个相册进程（拒绝、创建、重开批准、只读重开、多任务发现）。保持跳过面板，不用私人图片或真实设备。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-m02.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

### 实窗与批准

1. [Swift 驱动](../mac/Main.swift) 在测试包里用 NSH 任务列表按「待确认」，相册按「选择第 2 张封面」。同屏另一个独立任务为「进行中」、封面一。按进行中时卸载相册及批准动作，按回待确认后 ID 和封面二保持。实际收起 B，核对状态栏 A 的待确认菜单项、已打开的 C 与 B 选中项摘要相同。C 只核对状态。
2. 未批准先退出。新进程重新绑定视图和预览，收起 B 后触发旧菜单回调、撤权后点确认、重新授权后重放旧许可，全被拒且检查点不动。新菜单项才执行确认。过期的菜单对象再投递及同次确认直接重试均失败。另一安装专测撤权和模拟会话失效，清除选择、卡片及 A/C 内容，迟到回调无写。
3. A 重新打开 B。NSH 列表待确认消失，出现已完成，另一任务仍在进行中。原生「记录」打开按同一 ID 过滤的完成项。先核对缺少交付权限时拒绝，NSH 详情「回读受保护结果」触发独立模拟批准。[Rust 写端](../mac/nsh-host/album_entries_fixture.rs) 通过 deliver_result 和 vault.read_result 绑定操作及摘要，核对 HTML 封面序号、两份合成 PNG 各出现一次且第二张在前。取回读首图交给 NSH，检查封面文字、回读标签和预览控件。此处回读发生在批准进程。记录页按当前已完成摘要生成，未建设持久历史搜索。
4. 再起独立进程，沙箱拒绝两任务正文目录的读取、两任务目录写入和发现清单写入。由 [只读发现 Host](../mac/nsh-host/album_entries_fixture.rs) 的发现源读取权限 0400 的只读清单，仅对可信源标记为已授权的任务按 ID、资源和独立元数据路径逐项绑定 `task.read`、独立派生元数据密钥和只读 HeadReader；任务摘要只有 ID、代次、修订、状态、进度、数量和封面序号。重开显示已完成和封面二，拒绝结果交付，未挂相册正文页。正文、草稿、路径、回执及写许可均不由摘要返回。

页面由官方 NSH 挂载。程序通过应用内无障碍动作、NSWindow.performClose、NSMenu.performActionForItem、NSButton.performClick 和迟到事件投递驱动控件，未模拟全局键鼠。`desktop_view.rs` 新增原生发现与快照路径：`Source::discover` 返回清单版本和逐项 `authorized` 标记，`Desktop` 仅对可信源标记已授权的 `task.read` 作用域调用 `policy.grant`，任一项未授权即整份拒绝，未知或重复作用域/任务 ID 也拒绝；每项建立独立 Host，绑定独立元数据文件、密钥与锚点。每轮快照先记录所有任务完整证据，逐项重新绑定短生命周期 `View` 并读取；空清单在发布前也重新核对发现代次。读取后再核对清单代次、再次发现的逐项授权与作用域列表、策略当前许可、每项完整证据（可信版本、会话、授权 ID/来源/代次、有效期）未变化且仍有效，否则返回 locked/denied/unavailable 并清除全部作用域与视图。每次读取发布递增代次，撤权重授和重复读取同一摘要也不复用；主窗直接采用该单调代次，旧代次/旧视图回调在 Swift 与 NSH 层均被拒绝。正式 `NativeSource` 始终返回锁定；测试源只读清单，仅在明确的新进程初始化阶段模拟授权（`init-existing`），重绑 `snapshot-bind` 不恢复已撤权。

### 多任务发现与原子快照实窗

`PAWKO_M02_PHASE=multi` 在独立安装中按只读清单顺序列出两个任务，切换时预览和确认项随目标卸载，读取计数保持 2；`add-extra` 新建任务并把清单写为版本 2，快照变 3 项且旧代次回调被拒；`remove-extra` 移除清单项后变回 2 项，旧回调被拒；`remove-other` 删除当前选中的进行中任务，快照完整替换为仅余待确认并清空旧确认项，迟到回调被拒，`restore-other` 恢复两项并切回进行中。`prepare-review` 后打开待确认任务的确认项，`revoke-read` 撤销该任务读取权限，整份快照返回 denied 并清空 B/A/C，原确认菜单项立即移除，重放旧菜单动作被拒且写入计数不变；随后重新 `snapshot-bind` 并刷新仍为 denied 且版本字段不变（无元数据读取、无写入）。`revoke-all-read` 清空全部模拟授权后再重绑仍为 denied 且零读取零写入；`renew-read` 后恢复两项且发布代次变化。`arm-atomic`、`arm-second`、`arm-revoke` 分别在第一项读取后改清单版本、在第二项读取时改第一项证据、在读中撤销读取，均使本轮快照返回 unavailable/denied 并清空；前两项恢复后也检查发布代次变化。最后 `empty-manifest` 清空清单，并在读取其发现代次时变更版本，空清单快照返回 unavailable、清屏、迟到回调被拒且无元数据读取或写入，`restore-manifest` 后恢复两项。最终清单版本 9、目标任务头 3、另一任务头 2、写入 0、安装内输出 0。清单只列出任务 ID、资源和相对元数据路径；每项元数据文件独立加密并由独立密钥与锚点保护，摘要与日志不包含正文、草稿、路径或凭据。

### 脱敏计数

| 进程 | 目标任务已提交检查点 | 另一任务 | 本进程写入调用 | 安装内输出份数 |
|---|---:|---:|---:|---:|
| 独立拒绝安装，撤权后回调 | 3 | 2 | 0 | 0 |
| 批准安装，选二后收起退出 | 3 | 2 | 0 | 0 |
| 重开待确认，批准前含失效动作 | 5 | 2 | 0 | 0 |
| 同进程有效批准，重复操作及记录回读后 | 8 | 2 | 1 | 1 |
| 再次重开，仅摘要 | 8 | 2 | 0 | 1 |
| 多任务发现、增删、删当前选中、撤权与读中变化，无导出 | 3 | 2 | 0 | 0 |

检查点取已提交索引头的版本，初次预览、选封面、重新预览到 3，重绑和再预览到 5，确认、提交、回读核实到 8。待提交和完成头是一次推进的两个步骤。多任务轮选中封面后目标头到 3，另一任务预览后进入运行，检查点停在 2。实写计数来自转发给 NativeAlbumHost 的 write_and_readback 调用。[独立控制器](../test/mac-m03-restart.py) 另核对批准前无输出，导出唯一新增密文归当前任务，另一任务索引、头及正文未变。摘要重开前后全组文件的 inode、修改时间与密文字节保持一致。

```text
NATIVE_M02_BEFORE: review=1 confirmed=0 summary_cover=2 writes=0
NATIVE_M02_PASS revoked-zero checkpoints=3 other=2 writes=0
NATIVE_M02_BEFORE: review=1 confirmed=0 summary_cover=2 writes=0
NATIVE_M02_PASS cover-2-pending checkpoints=3 other=2 writes=0
NATIVE_M02_BEFORE: review=1 confirmed=0 summary_cover=2 writes=0
NATIVE_M02_MENU_PASS: old choice, revoked, old grant, duplicate refused
NATIVE_M02_PASS export-one-result-cover-2 checkpoints=8 other=2 writes=1
NATIVE_M02_PASS metadata-only-reopen checkpoints=8 other=2 writes=0
NATIVE_M02_DISCOVERY_PASS: discovered=2 add=3 remove=2 selected=1 revoke=denied atomic=unavailable second=unavailable stale=rejected
NATIVE_M02_RESTART_PASS: revoked=0 exported=1 metadata_reopen=unchanged discovery=atomic
```

### 构建与失败对照

补审两轮修改后最终独立空目标离线构建和回归退出 0。两包 arm64、严格本地签名检查通过，仅含 Info.plist、签名资源和主程序。锁定依赖树 620 / 655 行（含重复边），直接动态链接 33 / 34 项（`otool -L` 各输出 34 / 35 行，含 1 行文件路径头）。在抽查的两个符号中，正式包 nm 只见共用摘要读取符号，隔离包另有 `pawko_test_album_entries`。脚本扫描构建日志、依赖树、包和链接项，未检出 Java 工具、JNI 或运行时。控制器对自有进程树采样有间隔，本轮 18 个子进程均退出 0（M03 13 + M02 5）；M03 创建、重开、核验的测试锚点变化 42、8、6，十组拒绝零推进，三入口五状态及旧显示清除成功。交接复核另在全新 0700 根和独立私有离线缓存副本下重复上述命令，18 个子进程、依赖树 620 / 655 行、直接链接 33 / 34 项、两包签名、正式包夹具与测试入口扫描 0 命中、多任务清单版本 9 及安装内导出 0 均与上节一致；`desktop/state.rs` 2/2 通过。

本轮首次隔离构建发现私有离线缓存缺少 `aead 0.6.1` 和 `aes 0.9.4`，从已有离线归档合入本轮私有缓存后按原锁文件重跑，退出 0；未联网取依赖。首次相册回归在选封面后的快照重读报 `album snapshot`，原因是 `Desktop` 跨快照复用旧 `View`，封面选择造成合法修订推进被当成过期证据而拒绝；改为每轮逐任务重新绑定短生命周期 `View`，保留读前/读后证据与清单版本核对后，完整重跑通过。开发中图像输入传错编码导致预览拒绝，改为先解码。早期跨任务复用了所选项的修订，已改为按目标 ID 和只读修订绑定。补记录页时首次因动作数组为空停在第 6 阶段，补齐同任务完成态的授权回读控件后通过。补审要求逐任务授权后，首次续开和只读重开因新进程尚无模拟授权集而绑定失败；改为仅在明确的新进程初始化阶段由 `init-existing` 按只读清单模拟授权，`snapshot-bind` 重绑不恢复权限，并补撤权后重绑及空清单读取期间变更的负例，最终重跑通过。临时驱动源码放入扫描目录曾触发明文标记，含多个临时二进制的目录也被入口检查拒绝，最终使用独立空构建根和独立数据目录。未测真人点按、系统选图、真实文件夹授权、外部另存、音频或双端交付。

### 未验项（单列）

- **真实素材与系统交付授权**　系统选图面板、真实用户照片、受保护目录、外部目的地和另存文件均未验；全部使用合成 PNG 和内部加密产物。
- **可信解锁会话**　平台身份、系统授权、受保护密钥、独立硬件防回滚和并发写入未验；正式包保持锁定，未启用正式动态加载或写入。
- **真实模型与语音**　未调用模型、未开麦、未录放、未做语音识别、中文播报或停续回执。
- **真机与双端**　Mac/Android 真机、真实跨端传输和系统推送未验。新版 P08 双端固定联测已完成：Android `df86963` 与 Mac `54446f4` 共用 `fef753b`，按 `ANDROID_P08_DECISIONS.md` 的七场景记录核对（模拟器 NSH 实窗、程序触发控件、模拟授权、本机 ADB 中继）。本轮 Mac 当前提交未重跑该双端快照；Android 工作区与模拟器未启动或操作，不共享窗口、数据或端口。

## R · 2807f82 三入口基线与脱敏结果

宿主代码 `2807f82`，基线 `714a4bd`，相册和会话共用 `6d8991e`，官方 NSH 0.11.1 源码 `9b9260c`，原生 Rust 1.99.1、Swift 6.4.4。需图形登录会话、已校验的对应 CLI、干净 NSH 源码及独立预备好的公共 Cargo 缓存。先核对缓存有锁定版本。用本轮独占、权限 0700 的空目录运行。保留日志至核对完成，仅删除本次新建的目录。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-entries.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 sh tools/test-mac-native.sh
"$RUST_TOOLCHAIN_BIN/rustc" --edition=2021 --test desktop/state.rs -o "$base/state-test"
"$base/state-test"
```

脚本从本地对象导出固定核心，构建目录在 `runs/test.*/`。仅对测试编译生效的跳过标记明确跳过系统选图，本轮没有调用面板。驱动对自身视图执行 `accessibilityPerformPress`、菜单动作与原生按钮点击，采用合成文本和手工派发的失效通知，无需全局辅助功能权限。按摘要核对三处宿主控件及 NSH 挂载与取数，没有抓取桌面像素、人工打开菜单或启动正式配置。两轮只读索引为同一固定任务标识的独立快照。将旧视图 ID 配上刷新后的当前代次重放选择动作，详情没有重挂。B 隐藏时模拟退会话后，A/C 与重开 B 都清空任务选择、卡片和正文。缺失、损坏、过期或 Pending 索引都报不可用，只有当前已认证的空记录展示空。摘要没有标题、正文或草稿。

**本轮离线记录**　首次私有缓存只有 skrifa 0.42.1，按锁需要 0.50.0，解析失败。仅在本次私有缓存补齐已有离线归档和索引，按原锁文件在新 target 重跑，退出 0。两包分别通过本机 ad hoc 签名严格校验，arm64 Mach-O，每包只有 Info.plist、签名资源与可执行文件。正式配置的已知夹具标记扫描零命中。禁用编译包装器与增量，构建和测试应用沙箱拒绝远端 IP 连接及列名的 Java 工具。两种特性的 `cargo tree --offline --locked -e normal,build`、构建日志、包内文件与 `otool -L` 检查均未见相关工具或运行时。NSH 编译走官方离线命令，内置 JS 由 NSH 执行。程序树采样有间隔，不能排除所有短命进程。签名不代表公证或分发。

| 检查点 | 本机观测 |
|---|---|
| 构建与依赖 | 两份锁定依赖树行数 620 / 654，含重复边。正式与隔离可执行文件直接链接 33 / 34 项。脚本输出 `build.log`、两份 `*.tree`、两份 `*.links`，本次提取计数后清理。 |
| 进程 | 外层每约 160 ms 按本次脚本 PID 的子孙关系采样 886 轮。观察到 sh、bash、nsh、cargo、rustc、构建脚本、ar、clang、cc、swiftc、swift-driver、swift-frontend、ld、codesign、xcodebuild、Python、Pawko 等，未见 JVM。此统计来自一次性外层观察器，复测命令内另对自有应用树采样。 |
| 会话 | 13 个测试进程全部退出 0。创建、重开、再验证分别 42、8、6 次模拟锚点变更。10 组拒绝零推进，含保留新锚并换回旧密文。私有会话夹具正文与草稿明文标记零命中。 |
| 辅助回归 | `desktop/state.rs` 2/2 通过，覆盖选中项边界和语音路由纯函数。未触发音频输入。 |

以下为最后一次启动和控制器的去路径成功标志。缺标志或子进程失败时复测脚本退出非零。

```text
NATIVE_M03_PASS: NSH split and switch, B/C drafts, transcript origin, stale events refused
NATIVE_M03_REOPEN_PASS: original references, B/C drafts, main-only synthetic transcript, old tickets rejected
NATIVE_ENTRIES_PASS: NSH select, hide B, A summary, reopen C, C to B, invalidate hidden B
NATIVE_TASK_VIEW_NSH_PASS: running and review projections rendered
NATIVE_TASK_VIEW_PASS: five states and stale projections across three entries
NATIVE_LOCKED_SESSION_PASS: main, menu, companion and synthetic invalidation
NATIVE_WINDOW_PASS: main, menu and companion
NATIVE_ALBUM_SELECT_PASS: NSH task list to album detail
NATIVE_NSH_RENDER_PASS: second cover, both bindings, version and length boundary, confirmation denied
NATIVE_PANEL_SKIPPED: no system picker requested
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
NATIVE_M03_RESTART_PASS: independent processes, private encrypted state, simulated anchor
```

## 历史基线 · 55de4b0

以下为早期只读索引实验，后续主子会话结果及五状态复测见上表。

本地实验依赖共用提交 `be0a77794e524e48b7279675fd4d941ef734896c` 和官方 NSH 0.11.1。正式应用默认 Locked：尚无可信本机解锁会话、素材授权、受保护密钥、独立防回滚依据和认证索引提供方；没有注入测试身份或密钥，也没有启用正式相册写入或动态加载。

M01：隔离打包应用实际打开主窗 B、从状态菜单 A 收起和重开，并按需打开侧栏 C；首页无常驻输入框。测试专用 Rust Host 将五状态投影到三入口，真实 NSH 任务控件显示进行中和待确认。测试写侧在独占 NativeVault 用绑定 checkpoint 建立合成索引，删除合成正文后，读侧仅持只读元数据文件、独立测试密钥和模拟 HeadReader，通过 View 的调用期 ReadPermit 读取状态、进度及第二张封面。认证空记录显示 Empty；缺失、损坏、旧 Head、Pending 显示 Unavailable。锁定和无权在读索引前拒绝，切身份、撤权及读中失效后清除显示并拒绝旧页面回调。平台身份、授权、Head 和生命周期事件为合成或模拟，不证明真正系统锁屏与跨进程防回滚。

M02：隔离测试的 NSH 相册页面选择第二张并完成内存渲染；确认仍被拒绝且零写，系统选择面板取消和模拟迟到回调被验证。它不证明正式任务的封面持久化、受保护文件导出或结果交付；这些仍需真实授权和宿主接线。

M03：正式的主对话、原话、子任务草稿、任务切换及重启恢复尚无可信存储和会话接线；没有在正式包注入测试草稿。真实录音、播报、双端设备和真人授权均未测试。系统会话退出通知已接清除路径；本轮未实际锁屏，也未证明全部锁屏事件。

### 当时的复测

准备只读的官方 NSH 0.11.1 源码和 CLI，以及包含已校验依赖的独立离线 Cargo 缓存；使用原生 rustup 工具链。以下路径均应指向本轮私有目录：

```sh
env PAWKO_NATIVE_BUILD_ROOT="$TEST_ROOT/runs" CARGO_HOME="$TEST_ROOT/cargo" HOME="$TEST_ROOT/home" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" \
  RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" sh tools/test-mac-native.sh
```

脚本离线构建独立签名的正式包和测试包，限制网络及 Java 工具执行，检查正式二进制不含已知测试入口和夹具，再在测试包操作 AppKit 与 NSH 控件。预期 `NATIVE_TASK_VIEW_NSH_PASS`、`NATIVE_TASK_VIEW_PASS`、`NATIVE_LOCKED_SESSION_PASS`、`NATIVE_WINDOW_PASS`、`NATIVE_NSH_RENDER_PASS`、`NATIVE_PANEL_CANCEL_PASS`、`NATIVE_PANEL_STALE_PASS`、`NATIVE_PROCESS_PASS` 和 `NATIVE_STORAGE_PASS`。进程树采样不是全面审计；执行限制和产物检查另行提供约束。

本轮 be0a777 测试通过；此前 fc9540a 只验证合成内存 Host，不能计为索引结果。最初将进程监视器也置于沙箱时 `/bin/ps` 报 EPERM，调整为仅构建和被测进程置于沙箱后重测通过。构建期间 rust-objcopy 因缺少 libLLVM 无法剥离调试符号，构建、签名和上述测试仍成功；不代表生产签名或系统授权完成。
