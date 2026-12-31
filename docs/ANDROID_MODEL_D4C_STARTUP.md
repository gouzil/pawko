# Android 无界面模型页：启动票据与控件事件

固定输入：本分支 `0ba6030`；共享个人应用 `c0d0609ef890afa8d994de798999c9b72d0ab82e`；官方 NSH 0.11.1 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`；制包方记录 `1f9d745`。模型轮材料位于只读目录 `/tmp/pawko-nsh-v08-exchange.2P0kbKov/model-d4c94dd59161`，两包和公开根 SHA-256 分别为 `41aaa8c98cf5d1dc5e35a2dc5435f428aff5fbc6a8cc68ece3e66ccd10ae4fa8`、`c042835de244c4adfaae0b97c3bb5aba8462ec5c20170597c5edec855dc087ae`、`2cf978ed0b2408a93b0de5c10f40be3a71b5954271728afabaea19f514fab0d5`。证书有效期为 2026-12-29 01:28:55–02:29:55 UTC，测试期间有效；过期后必须重新制备独立测试轮，不回拨时间。

复测入口，依赖仓库内已准备好的公开 crate 缓存、官方源码和独立模拟器；包或证书失效时脚本停止，不清除任何旧信任记录：

```sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-model-start-test.sh
NSH_SERIAL=emulator-5598 sh tools/nsh-native-album-1fa-reconcile-test.sh
```

每版使用不同全新测试安装，隔离测试根和身份。共享 `pawko_personal_trust::verify` 与官方包库分别验证签名、有效期、app `com.example.chat-split`、build 和精确的 open/update 能力；两份验签提取源码均逐字节等于本轮 bundle。包、根、源码和 bundle 摘要均由脚本先行核对。此验证和本轮 NSH 引擎运行未重新调用模型，模型实际生成和手写转译依据是制包方 `1f9d745`，不算手机生成或构建。

每个测试安装通过合成用户明确测试批准：独立会话 `ExclusiveHost` 调用 conversation.enqueue、preview_candidate、prepare/resume_recovery，`begin_start` 返回前提交 pending，再将已校验的同一包交给官方引擎；没有把页面文字用作启动健康回执。原生无界面宿主没有可证实的系统窗口健康观测，因此没有调用 `finish_start(Healthy)`。页面退出后，另一测试会话用旧 lease 提交 Failed 被拒；进程重开观察 Unconfirmed，重复原 attempt 和新 attempt 都被拒。这里是受控正常进程退出、同机独立测试会话，并非断电或 OS 授权。重复 **begin** 已拒，成功健康回执后再重复的情形未测。

在 Android 15 arm64 隔离模拟器原生 shell 与 macOS 断网 sandbox 中，build 1 新测试安装的实际页面 HostChannel open 经 `dispatch_json`/Rust 返回 10000/10000/10000 分；build 2 的独立新安装返回 12000/12000/6000 分。`Ready` 和对应文本均由 NSH `MountBatch` 输出，并未画到真实窗口。版本之间没有共享安装或票据：共享旧接口跨版本回调存在已知风险，正式动态加载关闭，待共用层修复和联测。未做改版覆盖旧安装或输入继承。

build 1 的另一全新安装中，测试驱动从 `MountBatch` 找到唯一可用、角色为 Adjustable 且带 decrement action 的各参与人 Slider，通过官方 `EngineControl::dispatch_event` 派发模拟无障碍动作，逐次等待页面真实 `split.update` HostCall 和 Rust 返回：

| 控件阶段 | 权重 | Rust 金额（分） | 对应图形 Frame 宽度 |
| --- | --- | --- | --- |
| 成人A | 5/10/10 | 6000/12000/12000 | 93→56 |
| 成人B | 5/6/10 | 7143/8571/14286 | 112→80 |
| 儿童 | 5/6/7 | 8333/10000/11667 | 133→109 |

最后经 Rust 回读持久的测试草稿为 5/6/7。它是模拟无障碍动作和引擎挂载属性，不是三次手指拖动、真实屏幕或真机触摸。另一全新安装在真实 update HostCall 到达后、dispatch 之前撤销测试读取授权 `draft.read`；Rust 拒绝，页面收到 `Update denied` 挂载文本，未交付结果且 drafts 行数为零。用户设备身份、系统权限、真实撤权和并发中的已提交写入均未验证。

Android shell 的标准流先重定向到本轮私有目录，进程关闭继承描述符，并用 seccomp 阻断套接字创建、连接和发送等调用，实际 socket 调用返回 EPERM；这不是通用应用沙箱。构建使用 native rustup、离线独立 target、禁 wrapper/增量，并在拒绝网络及 Java 工具进程的 macOS sandbox 执行。官方引擎/宿主未加载旧 NSH 视图、JNI 或正式根。APK、实际 UI、真机、正式启动健康、改版重开及旧票据跨版本保护均未验。

# 相册只读恢复：ReadPermit

固定 `1fa23984e73c74c45d36aebc3e9d697c980d3cdb` 的共享 Rust 用例在 macOS 和 Android 15 模拟器原生 shell 中分别通过：运行期停用或旧票据在读取前拒绝；回读中或检查点后模拟撤权不交付回执；具备独立恢复授权后无需重新读取素材，只读取已有加密测试结果一次，重复核对拒绝且没有新增写入。共享 NativeAlbumHost 检查 ReadPermit 绑定的任务、操作和摘要。测试密钥、任务、权限及会话均为合成，尚无 Android 生产调用方、真实目录/撤权或真实平台密钥证明。
