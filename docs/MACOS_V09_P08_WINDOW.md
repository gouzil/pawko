## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `bec2222e970d83f94c579a3fccd37e95cf3602b3`（2026-12-30 00:59:05 +0800，该文件最后一次改动）。
- 文档日期：2026-12-30。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# P08 Mac 隔离确认窗口
## 拒绝回执专用入口

本地双窗口接续版显式使用 `--refusal`，Mac 和手机都固定共用 `fef753bf31a8c7f1991a2ff43215d4f4de7d36e2` 的 `shared/album`，仅在 debug example 启用 `experimental-p08-fixture`。Mac 的 NSH 审核页和 Swift 窗口沿用下方原入口。无参数版本选择时仍用原 fbd0e94 的本机拒绝规则。两轮使用全新且独立的私有根，不能交叉打开。沿用下方环境准备，在空白白名单环境的原构建命令中改为：

```sh
sh tools/build-mac-p08-window.sh --refusal "$BASE"
APP="$BASE/PawkoReview.app/Contents/MacOS/PawkoReview"
BIN="$BASE/PawkoReview.app/Contents/Helpers/p08-isolated"
env -i PATH=/usr/bin:/bin /usr/bin/python3 test/mac-p08-window/check.py "$APP" --refusal
```

双端统筹只需构建。Mac 控制器按下方「控制器对接」保留同轮私有 TMPDIR 和安装号，原提交与本机批准材料仅在本机内存和私管传递。限制一行 JSON 加 LF，禁止把任何原始消息、凭据、签名材料或未经筛选的标准流写日志或放进命令行。程序在 READY 后自动触发真实 NSH 控件，以下动作互斥：

1. `close` 返回 2、标准输出空，READY 后无按键。手机 recover 保持 pending，Mac query 返回 unknown，导出 0。无最终回执。
2. `reject` 应 READY → PRESS reject → RESULT write_calls=0，退出 0，状态 denied。它是本机决定。手机仅用原安装 recover 产生的查询送 Mac query。仅在 rejected 时将回答中的完整帧经私管原样交给手机 accept，核验成功、重开仍 rejected、零重发后才可显示拒绝。unknown、流程出错或核验失败停在待核实。禁止向手机发送本地审批信息。
3. 原代次 2，换 Agent 后 4。切换时原窗口仍绑定旧批准上下文，旧操作退出 2 且标准输出空。新窗须使用切换后的当前审批。明确拒绝后的重开、重复批准不新增导出。批准和写后丢回执保留原有一次导出及授权查询对照。

本机两阶段验证：第一次在构建进行中修改脚本，执行到末段时报告未配对引号，未产出完整应用。对最终脚本执行 sh -n，随后复用该轮固定离线快照编译的 helper 和静态库，从生成 Info.plist 及 Swift 链接开始完成严格签名检查。隔离新入口连续五组 NSH 实窗退出符合预期。代次 2 和 4 均先关窗，手机重开仍待核对，明确拒绝才得到可验证拒绝。旧窗口已触发拒绝和批准均被拒，错误或缺少认证数据的决定未被采用。批准、批准后丢回执、换手后批准丢回执各自累计导出一份。此次为同机双进程角色、测试驱动和模拟批准；新版双端固定记录见下段。

固定 Mac `54446f4d7a37e1c2ab8a7a6809112167c8b8c992` 另起空 0700 目录从上面的 `--refusal` 命令完整重建，严格签名及两产物依赖检查成功。该轮五个新安装按相同顺序退出 0。Mac 本地两个角色由各自子进程实际串行重开。仅留以下字段：

| 场景 | 点击前检查点 / 修订 / 封面 | 明确动作和恢复 | 导出 |
| --- | --- | --- | ---: |
| reject | 1 / 2 / 2 | 关窗 pending，再按拒绝，手机复核及重开 rejected | 0 |
| handoff-reject | 3 / 4 / 2 | 切换时旧窗拒绝动作失效，新窗先关后拒绝。同一代次重查，手机核验后保存拒绝 | 0 |
| approve | 1 / 2 / 2 | 当前票批准一次，重试拒绝，只核对结果 | 1 |
| approve-loss | 1 / 2 / 2 | 写后退出 73，只核对结果 | 1 |
| handoff | 3 / 4 / 2 | 旧窗批准失效，新票批准丢回执，核对结果 | 1 |

所有批准轮也先检查关窗无决定。拒绝轮两次查询相同，缺少认证字段的回答退出 2 且手机仍待核，完整决定由手机核验后重开和再次提交都返回终态且零新增提交。原 Android/Mac 联测用的是下一节旧版；新版拒绝回执见下段固定记录。

## Android df86963 新版双端固定记录（只读核对）

Android 固定 `df86963` 与上述 Mac `54446f4` 共用 `fef753b`，按 Android `docs/ANDROID_P08_DECISIONS.md` 与 `.pair.txt`/`.role.txt` 记录复核七组场景。双窗口轮由 Android API 35 arm64 模拟器官方 NSH 实窗经系统注入触摸，Mac 为真实 NSH 审核窗口、程序触发控件，本机 ADB 私管信箱与进程标准流中继；授权、素材、配对均为合成。`deny` 零发送；`direct`/`mac-withheld-v2`/`switch` 明确拒绝经手机核验后重开仍拒；`mac-close` 保持 pending/unknown；`stale` 以旧代次拒绝退出 2；`approve-loss` 仅写一次、导出 1 并核对同摘要与封面 2。汇总 11 次原操作查询、1199 字节查询正文、允许组首次共 138 字节素材、两次换手请求零素材。Mac 本分支未重跑该轮；该记录为模拟器/模拟授权，不是真机或系统授权验收，后续用 Mac 当前提交重跑双端仍待统筹。逐场景说明见 [Mac 验收索引](MACOS_V09_NATIVE_TASK_VIEW.md)。

## 714a4bd 原轮固定记录

固定接收核心 fbd0e943defa216902f3ce5cce528ebc4b3806b8，Mac 内置 NSH 任务详情宿主 9d3d1fc3ea11a8f179df3e1828b4b545610c351d。只在新建测试安装的同一个本地控制器里传递受控样本。测试根、目录、应用标识与正式包分开。控制器负责串行调度和原始凭据。手机只收到去票据状态或经 query 得到的 verified.frame。

## 离线复测

在本工作区、登录态图形桌面运行。提前备好官方 NSH 0.11.1 的干净源码、匹配的 nsh CLI、私有离线 Cargo 依赖和原生 toolchain 的绝对路径。共同层用锁定离线 debug example，NSH 复用 shared/task-ui、tasks.rs 和原本的 generation、任务和操作索引复核。AppKit 创建独立窗口并承载同一 NSH 详情页。没有业务页副本，控制器仅经本地私管提供测试意图。测试窗口和助手均为本地签名，均不安装。

```sh
umask 077
BASE=$(mktemp -d /private/tmp/pawko-review.XXXXXXXX)
mkdir "$BASE/home"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$BASE/home" CARGO_HOME="$CARGO_HOME" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  CARGO_BUILD_JOBS=6 CARGO_PROFILE_RELEASE_STRIP=none sh tools/build-mac-p08-window.sh "$BASE"
APP="$BASE/PawkoReview.app/Contents/MacOS/PawkoReview"
BIN="$BASE/PawkoReview.app/Contents/Helpers/p08-isolated"
env -i PATH=/usr/bin:/bin /usr/bin/python3 test/mac-p08-window/check.py "$APP"
```

离线锁定构建不获取依赖。自测启动本地两个独立进程角色，不触碰模拟器、真实录音或网络。每个场景新建两份隔离目录与同一轮 32 位小写十六进制安装号。测试结束由控制器释放本轮样本。若需和 Android 联测，先把隔离安装根保留到验收结束。

## 控制器对接

先按 [原接收说明](MACOS_V09_P08_RECEIVER.md) 用本轮私有 0700 目录及同一个安装号、上述 BIN 执行 mac receive。控制器在 Mac 私管保留原始 submitted.frame 和当前 review。手机只收脱敏投影。窗口不接受待导出素材路径、授权、目标重定向或页面提供的票据。直接执行二进制，禁止使用 open 或在参数、日志、网络中传票据。

```sh
env -i PATH=/usr/bin:/bin TMPDIR="$MAC_PRIVATE" "$APP" "$RUN" reject
```

stdin 仅一行 UTF-8 JSON + LF，总计最多 4096 字节。保持管道开启即可处理。模式还可选 approve、approve-loss、close、inspect、manual。父进程必须握有本机合成帧和当前票据，不经手机交回。控制器组装对象并在内存序列化，下列两个占位值不能直接使用。

```json
{"action":"receive","frame":{"install":"<同轮安装号>","wire":"<原帧中的值>"},"review":"<本机最新审核票据>"}
```

先用 stats 检查本机已有任务为 ready、未确认、第二张封面、零导出。对原合成帧调用固定原生程序的重复 receive，逐项确认回执与本机快照一致，同一 review 且前后 stats 完全相同才挂载。两端必须串行，同一个安装不能清库、重建或换目录。页面显示任务号、操作、执行端、Agent、两项素材、第二张封面、待确认和私有导出目的地。Rust 只给页面 tasks.snapshot 和 tasks.action，票据仅由宿主持有，当前窗口和 generation 仅可消费一次。点击时把绑定的原票交给 Rust 再核权，换手绝不替换旧窗口的票。

| 模式 | 脱敏 stderr 事件，均带 P08_WINDOW_ 前缀 | 退出及 stdout |
|---|---|---|
| inspect | READY，RESULT write_calls=0 | 0，一行 review 状态和 write_calls=0，未点击 |
| close | READY，REFUSED | 2，空，无拒绝或批准操作 |
| reject | READY，PRESS reject，RESULT write_calls=0 | 0，一行 denied，write_calls=0，拒绝在原安装保留 |
| approve | READY，PRESS approve，RESULT write_calls=1 | 0，一行 written，write_calls=1 |
| approve-loss | READY，PRESS approve，RESULT write_calls=1 receipt=lost | 73，空，仅丢回执路径使用 |
| manual | READY 后等当前窗口内用户操作 | 本轮未用，约 14 秒截止 |

把 READY 视为两枚 NSH 按钮已挂载且窗口可见。自动模式在约 0.5 秒后用应用内 accessibilityPerformPress 驱动，审批仅能由 NSH onPress → tasks.action → 当前视图回调触发。PRESS 只证明操作到达，RESULT 才给写入证据。旧票、帧不匹配、选择过期或窗口关闭均退出 2 且 stdout 空，出现 REFUSED 或超时立即停止。退出不明严禁重新批准。丢回执时按 [只读核对](MACOS_V09_P08_RECEIVER.md) 执行 phone recover → mac query → phone accept。禁止恢复时重送相片或补导出。query 可能更新检查点，结果文件仍须保持 inode 与密文摘要一致。

## Mac 本机证据

同一调试实现、两个合成进程角色、四组新安装，实窗 NSH 已挂载且经实际按钮回调。模拟批准和故障输入由脚本指定，真人没有点击。stats 的 exports 计数与本轮输出及回读一起检查，write_calls 只表示当次操作。

| 场景 | 等待时 checkpoints / revision / exports | 结果 |
|---|---|---|
| 拒绝 | 1 / 2 / 0 | 关闭和仅看均零导出，拒绝后重复审批仍 denied，导出 0 |
| 批准 | 1 / 2 / 0 | 写入 1，重复当前票进窗拒绝，重开受权核对两次，封面 2，新增导出 0 |
| 写后丢回执 | 1 / 2 / 0 | 退出 73，stdout 空，导出 1，核对两次无补写 |
| 窗口打开后换 Agent | 3 / 4 / 0 | 原票 NSH 点击被共用层拒绝，旧票预检拒绝，直接旧票退出 2 且无输出。新票实窗批准并失回执，导出 1，回查封面 2 |

同安装重复 receive 前后 stats 完整相等，换手前仍为 1/2，换手后仍为 3/4。检查点变化发生在授权换手，已有 staged 请求复核未重建任务。每次 READY 后检查零导出与状态一致，再由真实控件进入命令。正常审批后重复、丢回执后重复和拒绝后重复都未增加 exports，三份正例由 tools/verify-mac-p08.py 分别在独立进程核查唯一加密结果和第二张封面。

边界为 Mac 同机原生夹具、本机测试权限和两张固定合成图片。NSH 控件由测试驱动触发，未申请辅助功能权限。真实 Android 联测、真机、真人、系统凭据、外部存储授权、可靠密钥、防回滚及正式发布未验，交给 Android 统筹后续联测。正式导出、传账和动态包加载仍关闭。
