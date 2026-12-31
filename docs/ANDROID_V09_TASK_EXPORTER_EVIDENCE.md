# Android v0.9 任务页和导出绑定

本项基于 v0.9 第 04、10、18、19、21、22 章，保留既有 50 项用例和 `ANDROID_RECONNECT_1A0A152.md` 的两轮记录。测试构建使用 Android 15 arm64 隔离模拟器、NSH 官方 0.11.1 AAR（SHA-256 `627bfdf9ad89263e30b08ebba48746d41b2d9ca1fb6eb99761e217f63fa0cbe6`）；共用 Engine 与相册 Rust 为 `82c71507b829c9f6c930b4868e336f9ac48cc33f`，任务页及 Rust `intent.rs` 为 `fb44f497e5a13c0626d8c83c43efd4c7d91b8556` 的只读构建输入。未合并共享分支，未改动原工作区。

Android 加入共用 NSH 任务页，原生任务入口、停止与相册入口保留。宿主从当前解锁 `Desk` 和 `Engine` 生成 task ID、设备、term、revision 和视图绑定的快照，列表只提供标题和 ID；详情只提供所选任务内容。每次状态变化更新代次，列表只授予 `tasks.snapshot`、`tasks.select`，详情只授予 `tasks.snapshot`、`tasks.action`；视图各有限额与独立缓存路径。共享 Rust 的 `valid` 和 `selected` 经 JNI 校验模式、代次、ID、索引及动作，页面只能执行当前安全的「选中」，该操作不授予写入权；其余任务动作暂继续使用原生入口，实际写入仍由 Engine 和共享 Rust gate 复核。模拟器正常锁定并创建另一合成身份后，旧视图校验拒绝，新身份任务行为空；这是独立测试身份，不是正式登录或双端身份核验。

`tools/nsh-android-task-page-test.sh` 在独立安装中实际加载共用页面，选择合成任务并核对零写入；JNI 正例、错误 ID、错误模式、错误动作、封面变化后的旧代次及关闭后的旧视图均验证拒绝。早期一次样例准备在 `SYNTHETIC_UNKNOWN` 失败，另一次旧标题与页面更新时序不一致导致 `TASKPAGE_SELECT` 失败；随后修复代次变更通知并按实际更新标题选择，重跑输出 `TASK_PAGE_JNI_PASS`。这不是 Agent 切换或完整 P03。

`82c7150` 的 Engine 在任务锁内持有实际 `Travel.Exporter` 对象，取其包标识、包版本、接口版本，在渲染前和实际写入前均调用 Android JNI；JNI 调用同版 Rust `services::album_exporter` 核对完整声明，再执行既有授权与 `authorize_write`/`recheck`。名称和版本不来自 NSH 页面；缺字段、未知包、错误接口或包版本、撤权均拒绝。切换实现会推进活动相册 revision，旧确认不能继续使用。实际配置中两种内置实现均为包版本 `1.0.0`、接口版本 `1`；当前实现为宿主所选的「画册」或「紧凑」，不表示 Agent 或调度已替换。

`tools/nsh-android-exporter-test.sh` 的隔离模拟器结果：两种实现各对合成第二张执行确认后仅写一次、结果首图回读匹配并检查对应布局；画册切换紧凑后旧 revision 确认拒绝且零写，新确认才写一次；JNI 固定样例的缺失、伪造、错误版本及撤权均拒绝。另建独立合成任务，关闭并重开 Engine 后 revision、紧凑配置及第二张仍在，旧 revision 拒绝且零写，新确认一次写入并回读；这是同一模拟器进程内 Engine 重开，不是进程重启或双端恢复。旧版 `1dd2ea0` 只携带实现名称且缺可信版本，未作为 Android 写入后备。测试均为本地合成数据，不是双端真机或模型生成。

复测命令（在仓库根执行，两脚本均核对 AVD、官方 AAR 和 NSH CLI，采用绝对原生 rustup 与独立 target，禁用包装器和增量）：

```sh
export NSH_SERIAL=emulator-5598
export NSH_AAR="$PWD/build/nsh-official/extracted/nsh-embed-android/nsh.aar"
export NSH_CLI="$PWD/build/nsh-official/nsh/bin/nsh"
sh tools/nsh-android-task-page-test.sh
sh tools/nsh-android-exporter-test.sh
```

P03 的真实 Agent 替换及访谈并行、P04 的调度切换与旧执行端迟到回执、P08 的仅 Mac 能力选择和文件传输拒绝均待共享 Engine、持久执行权及平台接口完成，均未判通过。`87ae093` 的 Lease 是内存态过渡原语，不证明实际接线或重启恢复。P01、P06、N01–N08、主对话队列及真实录放和两端真机未因本次改动重验；个人输入跨设备和正式动态加载保持关闭。第三方安装、自由组合和自主开发仍属二期。
