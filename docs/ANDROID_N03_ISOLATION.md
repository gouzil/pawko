# N03 Android 同包规则与独立安装

事项 103，Android 基线 `ca7d3c0fc089`。PRD v0.9 第 21 章 N03 还包含配对换机、授权数据更新及家庭成员访问。本轮限定同一份已验签分账页的规则复用和 Android 安装间的本地状态隔离。参考个人固定提交 `3096635a79ee` 的 `personal/evidence/task-c27104ec9971/RESULTS.md` 的两套安装对照。本轮用 Android [旅行分账现签入口](ANDROID_N01_N02_SIGNED.md)的 build 1，个人侧历史 build 2 证据单列。

## 材料、安装和复跑

按[离线现签步骤](ANDROID_N01_N02_SIGNED.md#离线复跑)执行固定 `6a87eae56ce4` 交接脚本，生成此次公开测试材料。按[专属只读 AVD 说明](ANDROID_P06_RESTART.md#复跑)启用本工作区的 `pawko_nsh_test`。Android 15/API 35 arm64，禁快照、无音频。SDK 0.11.1 固定 `9b9260c`。保留实际主机和设备的证书时效、官方 CLI 验签及 Rust 信任、能力、启动健康核对。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N03_PROBE=1 \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
```

两个临时 APK 包名分别为 `com.example.pawkosplitrustn03a`、`com.example.pawkosplitrustn03b`。APK 外层独立打包、签名，应用身份和数据目录分开。官方 DEX 与编译后的 arm64 Rust 宿主对 A/B 逐字节一致，内嵌页面包和测试公开根完全相同。两个测试安装都只获得隔离测试宿主原有页面权限。原 Android 普通预览、显式恢复、批准、健康回执与 SQLite 写入审计沿用，未增加输入导入、复制或同步入口。应用安装完成后再分别打开。检查命令在各自的 `run-as` 沙盒内取文件 inode、权限和摘要，未拉取或搬运数据库。

## 实窗和取证口径

系统 `input` 对实际 AppView 的金额字段和滑杆操作。驱动读取 Rust 回执及该页 UI，核对总额、车费、成员顺序、权重、各金额及累计草稿写入。每次显式打开核对控制包的前台窗、PID、安装 APK 摘要和当前 NSH 健康信号。用应用 UID、数据目录和 SQLite inode 区分安装。对侧的 SQLite、锁和信任文件摘要逐段比对，单端强停和重开只影响被选中的包。

| 操作 | 前台 PID | 总额／车费 | 权重 | 页面金额（元） | 累计草稿写入 |
| --- | --- | --- | --- | --- | --- |
| A 首开 | 4383 | 300／0 | 10／10／10 | 100／100／100 | 0 |
| A 手填并拖成人 A | 4383 | 275／1 | 9／10／10 | 85.04／94.48／94.48 | 5 |
| B 首开 | 4903 | 300／0 | 10／10／10 | 100／100／100 | 0 |
| B 独立手填并作相同拖动 | 4903 | 275／1 | 9／10／10 | 85.04／94.48／94.48 | 5 |
| B 单独改总额 | 4903 | 310／1 | 9／10／10 | 95.90／106.55／106.55 | 8 |
| B 换进程重开 | 5521 | 310／1 | 9／10／10 | 95.90／106.55／106.55 | 8 |
| A 换进程重开 | 5674 | 275／1 | 9／10／10 | 85.04／94.48／94.48 | 5 |

两包安装后 A 先写。B 首开前无进程和 SQLite 文件，两向跨 UID 读库均被拒绝。车费加三人分摊等于总额，键入途中各字符的回执也逐条保留。B 首开、同值编辑、单独修改和重开阶段，A 存储指纹始终一致。随后 A 重开，B 指纹保持。两端换 PID 后均只收到一条打开回执，沿用各自 APK、SQLite inode 及写入计数。

## 签名、进程和产物

[脱敏轨迹](ANDROID_N03_ISOLATION.trace.txt)保留签名包文件、源码、能力、公开根、外层 APK 及签名证书各自的 SHA-256。build 1 同源码新签，两端均用宿主内嵌的同一份签名包，通过官方 CLI、有效期及 Rust 信任校验。SDK 发现内嵌字节码对应其他运行时，由验签后的包加载其中源码。外层 APK 因包 ID 和独立测试签名而不同，未改变两端运行的分账规则。所有打开均为 Android 真实 NSH 窗口，批准、恢复票与输入为各自沙盒里的合成夹具。

两份 APK 均通过 v2/v3 验签，权限请求为零。DEX 由校验过的官方 NSH Android AAR 经 D8 构建，A/B 的 DEX 及 `libnsh.so` 均与各自打包输入逐字节一致。ELF 仅链接 Android 系统库。运行时四个 PID 均查到 ART 和 `libnsh.so`。构建采样见 Cargo、Rust、NDK、NSH CLI、Android 打包与签名工具，Java 用于官方 SDK 的 DEX 和签名步骤。依赖树保留 NSH Android 及其 JNI 条目，无自写 Java。外层测试包 ID 的占位警告保留。

## 首次失败和回归

首轮两个 APK 均已安装。A 的第一次金额编辑后，`uiautomator dump` 退出 255，驱动停止，B 尚未打开。修正仅对这个观测错误作有界重取，每次核对前台，丢弃失败采样，输入、保存和滑动均无重发。第二轮从全新双安装开始，完整通过。

随后关闭 N03 专用模式，原 travel 独立安装回归通过。输入 300 元和零车费，build 2 儿童卡前移并保留草稿，显式应用后为 120／120／60 元；拖动守恒，末次换 PID 后仍为 12 次草稿写入。两轮成功进程均退出 0。结束时确认三个专包及运行器临时目录缺席，关闭本轮专属 AVD 进程并清除私有现签材料和日志，保留 AVD、缓存与固定输入。

## 未验范围

仅验证同一专属 AVD 上并存的两个测试安装。配对换机、身份关联、真实逐项权限、同步、家庭列表／链接／缓存隔离、正式包和真机仍未验。本轮无个人输入、账目传输或存储迁移。
