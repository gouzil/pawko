# 事项 100 · 合并 main 后个人分支现场生成与改版复验

2026-12-31 在 `gouzil/pawko-personal-nsh-v08` 的整合提交 `7088b3525ef7826faa14be82d983114c751b9fbb`（合并 main `09849b5`）上，用既有离线缓存和既有脚本实际重跑两条现场模型链路。两条链路都完成一次首版生成与一次改版，并核对当前宿主的验签、真实 NSH Headless 加载、拖动守恒、保存重开和零补写。未发现回归，未修改产品代码。

工作区跟踪文件干净；仅有先前遗留的 4 个未跟踪 `personal/__pycache__` 文件（2026-12-28 生成，本轮前后 SHA-256 不变），本轮未产生新的未跟踪文件。

## 链路 A：受保护首装与受保护改版（现场）

用 `personal/evidence/task-9db13283055d/run.sh --protected-first`，只把脚本中的基线提交从 `aeb0afb` 改为当前 `HEAD`，其余沿用原脚本（固定 NSH 0.11.1 `9b9260c`、既有模型与后端、隔离回环端口、合成安装与密钥）。结果 `PROTECTED_FIRST_COMPLETE requests=2 first_dispatch=1 approvals=2 activations=2 first_reopen_writes=0 revision_reopen_writes=0`，35 个测试进程均 `ok`（35 passed, 0 failed）。[完整运行记录](observed/protected-first-run.txt) · [宿主阶段日志](observed/protected-first-host.txt)

| 阶段 | 现场结果 |
| --- | --- |
| 首版模型 | 2 次请求 / 1 次纠错（首答总额节点带图，被现有校验拒绝），模型进程 50.685 秒；接受回复 SHA-256 `3d9f687a6c49a237364317238ed346b8bd94781356ed26da45bc3c8654bc8984` |
| 首版构建与验签 | TSX 转译 0.075 秒，离线 NSH 检查与构建 0.437 秒，候选 build 1 包 `d8723d4ab4f40678bb97ffef9e95bdc6e8a7e70591867f2ce70d7e8dbb86ecbe`，源码 `d0246f57d71a856ad3e276396780037c0e1abf8f63e6e08cd6d9ee2f200b7c06`，内存签名/验签 11 毫秒 |
| 改版模型 | 1 次请求 / 0 次纠错，模型进程 24.593 秒；接受回复 SHA-256 `a2ffd1d3ca8abdd3c64f5000e23a0a2622322408c4e84fcffeaf200f2d0af2ae` |
| 改版构建与验签 | TSX 转译 0.073 秒，离线 NSH 检查与构建 0.429 秒，候选 build 2 包 `0800c8d247ba98a683d258da3786999cd92aa9e5e4ca52da6ae29a01990c3705`，源码 `e211fe3815eeb167bfd98af708ca596b1f275f30725223255a480ac790540794`，内存签名/验签 11 毫秒 |
| 受保护首装 | 缺初始化、未批准、明确拒绝、批准未写入等负对照均阻断且 0 候选/0 启用；批准发布后显式确认、启用一次，重复启用返回 false，显式恢复不重放；改版只能经既有受保护交接启用一次。 |

真实 Headless 页面写入以 SQLite 触发器 `draft_audit` 计数，页面和 Rust 回执逐次核对：

| 页面动作 | 草稿累计写入 | Rust 回执（分） |
| --- | ---: | --- |
| build 1 空草稿打开 | 0 | 10000 / 10000 / 10000（默认 300 元） |
| 键入 275、再键入 300 元与车费 0，拖动成人 A | 8 | 9310 / 10345 / 10345，合计 30000 |
| build 1 换进程重开 | 8（新增 0） | 9310 / 10345 / 10345，权重 `[9,10,10]` |
| build 2 首次打开 | 8（新增 0） | 仍为已保存的 `[9,10,10]`，车费 0 |
| 显式应用新版比例 | 9 | 12000 / 12000 / 6000（`[10,10,5]`） |
| 拖动儿童滑杆 | 10 | 11539 / 11538 / 6923（`[10,10,6]`），合计 30000 |
| build 2 换进程重开 | 10（新增 0） | 11539 / 11538 / 6923，权重 `[10,10,6]`，新版布局保持 |

儿童卡片位置由成人之后（child_y 418、adult_y 256）移到成人之前（child_y 281、adult_y 362），重开保持。两个版本均实际加载当前宿主验签后的源码并走真实 HostChannel 回调；重开只产生 1 次打开回调。

## 链路 B：连续 N08 现场生成与改版

用既有 `personal/evidence/task-6b1e4c0a9d27/run.sh` 在当前 `HEAD` 上运行，不修改脚本；现场调用既有 MiniCPM-o 4.5 Q4_0 与 llama-server，官方 NSH 0.11.1 在 `--pull=never --network none` 的隔离容器内构建。结果 `N08_FLOW_OK`，顶层测试 1 passed、0 failed（73.63 秒），8 个测试进程均 `ok`。[流程日志](observed/n08-flow.log) · [摘要](observed/n08-summary.json)

- 首版：模型 2 次请求 / 1 次纠错（首答成员 ID 使用下划线，被现有校验拒绝），接受计划；真实 Headless 三次拖动把 `[10,10,10]` 调为 `[5,6,7]`，金额 8333 / 10000 / 11667，合计 30000 分，图形宽度随之变化。
- 改版：模型 1 次请求 / 0 次纠错，接受计划；离线改名保留草稿与输入；换进程重开 build 1 恢复 `[4,6,7]`（7059 / 10588 / 12353，合计 30000），再拖动一次后仍守恒。
- 受保护启用与重开：首版与改版各启用 1 次，第三版撤票后启用 0；build 2 重开只产生 1 次打开回调，恢复 `[4,6,7]`。
- 真实失败与旧版可用：第三版真实 `nsh check` 报 `TS1109`（exit 1），不产出候选/启用，当前仍为 build 2；之后真实 Headless 重开并拖动至 `[4,7,7]`（6667 / 11667 / 11666，合计 30000）。
- 计数：成功 NSH 构建 3 次、真实失败构建 1 次；候选 1 / 1 / 1，启用 1 / 1 / 0；Head 批准发布 3、待定 2、确认 2，指针版本 7，信任下限 2，当前 build 2；两条旧普通待办保留，标题 `旅行分账（离线草稿）`。包摘要：build 1 `003a2f8e67397cde350bc682db1615cd7e31293a726fec72e3c182cdd96c891e`，build 2 `ef79c9de90a84b16419f4d2ef33855e20a699ce2b8546d5a43a09d574b5a8fcd`，build 3 `ddca01efe0d3f79aa2ac098d6c66ed7673d2bba75fbc225c374d0a2664d05c26`。

## 首败与真实失败

两条链路均首次运行即通过，没有产品回归，未修改产品源码或测试脚本。模型首答仍被既有结构校验拒绝并纠错（链路 A 为 `total node`，链路 B 为 `member id`），与历史一致；N08 链路的 `TS1109` 构建失败是既有负对照，真实失败被保留且未产生候选或启用。受保护首装还覆盖了缺初始化、未批准、明确拒绝、批准未写入与准备前未确认等预期拒绝，均未产生候选或启用。

## 复跑

从个人工作区根执行；两个输出目录都须是不存在的绝对路径。`run.sh` 只把 `task-9db13283055d` 的固定基线替换为当前 `HEAD`，不修改已提交的历史脚本。

```sh
proof=$(mktemp -d /private/tmp/pawko-f8.XXXXXXXX)
bash personal/evidence/task-f8d137588e18/run.sh "$proof/protected-first"

export PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo"
export PAWKO_OFFLINE_SERVER="$HOME/.cache/lm-studio/extensions/backends/llama.cpp-mac-arm64-apple-metal-advsimd-2.86.1/llama-server"
export PAWKO_OFFLINE_MODEL=/private/tmp/pawko-minicpmo45.ozo6uq8m/weights/MiniCPM-o-4_5-Q4_0.gguf
bash personal/evidence/task-6b1e4c0a9d27/run.sh "$PWD/build/task-f8d137588e18-live"
```

本轮环境：Darwin arm64，Rust/Cargo 1.99.1，NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`，固定后端 SHA-256 `fb9b7d10a3fa21ae88c55bce6b160433fdcd9dffeb0289acc13e0a91ccc0ac19`，固定模型 SHA-256 `0df3f51f5d6f2342d302f69f0e5426fe6fa3507368c6a847e3163d75d1440947`，起跑可用内存 57%，Docker 镜像 `bbf0c3acf77c`。模型只走每轮新建的隔离回环端口，未使用 42615/42616；未下载模型，未接触原播报、真实账号或真机。依赖树、进程抽样、动态链接、符号、字符串与产物扫描的 Java/JVM/JNI 命中均为 0，输出 `OFFLINE_LIVE_NO_JAVA_OK` 与 `CLEAN temporary=...`。

## 边界与未验

本轮是隔离合成安装、合成密钥、测试签发根与文件式模拟批准下的当前个人宿主复验，不是平台受保护存储或正式动态加载。模型只输出受限 JSON 计划，TSX 由现有生成器转译；不是模型自由生成界面。真实系统授权、平台可信时钟/防回滚、断电、真实手机断网重连、手机独立生成与构建、双端同场、跨端个人输入与自动同步均未验并保持关闭。未使用 Java/JDK/JVM/JNI，未开 PR，未合并。

自建临时目录和本次构建产物已清理；固定模型、后端、NSH 工具缓存和先前遗留的 `personal/__pycache__` 保留。
