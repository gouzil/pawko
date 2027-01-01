## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `b5c892ff2c52a640bbcd60d49f69e2a6b05580f4`（2026-12-29 09:09:55 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# macOS 原生会话与受控签名页：隔离证据

本记录基于 Mac 宿主 `b651f1c19f14e8af2a83a6203f1c66ea26d97c98`；不修改历史验收结论。生产动态加载与相册写入仍关闭，业务页面继续使用 NSH；本次未启动 Java 工具链。

## 固定签名页预检

测试材料的包、测试根、验签后 JavaScript 的 SHA-256 分别为 `4f2641bddd731c62502931b0db8932a3f0bfbf0670be1dacf153df3ffc7cc68e`、`6e0806d538a59179aa0b968ea5fbdf1dbee26cccd41c122a8d5f58d091ad400b`、`ea74372760e66592a8a7816f83184bf4f437822452e374671a70c13e2d6e4faa`，与独立交接一致。2026-12-29 09:02 左右官方 NSH 0.11.1 离线 CLI 验签返回有效，身份为 `com.example.pawko.planexperiment` 1.0.0 build 1。此为短效测试根，复测必须重新核摘要和有效期；不能回拨时钟或混用信任根。验签不代表测试批准、系统权限或启动成功。

现有宿主没有经过验证的独立受保护安装记录、逐视图系统隔离和签名包直接加载链；因此没有执行该生成页面，也没有执行 `begin_start`、`finish_start` 或声称 AppView 健康。测试 JS 仅为验签提取的受控字节；即便将来通过 `Bundle::source` 显示相同字节，也应与 AppView 直接加载签名包区分。实际页面交互、在途撤权、进程重开、真实模型以及真实系统授权均未验证。

## 会话拒绝对照

`tools/test-mac-native-session.sh` 从本地固定提交 `ebd10a591e8b97101a24c61bfd8102a1f2b071cd` 只读提取 `session.rs` 和 `policy.rs`，原生 rustc 编译隔离测试。测试宿主以互斥锁串行模拟会话复查和合成文件读写：缺授权绑定拒绝；撤权后旧会话拒绝；同身份、素材和范围重新授权并推进合成代次后旧会话拒绝、输入读取数和输出写入数均为零，输出不存在；新绑定会话可读取合成输入并写入一次；到期、独立版本不一致和切换身份拒绝，不改变文件。3 项测试通过，包含上游两项单元测试。合成代次和身份只用于测试，不是平台授权；新会话成功仅是受控测试动作，不是 Rust 写许可或平台相册导出。

复现（使用独立目录，保留运行产物）：

```sh
RUST_TOOLCHAIN_BIN=/absolute/path/to/native/rustup/toolchain/bin \
PAWKO_TEST_ROOT=/absolute/path/to/private/test/directory \
sh tools/test-mac-native-session.sh
```

初次执行因脚本编辑误改了 rustc 输出参数而失败；已修正，随后在新目录运行通过。此工具编译固定的会话、策略和 FFI 源文件与本地测试，并禁用 wrapper 和增量，不调用 Cargo 或旧工具链。

## 平台证据和缺口

当前原生宿主没有实现可向 `Authority` 证明的本机解锁会话、系统素材选择及撤销、有效期、可信不复用授权代次或独立防回滚版本。`NSOpenPanel` 选择结果、security-scoped URL、密钥保护、配对、路径、描述符和页面字段均不能单独替代这些依据；尚未对本机配置或实测 Keychain 保护及 App Sandbox entitlement。缺乏可复核依据时正式入口必须拒绝；真实选择与取消、系统撤权和重开仍未测试。

`9297ff7` 的 `pawko_album_render_fds` 默认构建先清空输出，在读取或解引用 fd 之前拒绝；本次使用固定 `9297ff7` 的原始 FFI 文件在无 feature 的独立 Rust 测试中调用：传入非空 fd 数组与无效非空地址均拒绝，输出置空，管道中的合成哨兵完整回读。测试为不触及的其他渲染和服务函数提供桩，未运行完整生产库或平台文件选择器。不得启用 `experimental-native-import`。现有 Swift/NSH 相册只接入 `8d04adc` 内存渲染，并非 `AlbumTask`、`Session`、受限写入或未知结果核对；新会话契约本身也未接入任务、写许可或恢复。真实导出、重复提交和 P03/P04、M01–M06 的未完成部分继续以既有进度记录为准；真人录放和双端真机均未测。
