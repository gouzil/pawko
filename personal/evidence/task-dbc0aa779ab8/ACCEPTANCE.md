# 事项 100：N01–N08、P05/P07/P09 证据索引

本索引以个人侧 `9e709d9a2bb3e5f4c64841eee83b9fc2321d43c6` 为核对基线，建立在原 `1f9d745` 及其后续个人侧工作之上。这里的“通过”仅指所列隔离测试通过，不等于 PRD 全项验收或正式发布。历史索引和旧签名包只作对照；不得把不同轮次、不同安装或模拟结果拼成一次端到端成功。正式动态加载、个人输入跨端及自动同步保持关闭。

只读核对的两端固定记录分别为 Mac `726405582dd5cf191dfdb30abc6b10e24b047a75:docs/MACOS_V09_N08_APPVIEW.md` 和 Android `bed84efeb3163210b831ace5ab5e11aaed3f7d34:docs/ANDROID_N08_MODEL_EQUAL.md`，可用 `git show <提交>:<路径>` 阅读；本任务未更改两端记录。它们引用相同的模型轮公共根和两包，包为 `com.example.n07.healthy`：root SHA-256 `e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd`，build 1 文件 SHA-256 `3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec`，build 2 文件 SHA-256 `d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53`。文件哈希与官方 CLI 显示的包内身份哈希不是同一项。

## 版本、模型、构建和实际平台

| 项 | 已确认 | 边界 |
| --- | --- | --- |
| 模型输出 | [个人侧模型证据](../task-7acb4500b313/RESULTS.md)：合成本地请求，MiniCPM-o 4.5 Q4_0 CPU 一次有效改版 20.65 秒、370 输入/167 输出 token；返回受约束成员、布局及 `equal_weight_slider` 标记。 | 输出语法仅允许该交互类型并固定成员/布局数量；不是模型自由设计全部 UI，也没有发送当前个人输入或标题。 |
| 人工转译与构建 | 人工 `compile_revision.py` 将模型标记映射为 Slider 和宿主更新；官方 NSH 0.11.1 在无网络容器检查构建，候选单独签名、验签及模拟批准。 | TSX、控件行为、授权与信任流程是人工/宿主代码，不是模型自主生成；不是手机端独立构建。 |
| 构建进程故障 | [构建端停机与恢复](../task-f17736b8fd57/RESULTS.md)：真实隔离子进程关闭，Unix 套接字两次拒连，另一个子进程恢复后一次构建；[产物写入后回执丢失](../task-3e584a018c3b/RESULTS.md)：构建产物完成后子进程退出 73、客户端 EOF，未知阶段不自动重投。 | 后者是未签名输出，不是签名写入中断；核对及批准标记是测试宿主，不是受平台保护的生产批准。无真实网络掉线或电源故障。 |
| Mac 隔离实窗 | `7264055`：三个独立 AppView 进程在同一临时安装加载同一签名包，验证源码/能力/当前时间；系统沙箱 sentinel 拒读及回环连接被拒。标题、输入、均分滑杆和重开均有回执。 | AppKit 隔离自动化、合成授权和数据，不是产品正式宿主、可信身份或物理设备的跨端验收。 |
| Android 模拟器 | `bed84ef`：Android 15 arm64 隔离模拟器，五次进程启动；NshView/Rust 同一候选、系统输入、标题与图形、force-stop 重开通过。一次滑动产生三次成功更新，不能称为一次回调。 | 非真机、非 Android 本地模型/独立构建、非真实断网或系统身份；官方 Android SDK/系统入口和 APK 工具使用既有 Java/JNI 平台例外。 |
| 真机与双端 | 两端各自独立测过相同包和规则。 | 未证明同时在线双端、同一真实账户/设备配对、真实换机、个人数据迁移或自动同步；不得把两个独立安装的结果当作跨端传输。 |
| 当前个人侧离线构建 | `run.sh` 在本索引基线以离线锁定依赖编译原生测试产物，拒绝 IP 网络与 Java 工具执行；本轮单独记录依赖图和二进制直接动态库，见 [proof.txt](observed/proof.txt)。 | 这是 macOS aarch64 个人测试目标及其直接依赖，不是所有目标/跨语言依赖或生产应用的完整审计；Android 官方平台例外单列。 |
| 证书时效 | 在本轮 `2026-12-29 04:55:18 UTC` 观察时这对包仍处有效期；build 1 证书为 2026-12-29 04:19:41–05:20:41 UTC，build 2 为 04:20:05–05:21:05 UTC。个人 `verify`/`accept` 使用当前系统时间；本轮自然过期测试见 [proof.txt](observed/proof.txt)。 | 过期后须拒绝新验证/加载并以独立新根重签，不能回拨时间或混根。NSH 0.11.1 官方 CLI 仅验证签名时刻；个人层的当前时间检查不等于持续撤销已运行视图，也需要可信时钟。 |

## N03：同包、独立数据与换设备边界

Mac 和 Android 的原包 SHA 与根逐项相同，build 2 的同一规则是拖动 `Equal weights` 将三个权重设为同一数值。Mac 在自己的临时安装中，标题为“合成同行人分账”，升级前为 `9/10/10`、操作后 `8/8/8`；Android 在另一个合成安装中，标题为“家庭旅行本地标题”，升级前为 `3/10/10`、操作后 `6/6/6`。两个记录各自证明同安装内标题与输入在本地升级、重开时继承，且结果互不相同；没有任一记录显示这两个安装互相发送这些值。它们不是一组经过真实同人认证的配对设备，不能据此宣称换设备后输入继承、跨端同步或家庭成员授权已经成立。

## 逐项状态

两端固定文档直接证明的是该 N08 候选的隔离窗口、标题、输入和交互；除下文明确指出的场景外，不把其结果外推为 N04/N05/N06/N07 或 P05/P07/P09 的平台验收。所有真机、正式身份与双端传输事项仍未验。

| 项 | 本轮可引用的事实 | 缺口与复测入口 |
| --- | --- | --- |
| N01 创建 | 本地模型给出合成结构，人工转换、离线构建与同一候选在两端隔离加载分别有证据，见 [模型链](../task-7acb4500b313/RESULTS.md)。 | 正式主对话到两端的整体链及自由形式模型生成仍未证实；模型复测命令在该证据中，涉及真实本机推理。 |
| N02 分账 | 两端同包真实控件、300 元守恒与可见金额；Android 的一次滑动是三次更新，Mac 各操作写一次。 | 仅合成固定结构，任意布局、生产主对话和真实用户未验；两端命令见上列固定文档。 |
| N03 独立复用 | 如上节，同包/规则、独立标题与输入，以及各自同安装继承均有记录。 | 配对同人、换机后规则/输入策略、缓存及真实权限未验；跨端个人输入保持关闭。 |
| N04 授权边界 | [个人拒权](../task-4fa6a0097dd9/RESULTS.md)中新增网络能力被拒，原输入保留；Mac 隔离测试有 sentinel/回环拒绝。 | 模拟拒绝不等于平台所有网络、文件和系统接口的动态配置与 OS 授权已验证。 |
| N05 撤权 | [跨升级在途调用](../task-ba4045bb649e/RESULTS.md)和 [模拟目录撤权](../task-0d0add6e195d/RESULTS.md)观察旧请求拒绝、零受限写。 | 真实相册选择器、目录权限变化、原生推送和实际设备在途提交未验；分别运行对应证据中的命令。 |
| N06 更新/回退 | [版本栅栏](../task-4fa6a0097dd9/RESULTS.md)、[在途调用](../task-ba4045bb649e/RESULTS.md)及 [启动失败](../task-baf4e3c74ea9/RESULTS.md)覆盖拒增权、旧票据、失败/未知启动与信任下限。 | 标记写入失败无自身持久状态，须平台独立门控；不可安全回退时禁用，未证实真实平台抗回滚或一般竞争时序。 |
| N07 限额/独立任务 | [真实 Headless 限额](../task-1950819a40f7/RESULTS.md)覆盖节点、JS 堆和单次调用；[主动退出及恢复](../task-e90e46a5eeee/RESULTS.md)覆盖模拟撤权与其他页面/清单范围。 | 50 ms 只中断调用，VM 需宿主主动停；无可信类型化预算回调的自动停用、OS CPU/RSS 配额、真机语音和录放未验。 |
| N08 离线改版 | [真实本地模型](../task-7acb4500b313/RESULTS.md)、[构建进程停机](../task-f17736b8fd57/RESULTS.md)、[产物落盘回执丢失](../task-3e584a018c3b/RESULTS.md)分别提供有界证据；两端复用同包。 | 真实手机断网重连、独立生成、生产构建端及受保护未知结果门未验；重复结果对照是模拟重放，不是真正迟到网络回执。 |
| P05 记忆 | [实验记忆](../task-51a2f6b7c8dd/RESULTS.md)在 `experimental-memory` 隔离构建覆盖失败恢复、偏好、未授权读取及删除不复活。 | 共用层 `950cd0b` 测试快照、合成锚点；平台受保护锚点、真实认证和生产记忆整合未验。 |
| P07 人员鉴权 | [四类模拟拒绝](../task-0d0add6e195d/RESULTS.md)零受限写、其他页面可用；[独立锚点模拟迁移](../task-bbd8f586b029/RESULTS.md)覆盖进程和整库回滚对照。 | 无真实鉴权/声纹/系统目录权限；文件锚点非抗回滚安全存储，未核实状态必须保持阻断。 |
| P09 生命周期 | [启动恢复/拒增权](../task-baf4e3c74ea9/RESULTS.md)和 [跨版本在途调用](../task-ba4045bb649e/RESULTS.md)覆盖合成拒绝、旧视图回调与失败/未知启动。 | 实际卸载重装、重复监听、停止清理、平台持久保护及真实系统权限仍未验；不能据此宣布 P09 完成。 |

## 失败、优先补验与复测

1. **平台可信边界与未知结果门**：标记写入失败及回执丢失仍需要平台独立、抗回滚的门和可信核对；[故障测试](../task-3e584a018c3b/RESULTS.md)的本地文件/标记仅为测试。检查未授权、崩溃、重开和迟到结果时始终保持禁用，不能凭重新启动自动放行。
2. **设备与数据语义**：在获得授权的真实设备上分别验证真实身份、系统权限和 N05/N07；N03 的两端配对/换机规则需单列设计与授权，个人输入自动同步继续关闭。不得将本轮两个独立合成安装写成已完成跨端迁移。
3. **N08 真正离线与独立生成**：验证真实设备断网、缓存页、本地标题、未完成请求及重连；分别验证手机独立生成与信任流程。此前模型输出截断、人工转译、构建子进程停机和构建完成后回执丢失分别记录在对应证据，不互相代替。
4. **系统资源和插件生命周期**：补 N07 平台 CPU/内存、语音/录放和正常停止；补 P09 真正卸载重装、重复监听及停用清理。`Headless` 的 50 ms 错误是通用 `Uncaught`，不能凭页面可伪造的文案判断为可信限额事件。
5. **证书与复测材料**：测试根和两包短期有效，运行前检查真实当前时间；过期使用隔离新根重新构建并逐项复核，不能重用旧信任或回拨时间。Mac/Android 命令在各固定文档；个人最新故障与构建恢复命令在各链接的 `Reproduce` 节，本轮当前构建及过期对照为下方命令。

```sh
PAWKO_CARGO_HOME=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/build/task-f77315418bd4-cargo \
  personal/evidence/task-dbc0aa779ab8/run.sh
```

该脚本只使用既有离线 Cargo 缓存、固定 NSH 源路径和原生 Rust 工具链，独立临时 target；不启动模型、平台设备或真实安装。本轮 `resource_limit` 是编译产物检查而非执行整套测试：Mach-O arm64 测试二进制 SHA-256 为 `4235ba2eb41074aa2a125411321ed9a0090ce9b1b21daba62206df8b2377402b`，目标依赖图文本 SHA-256 为 `c61c0119b06f57801d838a7860791c7f86985557d2578d2c48314b50441c1dfc`，直接动态库仅为系统 SQLite、IOSurface、CoreFoundation、Objective-C runtime、Foundation、Security、iconv 和 libSystem；锁文件 SHA-256 为 `e20e82de6940ff11194e7ae706bec980325fb9232edfe0060953aa12bc095657`。这是依赖名及直接动态库检查，不证明所有代码路径或动态加载都无 Java。自然过期测试 1/1 通过，实际等待证书过期而未改时钟：官方签名验证仍通过，个人 `verify`/`accept` 拒绝且不推进信任下限。编译期间 `rust-objcopy` 因找不到 `libLLVM.dylib` 发出警告，测试仍通过；完整套件未重跑。测试结果以本轮观察为准；系统时间和现有证书时效会变化。

### P09 lifecycle update

[真实 Headless 调用处理器注销证据](../task-906cc6bff436/RESULTS.md)补充可信主动退出、升级及升级加模拟撤权的 SDK 处理器 map 和发送端观测；旧在途请求零写、新页一次更新。调用处理器不是事件订阅；失败回退真实页面清理、旧页面事件投递、重新启用订阅去重及平台生命周期仍未验，P09 继续未完成。

### P09 startup-failure update

[真实候选启动失败证据](../task-457b0be6c011/RESULTS.md)补充已验签 build 2 的真实节点限额停止、在途打开调用、测试宿主记录失败及撤权后的处理器注销、关闭发送端和旧写拒绝；信任下限为 2，无法安全回退时保持禁用。SDK 有事件订阅和退订接口，但现有个人页无对应订阅链；失败期间另一页面、批准更高版恢复后一次操作及个人事件订阅去重仍未在同一场景验证。

### P09 same-installation forward recovery update

[组合验证](../task-62573da8a674/RESULTS.md)中真实候选启动失败和撤权后另一真实页面在同一安装继续；独立验签、权限一致性核对及显式模拟批准更高 build 3 后，原标题与输入保留，一次真实操作一次写入，同进程宿主和页面重开不重放，旧版及旧票据拒绝。全局宿主恢复会清除所有授权，另一页之后须重新授权；事件订阅生命周期、跨进程组合、平台可信存储及真实设备仍未验。

### P09 independent-process recovery update

[跨进程组合证据](../task-aeb165eb6b57/RESULTS.md)在同一隔离安装中经三个独立进程核对失败候选、显式恢复并批准更高版、再次重开；另一真实页面先继续，接管清权后每次显式模拟重授权并再次交互。旧票据仅可在原进程直接测试，新进程没有旧票据导入接口；个人事件订阅与平台可信锚点仍未验。

### N08 unknown-result containment update

[跨进程负对照及默认阻断](../task-e33b5e0ecbe3/RESULTS.md)确认原宿主可在无结果证明时预览有效签名包；当前个人共享恢复入口对会话候选默认拒绝，会话未决时阻断同应用其他请求的版本更改，并拒绝缺失或摘要不一致的请求。这个保守修复也暂时关闭已核实并批准后的会话候选启用，且现有测试签名器直接持钥，无法保证签名前阻断；独立可信构建结果锚点、受控签名及正式批准接线仍是优先缺口。

### N08 binding experiment and encoding update

[独立 Head、测试签名及跨特性证据](../task-e8f0e3bf2ca3/RESULTS.md)覆盖真实构建丢回执、旧页重开、受控测试签名和严格保留历史请求字节；正式默认恢复入口仍拒绝，真实实验启用事务与受保护重开未实现。启用计数器仅属独立测试模拟，不能当作实际激活或平台可信存储证据。

### N08 actual-activation follow-up remains open

[Task 951 investigation](../task-951c1ab69c5b/RESULTS.md) preserves an unmerged experimental prototype and confirms the default library regression only. Real SQLite activation, protected Head-backed reopen and independent-process lost-confirmation reconciliation remain unverified; the prototype is not enabled or acceptance evidence.

### N08 protected reopen/start fixture

[Task aff0](../task-aff0e45e482c/RESULTS.md) executes default and experimental Head-checked reopen/start controls against a synthetic committed SQLite fixture, including a real NSH Headless page and slider. The Head and confirmed approval are test fixtures; actual activation, protected platform Head and independent-process lost-confirmation reconciliation remain open.
