# Pawko · 旅行工作台

Pawko 在本地处理旅行相册和清单。Rust 实现业务和权限边界，NSH 提供相册、任务与对话界面，平台宿主负责系统入口和授权。当前为本地开发阶段。

## 离线构建与测试

安装 Rust stable、just 和 C 编译器。Cargo 需要预先缓存锁定依赖。

```sh
just native
just native-test
just native-example
cargo test --offline --locked --manifest-path personal/shared/Cargo.toml
cargo test --offline --locked --manifest-path personal/shared/Cargo.toml --features experimental-build-activation
```

- [共享相册库](shared/album/README.md)和 [Rust 宿主接口](shared/album/NATIVE.md)提供本机库、合成示例与回归。示例 HTML 写到 `build/native-album-example.html`。
- [个人共享库](personal/shared/README.md)提供分账、草稿、授权和恢复逻辑。连续 N08 验收使用固定合成夹具、官方 NSH 工具及独立本机模型。见 [PR 1 验收与复跑](personal/evidence/task-6b1e4c0a9d27/PR1_RESULTS.md)。
- macOS NSH 静态宿主由 `tools/build-nsh-macos.sh` 构建，使用固定的官方 NSH 0.11.1 源码及 CLI。完整原生 App 和 Android APK 入口各在对应平台开发分支。Android SDK 提供系统入口、DEX 转换和 APK 签名工具。
- macOS 产品壳的 A 菜单栏、B 主窗口、C 伴随侧栏共用 `mac/Main.swift` 的同一进程状态；共享深色主题在 `shared/theme/mac.json`。设置 `NSH_SOURCE`、`NSH_BIN` 和离线 Cargo 缓存后运行 `just build-pawko-main`、`just build-pawko-companion` 与 `just mac-shell-test`，详见 [Mac 壳层说明](docs/MACOS_SHELL.md)。
- `tools/model.py` 仍可启动自行准备的回环模型。输入布局为 `runtime/tools/server/server-omni.cpp`、`build/bin/llama-omni-server`、`weights/MiniCPM-o-4_5-Q4_0.gguf` 及上游权重子目录。启动器校验回环绑定。

[原生能力验收](docs/V09_60_ITEM_EVIDENCE.md) · [首版历史验收](docs/ACCEPTANCE.md) · [贡献说明](CONTRIBUTING.md) · [安全问题](SECURITY.md)
