# P09 Android 管理回执未交付与冷开核对

Android 基线 `5c93f63`。沿用 `e2a0bb0b8f32` 的[普通首版](ANDROID_P09_RETAINED_ORDINARY.md)与[受保护第二版](ANDROID_P09_RETAINED_PROTECTED.md)。参考本仓个人对象 `03bfc8a2ebe3f05258965ccfca855f8a8436396f` 的 `personal/evidence/task-7ae9557a938f/RESULTS.md`，使用其事务提交后、页面交付前的观测边界。

Android 外层 NSH 管理按钮沿用原生组件的 action 属性和 caption 事件。Rust 调用原固定管理适配器。隔离夹具在操作已成功返回后暂扣从真实回执生成的 caption，另用只读 SQLite 连接记录注册、卸载回执、草稿和审计触发器计数。未交付时窗口仍显示原提示。定向 ADB 触摸触发重复点击、独立状态查询和递交同一迟到结果。受保护组还逐步比较原 Head、受保护卸载证明、下限和两条启用记录。

管理页未收到回执时，其显示不能证明提交与否。只有独立读取的已提交记录及原回执可确认落盘。正常入口中模拟批准和另行模拟授权保持分离。

`app.status` 使用只读连接比较同一次调用前后的 SQLite `PRAGMA data_version`，同时核对应用快照。冷开时宿主先取得原安装锁、恢复本测试会话并具备状态读取权限，然后才开始这项测量。重复点击、迟到交付和跨 PID 核对均有独立计数。

## 复跑

在 Android 工作区根，按[离线现签步骤](ANDROID_N01_N02_SIGNED.md#离线复跑)从 `6a87eae56ce4` 生成私有 `$work/public` 并校验清单。各命令顺序执行，沿用[专属只读 AVD](ANDROID_P06_RESTART.md#复跑)，使用当期有效证书。每个命令单独安装测试宿主，各案内部保留该次 APK 和 SQLite。

```sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_P09_RETAINED=ordinary NSH_P09_REPLY_LOSS=baseline \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_P09_RETAINED=ordinary NSH_P09_REPLY_LOSS=check \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N01_FIRST=1 \
  NSH_P09_RETAINED=protected NSH_P09_REPLY_LOSS=check \
  NSH_TRAVEL_HANDOFF="$work/public" sh tools/nsh-android-signed-appview-test.sh
```

省略 `NSH_P09_REPLY_LOSS` 则复跑原正常管理路径。

## 首败与修复

普通基线 PID `3547` 的卸载事务已落盘。实际点确认两次，注册只注销一次，回执为 1。窗口未显示成功，草稿仍为 9 写。交付旧分账调用后，独立状态查询显示已卸载并读回原回执。随后向同一管理窗口递交暂扣的卸载结果，旧 caption 重新挂上已过时的“在途结果待核对”。迟到交付没有新增数据库事务。驱动因此退出 1。

修复只落在 Android 隔离宿主的回执交付处。同一页面已成功查询该应用状态时，待交付的旧 caption 不能覆盖本次查询的显示。正常同步返回、原卸载和重装接口、签名及权限策略沿用。

## 实窗结果

每组实际点卸载确认与重装各两次。Rust 每项各返回一份成功结果，夹具均暂扣。SQLite 另行核对注销与恢复注册各 1 次，始终只有卸载回执 1。未获独立模拟批准时重装被拒且注册仍为零。迟到的真实结果在原 PID 的同一窗口被挡在显示前，零新增提交。两次换 PID 后，`app.status` 读回原记录，零新增启动、业务授权或草稿写入。

| 安装 | 卸载及原包重装核对 | 另行授权和末次冷开 |
| --- | --- | --- |
| 普通 v1 | PID `5385 → 6924 → 7606`，同一 SQLite inode `385326`。先确认未安装，再确认原回执已恢复。保留 1 次启用、下限 1 和 9 写。 | 标题 `Synthetic`、300 元、零车费、9／10／10 保留。成人 A 拖动一次写到 10，比例为 8／10／10。PID `8021` 末次授权开页仅有 open，累计 10 写。 |
| 受保护 v2 | PID `9953 → 10870 → 11573`，同一 SQLite inode `385329`。保留原 2 次启用、下限 2 和 13 写。Head 版本与发布计数均为 6，目录摘要及与原 Head 绑定的卸载证明贯穿不变。 | 同标题与金额、零车费及 10／10／7 保留。成人 A 拖动一次写到 14，比例为 9／10／7。PID `12020` 末次授权开页仅有 open，累计 14 写。 |

普通组与受保护组均退出 0。两组旧分账调用和迟到载荷均被拒。恢复后的原包摘要与卸载回执一致，另行授权开页时由原接口复验；两次拖动的实际金额各合计 300 元。

## 签名、构建与产物

使用固定源码离线现签，包文件、公开测试根与能力清单的 SHA-256 见[脱敏轨迹](ANDROID_P09_REPLY_LOSS.trace.txt)。官方 NSH CLI 和宿主沿用原验签入口。同批证书有效期为 2026-12-31 00:36:32 至 01:37:32 UTC。两种 APK 安装前分别读取宿主和设备时间，四次实际提交以各 PID 的设备日志时间再次核对时效。两套时钟均在窗口内，未调整时钟。

官方 NSH Android SDK 0.11.1（`9b9260c`），Android 15 API 35 arm64，NDK 27.1.12297006，build-tools 35.0.0。离线 Rust 依赖树、APK v2／v3 签名、零申请权限、官方 AAR 的 D8 产物与 arm64 Rust 原生库逐字节检查。系统加载日志确认两组相关 PID 均加载本次 `libnsh.so`。ELF 仅链接 Android 平台库。进程树采样含 Rust、NSH、官方 SDK 打包、D8、签名工具和 ADB。无新增 Java。保留签包预处理的 `libLLVM.dylib` 缺失剥离警告、APK 占位命名提示及受保护组未用测试函数告警，验签、打包和实窗检查均通过。

原普通管理路径回归退出 0，正常成功回执继续显示，未批准和换包仍被拒。原包恢复后拖动一写、冷开零补写。

## 清理与未验

两类专包、四轮主机构建目录、设备 UI 临时目录和本轮专属只读 AVD 进程已回收。原 AVD、固定输入、缓存和既有 JNI 工作保留。

实窗为专属模拟器，故障为真实事务落盘后的隔离宿主 caption 暂扣。首次失败实际递交了迟到 caption；修复组在原 PID 尝试递交时被隔离宿主拦下。重复触摸后的宿主提交与记录可核对，SDK 合并触摸事件的细节未单独计数。正式授权、真实 Android 端回执通道故障、事务落盘未知且无法查询、物理断电、真机与系统级卸载未验。N05 另存副本沿用已有证据。
