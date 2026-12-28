# macOS 三入口隔离回归

在独立源副本、构建目录、应用标识和测试身份中，以 NSH 0.11.1 官方源码及 CLI、原生 rustup、独立 Cargo target、关闭 rustc 包装器构建。`tools/test-nsh-mac.sh` 构建测试包并运行真实 AppKit 窗口及内置 NSH 相册控件；关闭模型，使用合成数据，不请求麦克风或屏幕权限，不启动配对。测试包成功后以同一隔离数据新开进程解锁；正式配置另行构建和签名检查，未启动。

本轮修复任务重排后按任务身份保留选中，任务消失时回退首项；登出清空输入不再为下一身份启动草稿保存；主窗口显示与菜单和侧栏相同的语音会话操作，过期的静音或继续意图不反向执行。相册选择、提交和授权仍走既有 Engine 与 Rust gate，正式动态加载关闭。

| 项目 | 构建及隔离验证 | 真人与双端缺口 |
| --- | --- | --- |
| M01 | 正式配置和测试包构建；测试窗口验证首页无输入框、宽窄切换、任务重排、切页、过期页面和任务消失；实际测试包收起后重开。 | 人工布局、辅助技术、不同系统和分辨率未验；非相册界面仍是原生回退，不是完整统一 NSH。 |
| M02 | 测试包由 NSH 选第二张，收起 B，在 A 重复确认，重开 B；实际加密结果回读且只写一次。 | 真人图片和本轮双端真机未测。 |
| M03 | 合成对话拆任务，C 切换主子草稿、检查原话和模拟语音归属；更换隔离身份后无前身份会话，再解锁及另起进程恢复。 | 未测真实语音、双端会话；主对话尚非统一 NSH 页面。 |
| M04 | 仅测试中模拟已开启状态：B 静音后 A 显示继续、C 显示静音，B 结束后 C 控件禁用；纯状态断言拒绝过期按钮意图。 | 未开麦或播放；真实收音、继续、资源释放及其他应用切换未测。 |
| M05 | 既有合成任务和共享控制路径保留；未在本轮重新验证真实声学打断。 | 缺访谈和地图执行器；真实打断、定向暂停及设备回执未测。 |
| M06 | 隔离 AppKit C 按需打开关闭、主子草稿切换通过；未调用屏幕采集。 | 人工并排、焦点、遮挡、多桌面和全屏未测，未修改或核验系统授权。 |

复现时参考 `MACOS_NSH_V08_ACCEPTANCE.md` 的固定源码与 CLI，设置 `NSH_SOURCE`、`NSH_BIN`、独立 `CARGO_HOME` 和 `CARGO_TARGET_DIR`，以原生 rustup 的 cargo/rustc 并清空 `RUSTC_WRAPPER`、`RUSTC_WORKSPACE_WRAPPER`、`CARGO_BUILD_RUSTC_WRAPPER`，在独立检出运行 `sh tools/test-nsh-mac.sh`。同一独立目录执行 `java -Djava.awt.headless=true -cp build/classes:build/resources pawko.DesktopSessionTest` 检查隔离存档和过期语音意图；`make mac` 通过专用 `PAWKO_MAC_DEST`、`PAWKO_MAC_IDENTIFIER`、`PAWKO_MAC_DATA_HOME` 和 `PAWKO_MAC_DISABLE_MODEL=1` 单独构建正式配置。
