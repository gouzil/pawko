# Mac 壳层合成实拍

截图由 `python3 tools/test-mac-shell.py build/PawkoMainTest --shots docs/evidence/mac-shell-20261231` 采集。输入是本地合成任务、合成渐变封面和合成对话，不读取真实账号、照片、麦克风或模型。

- `B-main.png`：主窗口三栏壳层与共享深色主题。
- `A-menu.png`：菜单栏展开面板；`NSStatusItem` 点击及面板锚定由 `mac-shell-test` 断言。
- `C-companion.png`：伴随侧栏壳层与 NSH 对话容器。

测试构建带 `PAWKO_TESTING`，正式 `PawkoMain`/`PawkoCompanion` 不含这些测试命令；正式二进制字符串检查见本轮报告。
