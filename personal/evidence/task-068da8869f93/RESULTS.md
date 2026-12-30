# 默认/实验配置五项跳过用例核对（2026-12-30）

基线 `9cc459b`。按 PRD v0.9 第 21 章 N01–N08 与第 22 章 P05、P07、P09 核对，只补当前可独立复现的证据。本轮没有发现实现缺陷，未改产品代码；新增的是可复现脚本和观察记录。正式加载、默认会话候选启用和跨端个人输入均关闭。

## 结论

- 默认配置与 `experimental-build-activation` 配置均报告 `17 passed; 0 failed; 5 ignored`，五个名字完全相同，原因均为 `requires signed local PAWKO_HOST_PLAN fixture`。[默认日志](observed/shared-default.log) · [实验日志](observed/shared-experimental.log)
- 五个用例都依赖同一个已签名宿主计划夹具：`root.pub`、build 1 与 build 2 的 `.nshpkg`。旧临时夹具证书在 `2026-12-28 05:25:46 UTC` 已过期，不能继续作为当前验签输入。本轮从保留的两个合成构建目录现签新根和两包，没有改时钟或放宽当前时刻校验。
- 五项在默认与实验配置下逐项运行，共 10 次顶层测试，全部 `1 passed; 0 failed`。加两组基线为 44 次顶层通过、0 次非预期失败；两组基线的 10 次跳过仍保留。计数包含不同配置的重复执行，不把子进程内部调用另算成顶层用例。[机器汇总](observed/receipts.json)
- 缺夹具对照退出 `101`，原因为 `PAWKO_HOST_PLAN fixture required`；过期旧夹具对照退出 `101`，原因为 `certificate not currently valid`。两者都按预期失败，证明当前时间校验仍生效。[缺夹具](observed/control-missing-fixture.log) · [过期夹具](observed/control-expired-fixture.log)
- 首次脚本运行在 Bash 3.2 下展开空的可选 feature 数组失败，尚未执行任何夹具测试；改为显式分支后在新目录完整复跑。[保留的脚本重试记录](observed/run1-harness-retry.log)

## 历史失败与当前回归

前轮九组共 42 次通过，两组共享库各跳过五项。本轮按名称比对前轮和当前四份基线日志，五项完全相同。以前的 21/21 属于旧版测试集合，本轮两个配置分别有 22 项。每项的跳过原因都是依赖本地短期签名材料和独立临时安装。默认运行保留跳过保护，脚本按完整名称使用 `--ignored --exact`，同时检查每个名称确实执行。 [前轮汇总](../task-0b7ffcbd7bd7/observed/summary.log) · [历史 21 项](../task-4fa6a0097dd9/RESULTS.md)

旧版加入视图版本校验时，首轮分发与选中输入两项因 `view version changed` 失败，19 通过、2 失败。后两轮各 20 通过、1 失败，剩余失败为选中输入。已有提交 `2cc404c` 在测试安装基版与 B 升到 build 2 后重新申请票据，保留旧视图拒写。本轮这两项在两种配置中共 4 次通过。本轮没有重现旧视图导致的意外失败。 [历史失败摘录](observed/historical-failures.txt) · [默认分发](observed/ignored-default-dispatch.log) · [实验选中输入](observed/ignored-experimental-selected-inputs.log)

受保护批准回执的 28 个模拟情景、信任库自然过期与 Headless 重开属于前轮独立执行。本次复用历史结果来核对覆盖范围。 [默认](../task-0b7ffcbd7bd7/observed/shared.log) · [实验](../task-0b7ffcbd7bd7/observed/shared-experimental.log) · [批准矩阵](../task-0b7ffcbd7bd7/RESULTS.md)

## 当前签名材料

签名器 `personal/plan_signer` 在独立 target 中离线编译，测试根与发布密钥只在进程内存生成。输入是保留的合成人工转译页面，不是本轮现场模型输出；两个输入目录的应用标识均为 `com.example.pawko.planexperiment`，能力只含 `pawko.split.open` 与 `pawko.split.update`，没有网络、文件、进程、剪贴板或系统选择器权限。

| 项目 | 当前值 |
| --- | --- |
| 证书有效期 | `2026-12-30 09:00:31`–`10:01:31 UTC`，运行时处于有效窗口 |
| `root.pub` SHA-256 | `83906125232a787d9f3215cb755078a58f4437e93e47eb861a79a526e7408a98` |
| `plan-1.nshpkg` 文件 SHA-256 | `09e5c42fbc97eb333a6bd9f5b7e40a81b1f280a8f0c5a391c6e1be1119712200` |
| `plan-2.nshpkg` 文件 SHA-256 | `3a54b40ae2a1e59bf3845facf60b2eb1714219084431075145d39a66b854af16` |
| 验签后源码 SHA-256 | build 1 `7104e15a…781c7`，build 2 `4be55dbe…a3cff4`，分别与固定输入字节相同 |

官方 NSH 0.11.1 CLI 对两包均报告 `valid`；包内身份摘要分别是 `e8a86603…5d73` 与 `10d84ae4…8395`，不是文件 SHA-256。临时密钥每次复建会变化，签名包和 target 不提交。[签名记录](observed/signer.log) · [官方验签](observed/official-verify.log) · [文件摘要](observed/signed.txt)

## 五个共同跳过项

| 用例 | 覆盖内容与所需输入 | 既有独立覆盖及仍需的边界 | PRD 关联 | 本轮结果 |
| --- | --- | --- | --- | --- |
| `exclusive::tests::failed_marker_owner_crash_and_takeover`（[源码](../../shared/src/exclusive.rs)） | 注入 authority gate 更新失败；旧票据、排队写入、页面与升级被拒；持锁子进程退出后新 owner 未恢复前仍不可用；显式恢复后 build 2 只启用一次，重开拒绝旧票据。需要根、两包、合成 `alice/device` 与包内批准能力。 | 当前基线的 6 个 `cross_process` 与两个 `exclusive::migration_tests` 已独立覆盖撤销、身份切换、崩溃标记与锁替换；[ExclusiveHost 接管记录](../../../docs/NSH_V08_EVIDENCE.md)与[基线](<../dca78a431cf3/baseline.txt>)、[跨进程失败撤销记录](../../../docs/NSH_V08_EVIDENCE.md)与[基线](<../5140414d4b9e/baseline.txt>)及较新的[前向恢复](../task-a0b854a2883a/RESULTS.md)、[确认后继](../task-e96c89e9d370/RESULTS.md)、[回执核对](../task-0b7ffcbd7bd7/RESULTS.md)提供相邻边界。它们没有在当前有效证书下同时走真实签名包、失败标记、子进程退出、接管与一次激活。 | N05 撤权、N06 更新/回退、N08 保留草稿与一次启用、P09 进程接管；不是 P07 真实鉴权。 | 默认、实验各 `1/1` |
| `handoff::tests::host_dispatch_saved_revision_and_denial`（[源码](../../shared/src/handoff.rs)） | Rust 页面适配器保存 `30001` 分、`[5,5,7]`，三次更新金额守恒；错误摘要不替换输入；升级 build 2 后子进程和原进程重开均取回保存值，拒绝篡改、过期视图、超长/坏帧和撤权写入。本轮提供两包及成员 ID `alice,bob,child`。 | [真实 Headless HostChannel 与版本栅栏](../task-4fa6a0097dd9/RESULTS.md)和[跨升级在途调用](../task-ba4045bb649e/RESULTS.md)覆盖真实 NSH 页面、旧回调拒写及新页一次更新；本轮基线中的 `page::tests` 与 `delivery` 测试覆盖保存、撤权与默认拒绝。本轮通过当前有效证书核对了同安装升级后的保存值优先级。 | N02 分账、N04 能力/帧拒绝、N05 撤权、N06 版本、N08 草稿保留、P09 重开；不证明平台 UI 或真实权限。 | 默认、实验各 `1/1` |
| `handoff::tests::target_version_and_local_rule_without_input_transfer`（[源码](../../shared/src/handoff.rs)） | 目标安装独立验证并重开当前 build 1；撤销 `version.open` 后拒绝，显式恢复与重新授权后可用；没有输入包时用本地默认值计算 `12000/12000/6000`。需要根与 build 1。 | [版本栅栏](../task-4fa6a0097dd9/RESULTS.md)、[本地标题与离线改版](../task-143a74a0d736/RESULTS.md)和[本地模型改版](../task-7acb4500b313/RESULTS.md)提供真实 Headless 页面证据；本轮基线的 `split::tests` 与 `delivery::separate_installation_processes_reject_without_a_real_link` 覆盖纯计算及无真实 Link 时拒绝。 | N02 金额守恒、N03 页面/本地规则、N05 撤权、N06 当前版本校验。它只证明目标安装本地规则，不证明任何个人输入从另一设备到达。 | 默认、实验各 `1/1` |
| `handoff::tests::selected_inputs_between_independent_installations`（[源码](../../shared/src/handoff.rs)） | 两个独立临时安装各自验签和授权；同进程构造多次合成内存交接，覆盖导入、精确重复、冲突、旧序号、本地编辑、错 peer、额外字段、撤权、用户隔离、B 端升级 build 2 与重开。成员固定为 `a,b,child`，使用根与两包。 | 当前基线 `delivery::paired_without_explicit_selection_sends_zero_and_writes_zero` 与 `separate_installation_processes_reject_without_a_real_link` 证明缺少显式可信适配时默认拒绝；[历史本地交接合同](<../../../docs/NSH_V08_EVIDENCE.md>) 记录同一 API 的边界。现有实现没有 Link 适配器、认证帧或真实传输，不能外推到配对同人或换机。 | N03 的**实验性显式选择输入**、N05 撤权、N06 独立版本、N08 本地改版；不是 N03 页面规则自动迁移，也不是 P07 真实身份。 | 默认、实验各 `1/1` |
| `recovery::tests::host_plan_restart_and_concurrent_recovery`（[源码](../../shared/src/recovery.rs)） | 暂停子进程时分别撤销、切换身份、注入 authority 写失败，升级均不提交且草稿保留；信任下限推进后、SQLite 提交前退出 `72`，重开检查草稿、版本和信任下限，旧版被拒；缺失/错配候选、缺失信任、撤权、错身份与较低信任下限均拒绝；两个并发恢复只产生一条激活。需要根、两包、合成身份与当前有效证书。 | [真实启动失败恢复](../task-baf4e3c74ea9/RESULTS.md)、[实际在途 HostCall](../task-ba4045bb649e/RESULTS.md)、[同安装前向恢复](../task-62573da8a674/RESULTS.md)、[独立进程接管](../task-aeb165eb6b57/RESULTS.md)及实验的[受控前向恢复](../task-a0b854a2883a/RESULTS.md)、[确认后继](../task-e96c89e9d370/RESULTS.md)、[未知批准回执](../task-0b7ffcbd7bd7/RESULTS.md)覆盖相邻路径；本轮精确测试在现签根上复验普通升级中信任先行、SQLite 待提交的中断窗口与并发一次启用。 | N05 撤权、N06 版本/回退、N08 崩溃与一次启用、P09 进程恢复；不代表真实断电或平台可信锚点。 | 默认、实验各 `1/1` |

## 逐项运行日志

用例 | 默认 | 实验
--- | --- | ---
持锁接管 | [默认](observed/ignored-default-exclusive.log) | [实验](observed/ignored-experimental-exclusive.log)
保存与拒写 | [默认](observed/ignored-default-dispatch.log) | [实验](observed/ignored-experimental-dispatch.log)
目标本地规则 | [默认](observed/ignored-default-local-rule.log) | [实验](observed/ignored-experimental-local-rule.log)
合成输入 | [默认](observed/ignored-default-selected-inputs.log) | [实验](observed/ignored-experimental-selected-inputs.log)
并发恢复 | [默认](observed/ignored-default-recovery.log) | [实验](observed/ignored-experimental-recovery.log)

## N03 页面规则与个人输入

**页面规则复用有本地证据。** 两个独立临时安装可在各自信任库中验证同一合成包；目标安装没有收到任何输入时，仍能执行本地 `2/2/1` 规则并得到 `12000/12000/6000`。既有 Mac/Android 固定记录也只在各自安装内证明同包规则、标题和输入的本地升级继承。

**个人输入跨端保持关闭。** `selected_inputs_between_independent_installations` 只调用现有 opt-in Rust 测试合同，在两个临时目录之间复制合成 `{total, ids, weights}`，没有网络、物理设备、真实身份或真实个人输入。它不改变 Link 协议，不启用页面加载，也不证明已配对同人、换机、缓存隔离或家庭成员授权。当前默认/正式入口仍没有可用的真实 Link 适配器，跨端个人输入不能据此启用。

## PRD v0.9 当前状态

| 项 | 本轮可引用的当前证据 | 仍缺的验收 |
| --- | --- | --- |
| N01 创建 | 本轮复用历史合成计划经人工转译和构建的固定源码，现场只做签名、验签与 Rust 宿主测试，未重新推理；[本地模型证据](../task-7acb4500b313/RESULTS.md)记录一次有效离线改版。 | 正式主对话到两端的完整链、自由布局和本轮现场生成未验。 |
| N02 分账 | 本轮 Rust 计算 `8824/8824/12353` 与 `12000/12000/6000`；既有真实 Headless 拖动与守恒见[版本栅栏](../task-4fa6a0097dd9/RESULTS.md)。 | 仅固定三人布局和合成输入，生产 UI、任意布局未验。 |
| N03 独立复用 | 上节分开记录：本地规则与无输入目标有证据；显式选择输入仅本地合成 API 测试。 | 真实配对同人、换机规则/数据更新、缓存隔离与权限未验；跨端输入关闭。 |
| N04 授权边界 | 能力只含两个宿主调用；当前 sandbox 禁远端 IP 和 Java 系工具，错误/超长帧与撤权写入被拒；[真实 Headless 撤权](../task-ba4045bb649e/RESULTS.md)有旧页零写。 | 没有 OS 网络/文件/宿主权限实测，也没有任意恶意代码隔离证明。 |
| N05 撤权 | 五项中撤权、身份切换和旧票据拒写均通过；既有真实页面在途回调见[跨升级调用](../task-ba4045bb649e/RESULTS.md)与[处理器注销](../task-906cc6bff436/RESULTS.md)。 | 真实相册目录权限、系统回调与平台提交边界未验。 |
| N06 更新/回退 | 当前有效证书通过；缺夹具、过期证书、错摘要、低信任下限、旧版重开与重复启用均拒绝；实验确认/未知回执路径见[e96](../task-e96c89e9d370/RESULTS.md)、[0b7](../task-0b7ffcbd7bd7/RESULTS.md)。 | 平台防回滚锚点、可信时钟、真实信任库中断写入和正式升级入口未验。 |
| N07 限额/独立任务 | 本轮没有新增执行；既有 Headless 限额见[task 195](../task-1950819a40f7/RESULTS.md)，主动退出与接管见[task e90](../task-e90e46a5eeee/RESULTS.md)。 | OS CPU/内存、真实语音打断与自动停用未验；不能因本轮进程恢复通过而宣称完成。 |
| N08 离线改版 | 本轮 10 次夹具路径通过，覆盖草稿保留、升级后重开、失败恢复和一次启用；真实模型/构建中断分别见[task 7acb](../task-7acb4500b313/RESULTS.md)、[f177](../task-f17736b8fd57/RESULTS.md)、[3e58](../task-3e584a018c3b/RESULTS.md)；实验保护链见[a0b](../task-a0b854a2883a/RESULTS.md)、[e96](../task-e96c89e9d370/RESULTS.md)、[0b7](../task-0b7ffcbd7bd7/RESULTS.md)。 | 真实手机断网重连、手机独立生成、正式受保护批准/Head/回执与平台防回滚未验。 |
| P05 记忆 | 本轮未改或重跑；既有隔离失败恢复见[task 51a](../task-51a2f6b7c8dd/RESULTS.md)。 | 平台受保护锚点、真实鉴权与生产记忆整合未验。 |
| P07 人员鉴权 | 本轮仅用合成身份和模拟权限；既有四类拒绝与锚点见[task 0d0a](../task-0d0add6e195d/RESULTS.md)、[task bbd8](../task-bbd8f586b029/RESULTS.md)。 | 真实鉴权、目录权限和抗回滚存储未验。 |
| P09 生命周期 | 子进程退出/接管、撤销与身份切换、恢复后一次启用和旧票据拒绝在当前有效根上通过；真实 Headless 清理边界见[task 906](../task-906cc6bff436/RESULTS.md)、[task 457](../task-457b0be6c011/RESULTS.md)、[task aeb](../task-aeb165eb6b57/RESULTS.md)。 | 真正卸载重装、残留监听/订阅清理、重复触发与平台持久保护未验。 |

### 本轮验收的具体阻塞

N04 缺少在同一正式宿主内只授权手填、拒绝原生取数及配置失败拒载的联测。N05 缺少真实目录撤权后重开、已提交导出逐笔查回执和待核实状态回读。N06 缺少同安装中篡改、吊销、不兼容及拒增权的组合验收和用户可见原因。P07 的验收采用测试鉴权服务，四类拒绝已有历史覆盖，尚需并行普通语音指令和再次启动后的效果回读。P09 还需核对拒增权后停用、卸载、重装的外发记录、监听数量与数据保留提示。

## 进程、依赖与产物

提交时移除了日志行尾空格和文件末尾空行。机器汇总与原始日志的通过、失败和跳过计数一致。

- 脚本使用原生 Rust 1.99.1、离线锁定 Cargo、独立 target 和 `sandbox-exec`；策略拒绝远端 IP 及 脚本列出的 Java 系工具执行。共享库普通及构建依赖树、Mach-O `otool -L` 和进程文本映射抽样未命中 Java、JVM、JNI、Gradle 或 Kotlin。[环境](observed/environment.txt) · [默认依赖](observed/dependencies-default.txt) · [实验依赖](observed/dependencies-experimental.txt) · [二进制](observed/binary.txt) · [进程样本](observed/process-images.txt)
- 默认测试二进制 SHA-256 为 `782fc95386b65737400765085f02afb25ee5940c7fc1f1f514828c5456b5ca16`，实验二进制为 `ca034aa5bc0165642b41f8e86b73aae1cc4b0406139d1ff9bde7ea17071dd6f3`。两者均为 Mach-O arm64，直接动态库只有系统 SQLite、iconv 与 libSystem；不是对全部传递依赖或生产平台的完整证明。
- 进程抽样同时包含 Cargo/rustc 编译进程和测试宿主，覆盖静态文本映射而非持续追踪；本轮样本没有命中 Java 族，不能外推为任意运行时动态加载审计。

编译阶段 `rust-objcopy` 因缺少 `libLLVM.dylib` 发出剥离调试信息警告。两份测试程序均完成链接并实际运行。 [构建日志](observed/shared-default.log)

本轮保留签名器与两份测试程序的架构、摘要和直接链接项，并核对两份共享库依赖清单相同。复用固定构建产物，未重新执行 TSX 构建或模型推理。 [签名器](observed/signer-binary.txt)

[现有逐项验收记录](../task-dbc0aa779ab8/ACCEPTANCE.md#current-update-9cc459b)固定历史模型、Mac 隔离实窗与 Android 模拟器的版本和证据边界。本轮仅执行 macOS arm64 原生 Rust 测试。首要平台缺口是可信身份与系统授权、受保护的批准历史和防回滚存储。显式交接、撤权和崩溃恢复当前使用合成身份、SQLite 与本地协作进程。

## 复现

需要本机保留的 NSH CLI、两版合成构建输入、过期对照和离线 Cargo 缓存。从仓库根使用新目录执行 [run.sh](run.sh)。脚本复用固定合成输入和既有离线缓存，不调用模型、网络、平台设备或真实安装；新签名包、临时安装、target 和测试临时文件都在指定输出目录中，可整体删除。

```sh
PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo" \
  personal/evidence/task-068da8869f93/run.sh /private/tmp/pawko-task068-fresh
```

复现还需 NSH 0.11.1 可执行文件 `/private/tmp/pawko-nsh-v08-100/nsh/bin/nsh` 和旧版过期对照目录 `build/task-e51875c811f2-signed`。固定输入是 `build/task-e51875c811f2-output1` 与 `output2`；脚本先核对 bundle 和能力摘要，再用隔离内存密钥生成当前有效证书。`PAWKO_HOST_PLAN`、`PAWKO_HOST_SHA1/2`、`PAWKO_HOST_ROOT_SHA` 与 `PAWKO_FLOW_*` 都绑定同一轮新根与两包，不能混用旧材料。测试结束仍保留源码里的 `#[ignore]`，传入环境变量后仍需显式选择对应忽略项。

## 未验与风险

真实凭据、平台身份与系统权限、平台可信时钟和防回滚锚点、平台保护的批准/Head/回执、物理断电、真机卸载重装、残留监听或订阅清理、手机独立模型生成以及真实跨设备断网重连都未验。当前测试用临时密钥、合成 SQLite/信任文件、合作进程和注入故障，不能证明生产环境面对恶意或旧版进程、磁盘重排序、平台生命周期或真实用户数据时的性质。正式加载与个人输入跨端保持关闭，不推送、合并或发布。
