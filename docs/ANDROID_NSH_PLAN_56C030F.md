# Android 15 结构化分账包的隔离验证

记录日期：2026-12-28。本次测试的是 `56c030f56648bc7c03c42c4f1a0917ff4c78bc51` 交接的新两版包，不是此前 `split-interaction` 手写分账样例。制包方描述为模型生成结构与改版，TSX 转译、分账计算及保存逻辑由人编写；本机没有重新生成、重签或重建页面，也没有把 TS 计算说成 Rust 计算。

## 输入与隔离

独立计算的完整文件 SHA-256 与调度员提供的值逐项一致：build 1 `21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8`，build 2 `e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156`，公开测试根 `dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca`。官方 NSH CLI 0.11.1 对两个原包验签均返回 valid，分别报告 `com.example.pawko.planexperiment`、`1.0.0`、build 1 和 2；声明最低运行时为 0.11.1。包头声明网络 hosts/http、文件读写和进程环境/执行列表均为空，clipboard、进程退出、openUrl、picker 和 statusBar 为 false；包内为已签名的 `bundle.js` 源码，不声称是该运行时的预编译字节码。

本项在独立 Android 15 API 35 arm64 模拟器以独立测试包 `local.pawko.nshplan2` 运行，原 `local.pawko.nshsplit`、先前信任库及 `split-interaction` 未覆盖或清除。测试 APK 不含 `.nshpkg`，清单未申请任何 Android 权限。测试通过 ADB instrumentation 一次性注入原包与公开测试根：仅为测试导入，不是真实下载。宿主先在应用私有目录暂存，核对摘要、应用 ID、版本、build、声明和能力白名单，经官方 `NshTrust.openPackage` 验签后才原子移动至该测试身份的私有缓存并运行原包；重启测试不再输入包或根，从该身份私有缓存和本地测试根重开。两名合成测试身份有独立缓存、存储和 NshTrust 目录，身份映射由测试宿主控制，不是正式 Pawko 登录。

`NshView` 显式授权上限 `{}`，禁用图片磁盘缓存，设置 16 MB 内存、512 KB 栈、1000 ms 加载、100 ms 调用和 1000 节点上限。测试宿主在解析声明时对添加额外 host 方法或 network host 的两种合成声明拒绝，未运行这些声明；原包的网络、文件、进程声明为空。测试没有触发真实网络/文件/进程调用或资源耗尽，不能将这些配置当作完整运行时拦截及限额生效证明。

## 实际操作与观察

金额单位为元，顺序为 Alice / Bob / Child。通过 Android 原生触摸事件拖动各自滑块，以无障碍树读取金额并逐次断言总额为 300 元。

| 操作 | 实际金额 | 总额 |
| --- | --- | --- |
| 测试身份 A：build 1 首帧 | 100 / 100 / 100 | 300 |
| 拖动 Alice | 60 / 120 / 120 | 300 |
| 拖动 Bob | 75 / 75 / 150 | 300 |
| 拖动 Child | 88.24 / 88.23 / 123.53 | 300 |
| 导入并运行 build 2，同一身份 A | 88.24 / 88.23 / 123.53 | 300 |
| 全新测试身份 B：build 2 | 120 / 120 / 60 | 300 |
| force-stop 后新进程，从 A 的私有缓存重开 build 2 | 88.24 / 88.23 / 123.53 | 300 |
| 新进程从 B 的私有缓存重开 build 2 | 120 / 120 / 60 | 300 |

因此 build 2 的半份规则在全新身份显示 120/120/60；升级身份 A 保留的是三个滑块实际修改后的值，未用新默认覆盖。测试脚本确认页面标题分别为 `Travel Split` 和 `Travel Split (Child Pays Half Adult)`，以及官方验签结果的包 ID、版本和 build。该次观察中从缓存重新验签与显示首帧分别为 build 1：1 ms / 306 ms，build 2：1 ms / 56 ms，新身份：0 ms / 57 ms，进程重开 A：0 ms / 295 ms；这些是单次模拟器计时，不含模型生成、构建及初始导入验签。

## 复测与边界

```sh
NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar" \\
NSH_PLAN=/tmp/pawko-nsh-v08-exchange.2P0kbKov/plan-d8e6357c \\
NSH_SERIAL=emulator-5598 sh tools/nsh-android-plan-import-test.sh
```

脚本核对独立模拟器路径、官方 AAR 和三个输入摘要；若 `local.pawko.nshplan2` 已存在会拒绝覆盖，以保留既有测试信任和缓存。成功后也故意保留该独立测试包及数据；若要从全新状态重复，使用另一个独立模拟器，而不是清除现有信任。脚本没有启动配对、占用 42615/42616 或连接桌面服务；该 APK 无网络权限，重启阶段不再接收包和测试根输入。

未验证正式个人应用的认证与信任库、真正下载或正式跨用户数据隔离、生成中的手机本地模型、待构建草稿及恢复后唯一启用、真实麦克风与真机。上述成功是独立测试宿主在模拟器中直接运行原始签名包的证据，不代表完整 N01–N08 或 Mac 原生客户端双向接力验收通过。
