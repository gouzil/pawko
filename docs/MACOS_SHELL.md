# macOS 产品壳

`mac/Main.swift` 在同一进程内提供三个入口：A 系统菜单栏 `NSStatusItem` 展开面板、B 主窗口、C 伴随侧栏。A/B/C 读取同一份任务、选中项、对话和语音状态；收起窗口只隐藏窗口，静音只改变语音状态，不改变任务代次或暂停任务。业务任务与对话仍由 NSH 页面承载，Rust 路由与权限逻辑不变。

## 构建与测试

NSH 静态宿主使用固定的官方 NSH 0.11.1 源码与 CLI。设置 `NSH_SOURCE`、`NSH_BIN`、离线 `CARGO_HOME` 后运行：

```sh
just build-pawko-main
just build-pawko-companion
just mac-shell-test
just window-test
```

`just mac-shell-test` 使用合成任务、合成渐变封面和本地窗口，不调用模型、麦克风、网络或真实账号；`--shots` 只在显式传入时调用系统窗口截图。`window-test` 使用受控窗口检查系统取窗授权与单次使用边界。

## 主题

共享主题文件 `shared/theme/mac.json` 提供 NSH 的深色令牌：`#202021` 纸面、`#242426` 主区、`#19191bd9` 侧栏、`#ffae72` 高亮、`#ff9b55` 主操作、`#60d5a0` 成功状态。Swift 壳层的字体、圆角与间距在 `mac/PawkoTheme.swift` 中保持同一组值。

## 边界

本轮只补正式壳层和共享主题，没有重做 `shared/task-ui`、`shared/conversation-ui`、`shared/album-ui` 的内部页面视觉，也没有改个人生成页。设计图中任务卡图标、单项暂停按钮、聊天气泡、相册封面叠字/缩略图带仍由共享页面后续实现。真实系统目录授权、正式鉴权、真实照片、真实麦克风/扬声器、模型、双端真机与多桌面/全屏行为均未验证。
