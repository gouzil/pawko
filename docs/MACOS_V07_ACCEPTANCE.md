# macOS 第 20 章独立验收记录（未完成）

基线：`2060c2df136ff5cb6af89847ebbd428ebe428b56`。本记录只覆盖此分支，不代表发布验收。现有任务核心和主窗口是 Java/Swing；本分支复用其相册、语音和回执能力，新增系统菜单栏与 AppKit 伴随窗口。没有 Rust 共享核心或原生三栏主窗口。访谈转写和 Android 地图执行器不存在，未用演示任务冒充。

| 编号 | 构建 | 隔离模拟／本机交互 | 真实录放 | 双端实测 | 结论与未覆盖 |
| --- | --- | --- | --- | --- | --- |
| M01 | 通过，见下方隔离构建 | 部分：自动测试验证首页输入框隐藏、任务选择、主窗口收起及菜单栏恢复；侧栏按需启动 | 不适用 | 未测 | 主窗口仍为 Swing，未实现原型三栏，也未完成尺寸及无障碍人工检查。 |
| M02 | 同上 | 部分：隔离夹具选第二张，菜单项由测试程序连续触发，待确认清空，审计仅一次，解密回读产物确认第二张；核心另测并发、重启与不同身份拒绝 | 不适用 | 未测 | 未进行人工菜单操作或真实照片验收；回读是内部加密产物，不是外部另存文件。 |
| M03 | 同上 | 部分：自动测试主对话和任务草稿各自保留、侧栏编辑后关闭保留，以及主对话原话；任务通过测试夹具建立 | 未测 | 未测 | 原话和草稿仅本次解锁会话留在内存，未持久化；侧栏打开时须先收起才能切换对话。未验证从真实主对话拆分任务及语音归属。 |
| M04 | 同上 | 部分：菜单栏和侧栏接入静音、继续、结束；既有 scoped 检查使用合成音频帧，未覆盖这三个入口的真实音频生命周期 | 未测 | 未测 | 未连接模型或开麦；静音、继续、结束以及资源释放需真实录放验收。 |
| M05 | 同上 | 部分：核心拒绝无明确目标的语音暂停；D04 和 scoped 使用模拟模型／合成帧检查停播与任务继续，D08 检查未收到停止回执的状态 | 未测 | 未测 | 访谈转写和地图执行器缺失，无法证明指定访谈暂停而其他真实任务不受影响；没有声学插话计时。 |
| M06 | 同上 | 部分：AppKit 侧栏由隔离 UI 测试启动并关闭，通信仅使用父子进程管道 | 未测 | 未测 | 未更改或检查屏幕授权，未做并排、焦点、遮挡、全屏或多桌面人工测试。 |

首次相册路径的自动证据：`DesktopTrayTest` 使用临时用户目录和测试照片，在窗口选择第二张、收起窗口、通过本进程系统菜单触发两次确认、恢复窗口，断言待确认清空、写入次数为一且结果回读正确。`DesktopReviewTest` 单独检查并发确认、确认后封面不可修改、重开存档与跨身份拒绝。测试使用系统菜单的程序化事件，不等于人工操作。

## 复现

以下命令只构建本工作树中的隔离副本；模型明确禁用，数据目录也与正式应用分离。构建不会启动应用、连接模型、访问麦克风、录屏或配对设备。

```sh
PAWKO_MAC_IDENTIFIER=local.pawko.v07.isolated \
PAWKO_MAC_DEST=build/mac-v07 \
PAWKO_MAC_DATA_HOME="$PWD/build/v07-data" \
PAWKO_MAC_DISABLE_MODEL=1 make mac
make core
java -Djava.awt.headless=true -cp build/classes:build/resources pawko.DesktopReviewTest
java -Djava.awt.headless=true -cp build/classes:build/resources pawko.Regression
java -Djava.awt.headless=true -cp build/classes:build/resources pawko.Acceptance
```

以下自动 UI 测试会打开和关闭自己的窗口与菜单栏图标，使用独立临时身份和夹具；不采集其他窗口、录音、播放或访问模型。测试专用侧栏命令仅在 `PAWKO_TESTING` 编译时存在，正式构建不包含。

```sh
swiftc -DPAWKO_TESTING -swift-version 5 -target "$(uname -m)-apple-macosx15.2" mac/Companion.swift -o build/PawkoCompanionTest
java -Dpawko.companion="$PWD/build/PawkoCompanionTest" -cp build/classes:build/resources pawko.DesktopTrayTest
```

本次构建采用隔离 bundle 标识、输出、数据路径并禁用模型；没有启动打包应用。自动测试使用临时用户目录，没有连接默认 42616 服务，也没有改动网络设置。`Regression` 的 D01–D08 和 `Acceptance` 的 scoped 检查是模拟或局部检查，不构成设备验收。

## 仍需完成

- 原生三栏主窗口、原型尺寸与可访问性检查，任务记录与完整主子对话；引入真实共享 Rust 状态并完成跨语言对接。
- 完整的对话历史与草稿持久化、侧栏打开时跨任务切换、任务拆分及语音会话归属；测试中尚未验证真实设备间状态同步。
- 在隔离测试副本上由本人明确开启权限、麦克风和音频输出后，检查收起、静音、继续、结束和插话；使用本人可控制的独立模型服务，避免连接现场服务。
- 具备真实访谈转写和地图执行器、隔离配对 Mac／Android 后，逐项核查 M03–M05 回执和真实执行；M06 由本人在独立会话中检查屏幕授权关闭、并排和多桌面。需要本人操作时先协调，不借用现有验收实例。
