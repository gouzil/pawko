## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `bb55332db38de3e0bae0f6130e2384df05fadc2a`（2026-12-29 09:29:21 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# Mac 选图测试包的沙箱诊断

基线为 `c584a16`。实际检查原隔离 `PawkoTest.app` 的签名：ad hoc、无 Team ID、无 entitlement；不能称为启用了 App Sandbox 或已获得用户选取文件权限。系统的 `sandbox_extension_issue_file_to_process failed ... Operation not permitted` 只说明该扩展请求失败，不能将它直接等同于选图授权失败或成功。

使用独立 Swift/AppKit 探针和一个仅复制的隔离 `PawkoTest.app`，为副本签入且读取实际签名验证恰好只有 `com.apple.security.app-sandbox`、`com.apple.security.files.user-selected.read-only`；没有关闭沙箱或添加其他能力。沙箱探针未通过面板授权，尝试在自身容器外的新合成目录创建空文件被拒绝（EPERM），无沙箱对照探针在同目录可创建；这证明该次探针的外部写限制生效，不单凭签名断言所有宿主隔离均已验证。两个签名配置在通过 `/tmp` 路径直接执行时，不打开面板仅启动窗口也出现上述警告，打开面板并取消仍出现；说明警告并非本次选图确认回调触发，单靠添加最小 entitlement 不能消除它。随后对同一签名测试包使用 `samefile` 验证指向同一文件：通过 `/tmp` 执行出现警告，通过其 `/private/tmp` 规范路径执行未出现，两个包均成功完成面板取消；独立探针交替重复两次得到相同对照且外部写入始终被拒绝。因此本机的触发条件与启动路径别名相关，原测试驱动现使用 `realpath` 规范化测试程序和临时路径；这不证明系统扩展已成功签发，也不确定系统内部根因。通过 LaunchServices 启动两个探针返回成功，但未捕获应用自身 stderr，不能将其当成警告消失的证据。

重新签名的隔离 Pawko 测试副本成功启动，测试编译的真实 NSH 选图控件打开系统面板并取消，且 B/A/C、内存渲染和模拟旧回调的既有检查通过；规范路径下未观察到该警告。面板选择后生产路径仍在读 URL 之前拒绝，不进行 security-scoped 访问或真实写入，因此取消不能证明用户选择授权或访问释放。一次独立探针在系统面板开启时直接关闭父窗口，20 秒内未收到面板回调；改为 `performClose` 并在窗口 delegate 请求取消也超时，均保留为失败对照，不能当成关闭已验证。

实际系统选择和成功访问范围的释放未测：隔离测试未获系统选择结果，也未申请辅助功能或改变系统权限。可由本人使用下述脚本的手动模式，在隔离探针面板选择其中一张合成图，观察是否能够开始并停止 security-scoped 访问；探针只接受这两张测试图片，不读取素材。该探针不是 Pawko 业务页，不能据此声称业务页选图已通过；当前正式任务数据未接入，不得选择私人素材。窗口关闭时的系统事件、真实撤权、真人操作、真实录放和双端均未测。

## 复现

先用 `tools/test-mac-native.sh` 构建隔离测试 App，再设置 `PAWKO_NATIVE_TEST_APP` 为该次 `PawkoTest.app`，`PAWKO_SANDBOX_TEST_ROOT` 为全新的私有目录，运行 `sh tools/test-mac-panel-sandbox.sh`。脚本只复制测试包，生成唯一包标识，签入最小权限，使用隔离的两张合成图片和输出；验证签名中的 entitlement、探针容器外创建被拒绝、窗口与面板取消，以及测试副本的 NSH 既有断言；位于系统临时目录时还对同一副本比较别名与规范路径启动日志。如需本人参与探针，额外设置 `PAWKO_PANEL_MANUAL=1` 后运行相同命令，在系统面板选择显示的两张合成图片之一或取消；最多等待 120 秒。`PROBE_SCOPE_STARTED_AND_RELEASED`、`PROBE_SCOPE_UNAVAILABLE` 或 `PROBE_OUTSIDE_FIXTURE_REJECTED` 分别记录实际结果，不能预先当成已通过；该模式尚未运行。日志和失败产物保留于独立目录；不读取个人钥匙串、不调用 Java/JNI、不清理其他缓存。早期首次执行因 `codesign --entitlements -` 返回文本而非 XML 导致解析失败；脚本改用 XML 输出后通过。

## 共用服务状态

只读核对 `c38b0a840ac19715e7e829a304ff3deaadf02a83`：`ServiceStatus::effective` 是 `Option<bool>`；缺失观测是 `None`，有观测的空提供方为 `Some(false)`，选择与生效独立，禁用、远端或不兼容不可能本机生效。当前 Mac Rust 宿主和 NSH 相册没有调用该状态查询或展示的消费处，无需为测试另写业务界面；既有内存渲染仍是 `8d04adc` 的 C ABI，而非受授权 `AlbumRuntime`。没有本机可信服务生命周期观测，实际生效状态仍未知，生产导入与写入保持关闭。
