# 事项 100 · Android 隔离宿主本地交接

接续个人基线 `1c7e129fe64752220a0205d02c6e4a30261571b9`。交接提供**同源码离线复现和现签**，供 Android 隔离宿主按需生成新的短期测试包。

## 原件与复现对照

[现场成功轮](../task-9db13283055d/RESULTS.md)的公开输出目录已按原日志清理。本轮扫描本工作区 `personal` 与 `build` 下 174 份公开候选文件，未找到原两包或公开根的 SHA-256。原证书记录为 2026-12-30 19:32:04 至 20:33:04 UTC，覆盖本次初查时点。原件缺失是无法原样移交的原因。[现场清理记录](../task-9db13283055d/observed/verified-run.txt) · [本轮公开文件核对](observed/public-check.txt)

直接取成功轮 [初版](../task-9db13283055d/observed/verified/model-create.json)与[改版](../task-9db13283055d/observed/verified/model-revision.json)通过校验的原始响应。校验记录与原始回复 SHA-256，将原始回复重新交给原验证器，检查结果等于归档计划，再由同一版 `compile_chat_plan.py --travel` 生成 TSX。本轮不运行模型，也不编辑计划。复用原无网络 NSH 0.11.1 构建及 [既有 Android 隔离签包程序](../task-e5a64a8617dd/RESULTS.md#android-handoff)。签包程序只在临时副本中更新允许的源码摘要、现场包元数据和一小时证书窗口。

| 包元数据 | 模型结构和显示顺序 | 复建与现场的关系 |
| --- | --- | --- |
| `com.example.chat-split` 版本 `1`，build 1 | 旅行分账，成员 ID 顺序 `adult1/adult2/child`，权重 `10/10/10`，先总额再两位成人及儿童 | 通过校验的原回复、TSX、构建 JS、能力声明摘要一致 |
| `com.example.chat-split` 版本 `2`，build 2 | 旅行分账（新版），成员 ID 顺序不变，权重 `10/10/5`，布局为总额、儿童、成人 A、成人 B | 通过校验的原回复、TSX、构建 JS、能力声明摘要一致 |

| 文件 | 现场成功轮 SHA-256 | 本轮证明用现签 SHA-256 |
| --- | --- | --- |
| build 1 JS | `d0246f57d71a856ad3e276396780037c0e1abf8f63e6e08cd6d9ee2f200b7c06` | 相同 |
| build 2 JS | `e211fe3815eeb167bfd98af708ca596b1f275f30725223255a480ac790540794` | 相同 |
| `v1.nshpkg` | `aa1cb446521b63a570f16f0add6b3633d11caba3bddcdff9f11baa7acd359f53` | `4434887e7b8a97bd9fb689e266e5fe522a16dfafc67eb6c8a7932138320dfafd` |
| `v2.nshpkg` | `24870c4f79283689d3e8ed7b561d624d1c303522b591cb4f0a52457e23777f1b` | `25c8ec6a026703bd7557b470c1ba7114627dd38dac7d7bf3ad27d70e9316c863` |
| `root.pub` | `a651583302513189f6065ed546bd30df642a244482580a0c4109ff637c4ed4d4` | `a648cc08b0a3220dbc3727d2a8ba2d885d2aff7957653cb7c263defbe6f7ea50` |

两个包均按原包头的版本号和 build 号生成，使用一次新建的公开测试根及同一短期发行证书。独立 NSH CLI 以输出目录的公开根分别验签，签名内的源码字节与构建产物逐个相同。CLI 打印的验证身份与上表的整包文件 SHA-256 是两个字段。本轮证明用证书窗口为 **2026-12-30 19:40:36 至 20:41:36 UTC**（北京时间 12 月 31 日 03:40:36 至 04:41:36），在 **19:43:02 UTC** 再次检查输出时有效。[验签与复建日志](observed/replay.txt) · [本轮证明清单](observed/manifest.json)

## 按需交接命令

在同一开发机执行，`out` 指向新目录。脚本从原个人工作区归档指定提交的生成器、两份成功响应、离线构建命令和测试签包程序，使用既有 Cargo 缓存、NSH 工具、Linux ARM64 TypeScript 与本地容器镜像。工作目录由脚本另行创建，无需前一轮临时产物或任何模型文件。

```sh
handoff=$(mktemp -d /private/tmp/pawko-android-n01n02.XXXXXXXX)
out="$handoff/public"
bash /Users/gouzi/orca/workspaces/pawko/pawko-personal-nsh-v08/personal/evidence/task-7584ee6e8fef/run.sh "$out"
(cd "$out" && shasum -a 256 -c SHA256SUMS)
```

输出为 `v1.nshpkg`、`v2.nshpkg`、`root.pub`、`capabilities.json`、`manifest.json` 和 `SHA256SUMS`。使用同一次输出的两包、公开根和清单。每次运行都会生成新的测试签名，并在清单写明本次证书的生效时间、到期时间和验证时间。仓库中的 [SHA256SUMS](observed/SHA256SUMS) 只记录这一次实跑的证明数据。Android 侧收到新输出时按该次清单核对公开根、版本、整包摘要和当前时效。

## Android 宿主预期

两版能力声明字节相同，仅开放 `pawko.split.open` 和 `pawko.split.update` 两个宿主调用。请求是 `{total,fixed,ids,weights}`，`total` 和 `fixed` 均以分为单位；回执是 `{inputs,amounts}`，`amounts` 以 `ids` 数据顺序返回整数分。页面显示顺序由布局控制。旧三字段输入可由现有个人 Rust 适配器读取，旧调用省略 `fixed` 时保留已有车费；接收这两版新页面的隔离宿主要能处理本地可选 `fixed`。调用和持久化仍走既有页面授权。模型提供成员、初始权重和布局，NumberInput、车费控件、比例按钮、滑杆、图形和回调为人工生成器实现，金额和草稿读写由 Rust 处理。[个人页面适配器](../../shared/src/page.rs) · [现场回调](../task-9db13283055d/observed/verified/host.txt)

| 隔离验证动作 | 个人侧已有证据所示预期 |
| --- | --- |
| 空安装打开初版，实际键入 300 元和车费 0 | 30000 分、`fixed=0`、`10/10/10`，显示 100／100／100 元。包内默认值与键入回执分别核对 |
| 初版保存后，在同一安装独立批准并打开改版 | 保留 300 元、零车费和已保存的三等份，儿童卡片移到成人前 |
| 显式按下「应用新版分账比例」 | `10/10/5`，显示 120／120／60 元 |
| 拖动儿童比例，随后换进程重开 | 保持总和 300 元；个人侧拖至 `10/10/6` 时回执 11539／11538／6923 分。重开保留该版布局和已存输入，草稿无补写。Android 触控回调次数需在其隔离宿主实测 |

两次 NSH 构建运行于禁网络、无镜像拉取的既有容器。记录了容器内 NSH 进程、工具和产物检查，原生签包使用 Cargo 锁定离线依赖。构建、签包和验签进程、依赖、动态库、符号与目标产物核查未见 Java/JVM/JNI 运行链。实跑证明输出和工作目录均已清理，仓库保留合成输入引用、脚本与核对证据。签名私钥仅存在于签包进程内存，公开输出也无草稿库、个人数据、授权票或模型权重。

Android AVD、真机和 Mac 实窗本轮均未启动。实际 Android 加载、触控回调、平台授权及正式验收仍待验证。正式加载、联网和跨端输入保持关闭。
