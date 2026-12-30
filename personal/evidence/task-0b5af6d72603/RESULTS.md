# 事项 100 · N01 本机现场签名原包交接

**成功轮的两份公用包与本机实际启用的内层包逐字节一致。** 两份复制件的官方 CLI 验签及当前时效检查均通过。仓库保留清单、摘要和日志。 [完整阶段日志](observed/live-run.txt) · [清单](observed/manifest.json) · [文件摘要](observed/SHA256SUMS)

以 `ca6ab0fa5c629dfb0adc177b17061932a2bb2070` 为个人实验宿主基线。按 [PRD v0.9 第 21 章 N01](</Users/gouzi/Library/Application Support/orca/agent-session-attachments/33f1ad78-a054-4cc8-b2cb-642896088551/Pawko-PRD-v0.9.md:673>) 补齐同一轮实际启用签名包的公用输出。既有实验流程会清除签包目录，[6a87eae 回放交接](../task-7584ee6e8fef/RESULTS.md)由留存响应复建同源码并另签。此次仍由原实验流程生成、构建、签名、批准及启用，公用目录复制这次使用的两份包。

首试完成两次启用、四次健康开页及两次独立验签，导出在读取 `verified-1.js` 时报错。该文件由旧交接签包器生成，独立 `nsh verify` 仅验证签名。首试未写公用目录，临时包随后清理。修正后利用 Headless 原有的已验源码字节断言和四次开页记录核对源码，在新目录重新跑完整现场流程。交接的两包只来自成功轮。 [首败记录](observed/first-failure.txt)

## 复跑与输出

在原开发机使用含本报告的固定个人提交。原 MiniCPM-o 4.5 Q4_0 缓存、llama.cpp arm64 2.86.1、原离线 Cargo 缓存、固定 NSH 源和工具、TypeScript 与本地构建镜像均为现有输入，脚本校验固定资产。Android worker 可从自己的目录直接调用原个人脚本，两个输出目录须为同一全新临时父目录下尚不存在的独立绝对路径。

```sh
personal=/Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08
work=$(mktemp -d /private/tmp/pawko-live-public.XXXXXXXX)
bash "$personal/personal/evidence/task-9db13283055d/run.sh" \
  "$work/private-evidence" --protected-first "$work/public"
(cd "$work/public" && shasum -a 256 -c SHA256SUMS)
```

公用目录只有以下六个文件。`v1.nshpkg`、`v2.nshpkg`、`root.pub`、`capabilities.json`、`manifest.json`、`SHA256SUMS`。不传递私钥、批准、身份、信任库、会话、草稿、操作输入、模型回复或权重。`private-evidence` 仅用于本机核对。新第三个参数只对 `--protected-first` 生效，省略时维持原清理流程。每次实际现场复跑现签，原包一致性以同一次发端启用和交接为范围。接收时按该轮清单检查当前证书时效，过期后另起一轮。

输出先经独立 NSH CLI 用同轮公开根分别验签，再只读逐字节比对原签包、SQLite 候选包、已启用摘要和每版两条健康启动记录。Headless 启动前已将宿主准备的包与原签包逐字节核对，也将验签提取的源码与构建 JS 比对。输出阶段逐文件核对复制结果并复验清单摘要，公用目录不包含该本机状态或日志。

## 现场结果

成功轮只运行一次完整实验首发加改版。初版模型两答一纠错，首答因总额图形被拒，18.53 秒，第二答 25.75 秒。改版首答 22.11 秒。两版各启用一次，合计两次独立模拟批准。四个 Headless 进程使用同一安装的 SQLite。实际键入 300 元和车费 0，初版拖动后为 93.10／103.45／103.45 元。改版先保留输入，应用儿童半份后显示 120／120／60 元，拖动后为 115.39／115.38／69.23 元，总额均为 300 元。两次换进程重开分别保持 8 和 10 次累计草稿写入，补写均为零。

| 版次 | 模型进程 | TSX／离线检查构建／签名与宿主验签 | 启用阶段 | Headless 操作／重开 |
| --- | --- | --- | --- | --- |
| Build 1 | 46.522 s | 70／467／11 ms | 100 ms，模拟丢回执后只读核对并显式恢复 | 1,340／56 ms |
| Build 2 | 24.324 s | 58／247／11 ms | 106 ms | 708／52 ms |

公用的 `v1.nshpkg` 为 2,907 字节，SHA-256 `f4ed1b5f6e1b845bca13458ab04acd2c04231136fd8c527e6825b48d30ac7977`。`v2.nshpkg` 为 3,001 字节，SHA-256 `b3164623067cc2ee521c982c3555d2f2c4ad583cabeb891aa33f2ddc15e43ad2`。两条独立 `nsh verify` 均返回有效，计时器均显示 `real 0.00` 秒。测试证书窗口为 2026-12-30 21:31:47 至 22:32:47 UTC，输出校验时刻为 21:33:16 UTC。官方 CLI 打印的模块签名身份与整包文件 SHA-256 分列。

Cargo 锁定离线依赖，NSH 编译容器禁止网络和拉取，缓存模型仅使用各轮独立回环。构建、执行和独立验签禁止 Java 工具运行。依赖树、直接链接、进程映射、符号、字符串及产物扫描无 Java／JVM／JNI 命中。公用目录逐项确认只有六个只读常规文件并再次核验摘要。本轮临时签包、安装、目标目录、公开包、临时根与副本均已清理，保留固定输入、缓存和既有改动。 [公用文件与 CLI 核对](observed/public-check.txt)

## Android 接收边界

- **隔离独立候选**。固定 `7ff442fe1b305dc49509b975845a50b335e9bd8a:androidTest/nsh-rust-appview/prepare_travel.py` 将来源固定到旧 `6a87eae56ce4` 及其响应清单，现有入口需要识别新现场清单并核对这次的根、源码、能力、包摘要和当前时效。随后由目标隔离安装使用自己的预览、恢复票、显式批准及启动健康核对。旧 AVD 分账仅证明同源码另签材料的独立候选路径。
- **对话首次交付**。签名包只带页面内容、能力声明及签名。Android 侧仍需在本地可信空安装上建立该端请求及生成结果绑定，完成独立批准、可持久核对的 Head／回执、首次启用与启动健康接线。发端的实验批准与恢复状态属于原安装。本轮仅执行个人 Headless，未改动 Android 或运行其设备。

包内调用仍为 `pawko.split.open` 和 `pawko.split.update`。`total/fixed` 为整数分，返回 `{inputs,amounts}`，金额按成员 ID 数据顺序返回，卡片显示顺序独立。 [字段及输入对照](../task-7584ee6e8fef/RESULTS.md#android-宿主预期) · [个人首次启用契约](../task-824e719fbdc2/RESULTS.md)

## Android 指定证据索引

- **N03，`7ff442fe1b305dc49509b975845a50b335e9bd8a:docs/ANDROID_N03_ISOLATION.md`**。同一 AVD 的两个测试 APK 使用同一份旧交接现签 build 1，双向跨 UID 读库失败。相同输入结果一致，单独修改后各自换进程仍读回本地值，写入计数保持 5 和 8，对侧指纹不变。未覆盖配对换机、实际系统身份、同步和真机。
- **N05，`f64b8a8b8849deb6718fd32ecc3e09893f7cfede:docs/ANDROID_N05_COPY.md`**。AVD 同页模拟撤权及重开后零新增、零改写。正常复制、同页迟到及跨进程丢回执三组各实际写一份。跨进程仍待核实且无再写。私有相册已完成回读与另存回执分列。正式目录授权、真实故障、持久外部回执及真机未覆盖。

本轮仅从 Git 对象查验两份报告、轨迹和入口语法。 [个人验收索引](../task-dbc0aa779ab8/ACCEPTANCE.md#current-acceptance)
