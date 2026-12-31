# N08 / P09 · 已确认版本的受保护升级

基线 `55c97d2`。仅隔离实验宿主允许已确认构建 2 交接给获新批准的签名构建 3。重开验签、包字节回读、草稿标题和内容等值，旧视图和迟到回调被拒。成功场景两条激活记录分别属于构建 2 与 3，重放返回未改变。[复测汇总](observed/summary.log) · [完整矩阵](observed/experimental.log)

## PRD v0.9 和失败基线

只读核对第 21 章 N06、N08 和第 22 章 P03、P04、P09。N08 要求失联可本地改名，保留草稿，重连后只启用一次。P09 要求升级新增联网权限被拒后旧版可用或明确停用，并核对数据保留、残留监听和重复触发。第 22 章要求先核实在途结果、拒绝旧执行方续写。

先跑前序六组，普通升级对 confirmed 和未确认均拒绝。普通会话检查通过普通重开校验基包，缺少独立 Head。实验预提交遇任一历史激活标记也会拒绝，原宿主缺少从确认到下一次批准的路径。[基线及失败样本](observed/controls.log) · [前序边界](../task-a0b854a2883a/RESULTS.md#remaining-boundaries)

## 交接

- [handoff_experimental](../../shared/src/experimental_activation.rs#L597) 仅存在于实验特性。宿主持有安装锁，分别核对旧版本打开权限和新请求的排队、生成、预览、启用权限。受保护重开后在立即事务内复核独立 Head、pending 原文、确认围栏、请求、候选、当前包、激活行、标记、签名与信任下限。默认入口继续阻断。
- Rust 验证新候选签名、来源摘要、运行环境、版本和能力。独立的可信宿主批准须绑定当前 Head 版本和摘要、新请求、授权页、身份、设备、安装、应用、基包、候选、输出与能力。要求相邻版本 CAS。预提交必须从独立适配器读到精确位置已接受的前一条确认，重验其 pending 和 SQLite 证据。只有匹配后继能占用请求和恢复意图。缺历史的适配器默认拒绝。保留历史标记和围栏。
- 先落不可启用的 `chat_handoff`，再发布批准。获 CAS 回执后重查票据、Head 和候选，才进入已有预览、准备、启用、显式恢复流程。批准发布前后丢回执均持久阻断。当前接口缺少对原 CAS 最终完成或永久未写的可信证明与重新授权，保留阻断，禁止自动补发、重签或启用。

## 执行证据

[用例](upgrade.rs) 包含 20 个隔离安装场景，作为单个 Rust 集成测试中的矩阵运行。

| 场景 | 断言 |
|---|---|
| 离线改名和恢复 | 本地改名并保留完整草稿，旧版可重开。同一安装重开、取得新批准、交接至构建 3，仅启用一次 |
| 拒绝、基包或能力错配、损坏签名、旧批准、撤权 | 保留构建 2 和草稿。准备后撤权不能发布 pending，信任下限保持 2 |
| pending、已确认但本地围栏未完成、标记损坏、信任库回退、接受历史缺失 | 交接或准备阻断。SQLite 仍保留旧包，证据冲突时禁止继续使用 |
| [批准未写](observed/interrupted.json) 和 [写入丢回执](observed/lost_approval.json) | Head 分别为 3、4。重开只读核对后仍不能准备，交接状态持久保留 |
| [pending 已写丢回执](observed/lost_pending.json) | Head 5，SQLite 仍为构建 2。重试被拒，发布次数不变 |
| [SQLite 已提交但确认未写](observed/pending_commit.json) | 只读核对 pending，拒绝普通重试。显式恢复仅补确认。7 次尝试、6 条接受记录，第 6 次尝试未写入 |
| [确认已写丢回执](observed/lost_confirmation.json) | 先只读核对确认记录。显式恢复只补对应本地围栏，发布次数不变 |
| [成功交接](observed/happy.json) | Head 3 → 4 → 5 → 6，构建 2 → 3。旧视图续写和迟到失败回调均被拒。重开读回签名包与原草稿，重复请求无新效果 |

试跑曾误判 pending 已提交的只读结果，且把未写入的尝试等同已接受记录。修正后分别断言证据类型、发布尝试、接受历史与 SQLite 激活行。保留[失败摘录](observed/controls.log)。

## 复测和产物

八组顶层结果相加 41 项通过、0 失败，共享库两个配置各忽略 5 项需要已签名宿主计划的用例。计数含不同配置和回归复跑。默认、原实验、升级实验、共享库默认与实验、信任库和旧保护重开两配置均执行。原实验签三包，升级矩阵额外预签一份构建 3，运行结束核对签名报告与公共产物不变。

[aff-default](observed/aff-default.log) · [aff-experimental](observed/aff-experimental.log) · [default](observed/default.log) · [experimental](observed/experimental.log) · [prior](observed/prior.log) · [shared-experimental](observed/shared-experimental.log) · [shared](observed/shared.log) · [trust](observed/trust.log)

实际运行 macOS arm64 Rust 测试宿主、独立构建和签名子进程、SQLite、信任库、验签与重开。锁定离线 Cargo，通过 sandbox-exec 禁止远端 IP 网络与 Java 系列工具执行。单次 lsof 文本映射采样仅看到宿主测试程序和 dyld。离线依赖树和 Mach-O 直接链接检查无 JVM、Java、JNI 命中。构建 3 SHA-256 为 `cdaff92e3da70a2b49c9dee85d663bbf531c01acae158ef30fc2201850346fe5`。运行时签名密钥临时生成，复建时摘要变化。记录产物摘要和签名报告，临时包、目标目录及测试可执行文件可重建。

[进程](observed/process-images.txt) · [依赖](observed/dependencies.txt) · [二进制和产物](observed/binary.txt) · [签名报告](observed/signer-report.json) · [包能力](observed/capabilities.json)

日志保留 rust-objcopy 缺少 libLLVM 的调试信息剥离警告、链接器紧凑展开表警告及原有未使用字段和导入警告。采样只覆盖测试宿主的一个时刻，动态链接检查只覆盖直接依赖。

## 模拟和未验项

使用合成草稿、固定输入、附加合成修订注释的候选、临时签名根、文件 Head 和接受历史、宿主决定文件与模拟权限。断联通过缺少批准模拟。联网请求拒绝通过能力摘要差异和拒绝决定模拟，包本身没有外网授权。迟到回调使用旧构建已完成的启动租约再次提交失败。故障注入覆盖丢回执和既有崩溃窗口。

生产仍需独立可信的审批通道、真实身份凭据、受保护的不可回滚 Head 及接受历史、可信时钟与构建证明。未验物理断电、真机、手机独立生成、真实跨设备断连、插件卸载重装、残留监听和外发审计。正式加载和跨端个人输入保持关闭。仅使用本地合成数据，未推送、合并或发布。

## 复现

在仓库根目录执行 [run.sh](run.sh)，输出路径需为新目录。保留固定输入、源码路径与离线缓存。默认目标目录位于本次输出目录下。

```sh
personal/evidence/task-e96c89e9d370/run.sh /private/tmp/n08-upgrade-fresh-output
```
