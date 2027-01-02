## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `726405582dd5cf191dfdb30abc6b10e24b047a75`（2026-12-29 12:44:43 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# N08 Mac 同一候选的 AppView 复测

只读输入与共享 Rust 使用本地固定提交 `8fbe619d3108151d3fc119102bb8379cc75bfb9c`。沿用原签名，没有重签、替换脚本或调整系统时间。独立临时安装为三个进程共用同一用户、设备、应用标识、安装目录及原测试根，每个进程创建一个真实 Mac AppView。测试绑定只在本地隔离例程中，正式动态加载保持关闭。

## 材料与时间

- root.pub SHA-256 `e747cdde2af121e8b30aeaaae98d66fed83ed659e2f3dc8a80616001ef7ef8bd`
- v1.nshpkg SHA-256 `3c00b24a51b040e88467d0d720b5ec36ce5040870961e4a191f63ed1062a08ec`，com.example.n07.healthy，version 1，build 1，UTC 2026-12-29 04:19:41 至 2026-12-29 05:20:41。
- v2.nshpkg SHA-256 `d1aaa7ce70968447b1ec94810ca0fd6f23e9f885bffd7c4b69182f0ce5fb1b53`，com.example.n07.healthy，version 2，build 2，UTC 2026-12-29 04:20:05 至 2026-12-29 05:21:05。

两版只批准 pawko.split.open、pawko.split.update，网络、文件、进程、剪贴板、系统选择器、打开链接及其他声明均无可用能力。官方 CLI 单独验签；宿主先用正式共用 verify 校验应用、能力、运行时、系统时钟和同根签名，逐版固定源码散列，安装及升级由受信宿主按队列、预览、单独测试批准、恢复、启动票据与同会话健康回执串行执行。重新打开的包和候选原始字节逐字节一致，再按 NSH 引擎自己的类型对同一份字节验签，Bundle::from_package 后由 AppView.load 直接装入。在本机字节码标识不匹配时运行包内验签源码。未用解包的 JS 启动。

测试宿主先以独立的无能力合成 bootstrap 项初始化官方空信任记录，该次引导根随临时对象释放。后续候选、恢复、启动和引擎验证只使用这一轮公开根，两个候选在执行前均经正式当前时间检验。第一次把 v1 提前记为已接受导致队列报 base version or trust state mismatch，AppView 未启动；随后用项目已有的授权首次初始化流程重新建立全新安装，先初始信任再按真实版本流程推进。未复用失败安装。

## AppKit 和 Rust 验收

1. v1 无草稿，NSH Ready 与三个 100.00 均出现。对应用自身 AppView 中成人 A weight 控件执行 decrement，结果 9/10/10，93.10、103.45、103.45 元。通过测试宿主改名按钮调用 rename_draft，核对输入、来源未变，宿主标题为“合成同行人分账”。
2. 原安装下一进程批准并加载 v2，验证上次标题和原输入，检查界面及健康回执。仅操作真实 Equal weights 滑杆，从 9 减至 8，三人权重 8/8/8，合成总额 300.00 元不变，均为 100.00 元。
3. 再次退出并重开同一安装，v2 结果、标题、草稿及三项金额一致。SQLite 触发器自首次打开累计为 0、1、2、3、3，包括 v1 写草稿、改名和 v2 滑杆各一次；重开无新增草稿写。实际窗口标题由宿主通过受权草稿读取获得，页面内签名文案保持原包内容。三进程均验证 sentinel 文件拒读、环回连接被拒、专用应用容器，最后一次回读后仅移除本测试创建的随机安装目录。

## 复测命令

在隔离 Mac 桌面及原证书共同有效的窗口内执行。绝对路径指向本轮新建的私有构建目录、已缓存锁定依赖的隔离 Cargo 目录、官方 0.11.1 源码和二进制、原生工具链。过期须拒绝，不能靠当前 CLI 离线签名成功继续加载；需要新批次须独立交接固定摘要、根、证书和新安装。

```sh
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$TEST_HOME" \
  PAWKO_VERSION_TEST_ROOT="$BUILD" PAWKO_SPLIT_CARGO_HOME="$CACHE" \
  PAWKO_VERSION_SOURCE="$CANDIDATE" NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" \
  RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" sh tools/test-mac-n08.sh
```

本轮复测原包来自个人组 observed/success。控制动作是应用内自动化 AppKit 辅助功能操作及原生按钮动作，未申请系统辅助功能权限。App Sandbox 与签名为本地调试设置，测试同意、账户、安装根和任务作用域为合成。模型在上游提供受约束结构，转译和控件代码为手写。没有重新推理、开放生产安装、使用真机、跨端传输或验证系统级身份与可信防回滚。

## 去路径实测回执

```text
N08_CLOCK 1 2026-12-29T04:19:41Z 2026-12-29T05:20:41Z 1798519316
N08_CLOCK 2 2026-12-29T04:20:05Z 2026-12-29T05:21:05Z 1798519316
valid: com.example.n07.healthy 1 (build 1), release key 05a983d64f82164c, sha256 d08ca34d38dde753cfc5c4bdf76bb0ef32e1c3a33e66bc1742e73d156c6cfa83, 0 assets, bytecode for another runtime (the source runs)
valid: com.example.n07.healthy 2 (build 2), release key 05a983d64f82164c, sha256 c8ab46869af2d75f9646ac8454ea7c92f9593346535dac4a62b8ae8e4d9b447e, 0 assets, bytecode for another runtime (the source runs)
phase first exit 0
N08_VERIFIED build=1 runtime=0.11.1 source=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 now=1798519384 host_only=open,update
N08_VERIFIED build=2 runtime=0.11.1 source=f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5 now=1798519384 host_only=open,update
N08_VERIFIED build=1 runtime=0.11.1 source=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 now=1798519384 host_only=open,update
N08_READBACK phase=0 weights=[10,10,10] amounts=[10000,10000,10000] total=30000 writes=0
N08_READBACK phase=1 weights=[9,10,10] amounts=[9310,10345,10345] total=30000 writes=1
ISOLATION_PASS
N08_APPVIEW_HEALTH step=first visible=true ready=true
N08_CONTROL 成人A weight decrement
N08_V1_RENAME_PASS
N08_PROCESS_CLOSED first
phase upgrade exit 0
N08_VERIFIED build=1 runtime=0.11.1 source=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 now=1798519385 host_only=open,update
N08_VERIFIED build=2 runtime=0.11.1 source=f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5 now=1798519385 host_only=open,update
N08_VERIFIED build=2 runtime=0.11.1 source=f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5 now=1798519385 host_only=open,update
N08_READBACK phase=2 weights=[9,10,10] amounts=[9310,10345,10345] total=30000 writes=2
N08_READBACK phase=3 weights=[8,8,8] amounts=[10000,10000,10000] total=30000 writes=3
ISOLATION_PASS
N08_APPVIEW_HEALTH step=upgrade visible=true ready=true
N08_UPGRADE_TITLE_INPUTS_PASS
N08_CONTROL Equal weights decrement
N08_EQUAL_SLIDER_PASS
N08_PROCESS_CLOSED upgrade
phase reopen exit 0
N08_VERIFIED build=1 runtime=0.11.1 source=6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9 now=1798519385 host_only=open,update
N08_VERIFIED build=2 runtime=0.11.1 source=f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5 now=1798519385 host_only=open,update
N08_VERIFIED build=2 runtime=0.11.1 source=f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5 now=1798519385 host_only=open,update
N08_READBACK phase=4 weights=[8,8,8] amounts=[10000,10000,10000] total=30000 writes=3
ISOLATION_PASS
N08_APPVIEW_HEALTH step=reopen visible=true ready=true
N08_REOPEN_PASS
N08_PROCESS_CLOSED reopen
```
