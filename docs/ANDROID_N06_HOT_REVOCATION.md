# N06 Android 运行中包吊销

Android 基线 `93179d5`。[原 N06 Android 实窗](ANDROID_N06_SIGNED.md)验证预览拒绝及双吊销冷启动。本轮对照个人固定 `bcdb66c90283beec78816dfdaed79ab579787e4a` 的 `personal/evidence/task-16f253913174/RESULTS.md`，补同一窗口、同一 PID 接收清单时的处理。修前使用 Android 原信任库写入及回调逻辑。修后只在临时 Android 构建树覆入该提交的 `exclusive.rs`、`page.rs`、`recovery.rs` 和 NSH 停用适配器，复用原签包、产物审计、只读 AVD 入口。

每案独立安装。真实触摸打开 v1 分账 AppView，键入合成 320 元、车费零并拖动。预览 v2 后，宿主保留下一次实际触摸产生的更新请求，停在 `page::dispatch_json` 前。外层测试按钮交付签名测试清单，原窗口和原进程仍在运行。分别用序号 2 的候选专用清单、当前包专用清单，核对被吊销的 NSH 包身份、原签名包文件及清单摘要，以及未列入的包仍可验。

修后当前包被吊销时，个人宿主先封在途载荷的写入，再释放宿主锁，由原 NSH 停用适配器摘除两个业务处理器并让 Android AppView 加载可信停用面。之后交付已保留的 `HostCall`，在旧控件坐标发新系统手势，并以原载荷单独复核迟到回调。系统手势、真实排队回调和测试重放分别记录。候选案在原页交付真实在途回调并再拖动，正对照验证写入计数。

## 复跑

按[离线现签](ANDROID_N01_N02_SIGNED.md#离线复跑)取得全新 `$work/public`，依[只读 AVD](ANDROID_P06_RESTART.md#复跑)核对专属实例。每次调用只在该实例独立安装测试包。

```sh
set -e
for mode in before-current before-candidate after-candidate after-current after-n06; do
  NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel NSH_N06_PROBE=1 \
    NSH_N06_HOT="$mode" NSH_TRAVEL_HANDOFF="$work/public" \
    sh tools/nsh-android-signed-appview-test.sh
done
NSH_SERIAL=emulator-5598 NSH_HEALTH=observe NSH_CROSS_TEST=travel \
  NSH_N06_HOT=after-travel NSH_TRAVEL_HANDOFF="$work/public" \
  sh tools/nsh-android-signed-appview-test.sh
```

`after-n06` 和 `after-travel` 用修后个人宿主分别复跑原 N06 预览和冷开、普通 travel。清单由本机合成测试根签发，可信宿主接收按钮模拟交付。该范围未覆盖正式清单分发、生产入口、平台可信存储或真机。

## 首败

首个修前实窗已验证当前包吊销清单持久接受。保留的真实回调仍使草稿计数从 4 增到 5。下一次拖动从儿童初始权重 10 向上，达到滑杆上限而未产生第 6 条回执，退出 1。后续固定向下拖动，对应实际写入计数逐步核对。

首次候选专用清单实例中，旧页实际处理了在途更新和新拖动，累计 6 写。换 PID 后，历史冷开探针仍只预期首版候选一条记录，遇到真实预览的新候选后停止。隔离探针按该案明确核对两条候选、v2 零启用，并在旧页开出前核对候选吊销仍持久生效。

## 实窗结果

当前包清单案在 PID `4826` 导入后，业务页仍显示 `Ready`。草稿在接收时为 4 写、320 元、车费 0、比例 9／10／10。在途更新和新手势各写一次，新增的比例为 9／9／9，累计 6 写。强停换至 `5630` 后才拒绝启动旧版，读回的是已经被改写的草稿。该案复现了运行中额外两写，退出 0。

只吊销候选时，修前 PID `6987` 和修后 PID `8018` 均保留当前页。清单核验时为 4 写，真实在途更新与下一次新拖动分别增至 5、6，实窗合计为 320 元。分别换至 `7771`、`8813` 后，候选仍被拒且零启用，可信旧版重开按 9／9／9 回读，写入保持 6 次。两次均退出 0。

修后 PID `9115` 接受当前包清单后，旧窗口仍在时，原载荷先被宿主拒绝。随后同一 PID 的 AppView 显示「分账页已停用」。交付原在途回调仍被拒，原发送端已关闭。旧控件位置的新系统拖动没有产生分账回调，程序用同一载荷复核迟到回调仍被拒。累计 4 写，320 元、车费 0、比例 9／10／10 及草稿标题均保持。强停换至 `9911` 后，当前包复验与启动均拒绝，旧页零启动、零回调、零补写，未启用候选。该案退出 0。期间一次 UI 层级读取退出 255，原驱动只重取了观察，没有重发手势或回调。

用同一固定个人宿主复跑原 N06，四项预览拒绝与每次可信旧版重开均通过。双吊销冷开保留 13 次草稿写入，新增业务启动、回调和写入为零。普通 travel 的两版、显式应用、拖动与末次冷开也通过，最终草稿保持 12 写。两条回归均退出 0。

## 签名、进程与产物

专属 Android 15 API 35 arm64 只读 AVD，测试包 `com.example.pawkosplitrusttravel`。NSH 0.11.1（`9b9260c`）、Rust 1.99.1、NDK 27.1.12297006 和 build-tools 35.0.0。采样只覆盖本轮构建进程树，Java 来自官方 NSH Android SDK、系统入口及 D8 和 APK 签名工具。Rust 构建使用锁定的离线依赖。

用已有交接的同源码材料，在每份隔离宿主构建中生成新短期测试根及两版包，逐案记录签名包、NSH 身份、清单摘要和主机／AVD 时效。官方 CLI 验签、APK v2／v3、唯一 DEX 与官方 AAR 的 D8 输出、唯一 arm64 ELF 与其构建产物均通过校验。原生直接依赖为 Android 系统库，APK 申请权限零项。保留现签宿主缺 `libLLVM.dylib` 的调试信息剥离告警。命令、PID、包摘要与脱敏观察见[轨迹](ANDROID_N06_HOT_REVOCATION.trace.txt)。

本轮专包、测试实例和自建临时材料已回收。保留 AVD、离线缓存及固定输入。
