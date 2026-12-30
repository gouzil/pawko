# Mac P07 隔离相册鉴权与唯一导出

PRD v0.9 第 22 章 P07，代码 `292ceef`，基线 `86979ad`。Mac M02 原有目录撤权、复权后旧确认拒绝、唯一写入与回读检查。新增 `PAWKO_M02_PHASE=auth` 独立安装，复用相同 [B 封面控件和 A 菜单](../mac/Main.swift)、[Rust 相册宿主](../mac/nsh-host/album_entries_fixture.rs) 和 [子进程与磁盘检查](../test/mac-m03-restart.py)。

## 输入和写入边界

两包共享相册仍取自 `6d8991e`。共用 `f2d4396` 的 `shared/album/src/lib.rs` 将 `mock_auth` 限于私有 `#[cfg(test)]` 模块，`vault.rs` 的单测直接调用库内部接口。Mac 是外部宿主，无法链接该单测模块。[测试构建](../tools/build-nsh-macos.sh) 只从本地固定提交提取原始 `mock_auth.rs`，用测试宿主的 `crate::policy` 别名绑定固定相册库，逐字节核对原文件。正式包维持锁定。

请求号来自 A 菜单绑定的 Rust 确认票。输入仅控制 `MockAuth.challenge` 的响应、回调时机和合成目录的 `Policy.revoke/grant`。复用 `Grant.current`、原票绑定的许可、任务快照和租约复核。唯一成功路径进入原 `confirm → execute → NativeAlbumHost`，由探针计数并转交真实加密写入。另经独立读取会话交付，核对 HTML、两张内置 PNG 各一次、第二张在前且首图内容相同。B 历史页回读显示第二张。

## 观测

B 的 NSH 控件从第 1 张切到第 2 张，切至其他任务再返回，收起窗口后由 A 菜单逐次提交。下表计数仅指本安装的受限导出。任务检查点和清单另计。

| 输入或事件 | 实际结果 | 累计导出 |
|---|---|---:|
| 鉴权缺失、超时、拒绝 | 分别返回 Missing、Timeout、Denied，改为通过后相同请求均 Replay | 0 |
| 已绑票，鉴权前撤目录权限 | Approved 得到 Directory，显式复权后原票 Replay | 0 |
| Approved 后暂存回调，撤目录权限 | 无关相册仍能预览、确认并推进至检查点 2，复权后原票 Replay、迟到回调失效 | 0 |
| 显式复权且新建票，A 再次确认 | 同一任务由检查点 3 到 6，唯一密文回读封面第 2 张 | 1 |
| 同一菜单重复回调及直接重交票据 | 拒绝，版本和写入计数保持，外部重新枚举仅一个对应任务的非空 `body/out_*` | 1 |

每个失败分支均检查实际写入次数、版本快照和目录中无输出。原无关任务检查点保持 2。M02 原批准安装独立写 1 份，拒绝安装和多任务发现各 0 份。P07 安装 1 份，本次全套合计 2 份受限导出。

## 复测

准备完整本地 Git 对象、已核验 NSH 0.11.1 源码与二进制、原生 Rust 工具链及私有离线 Cargo 缓存。使用空 HOME 和唯一目录，直接执行隔离包。构建、依赖与运行沿用沙箱，拒绝远端 IP 和 Java 工具执行。

```sh
umask 077
base=$(mktemp -d /private/tmp/pawko-p07.XXXXXXXX)
mkdir "$base/home" "$base/runs"
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$base/home" \
  CARGO_HOME="$CARGO_HOME" RUST_TOOLCHAIN_BIN="$RUST_TOOLCHAIN_BIN" \
  NSH_SOURCE="$NSH_SOURCE" NSH_BIN="$NSH_BIN" PAWKO_NATIVE_BUILD_ROOT="$base/runs" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
  CARGO_BUILD_JOBS=6 PAWKO_SKIP_PANEL=1 PAWKO_TEST_ENTRIES=1 sh tools/test-mac-native.sh
```

## 离线回归与两包核对

本次干净重建通过，24 个隔离应用进程全部退出 0。M03 共 13 个，创建、重开、验证的锚点变更分别为 42、8、6，10 个禁止场景均为 0。原 M02 五个进程通过，另加上述鉴权安装。服务五个进程覆盖 P01 清单与观测、P02 依赖子集、P10 子进程退出 73、旧回调拒绝、恢复及再次失败。开发期第一次离线缓存缺 aes 0.9.4，复制现有完整缓存后补齐。测试模块最初的复制条件误放在信任审查开关下，已修到桌面测试开关，最终用仓库原命令从空构建目录复跑。

```text
NATIVE_P07_BLOCK Missing replay=refused writes=0
NATIVE_P07_BLOCK Timeout replay=refused writes=0
NATIVE_P07_BLOCK Denied replay=refused writes=0
NATIVE_P07_BLOCK Directory replay=refused writes=0
NATIVE_P07_BLOCK Pending replay=refused writes=0
NATIVE_P07_PASS late=refused peer=2 writes=0
NATIVE_P07_DISK_PASS outputs=1 tasks=3 cover=2
NATIVE_SERVICES_DEPENDENCY_PASS: waiting_local=1 restored_once=1 optional_missing=ok cycle=blocked independent=running remote_waiting=online
NATIVE_SERVICES_FAULT_PASS: crash_exit=73 old_ticket=invalid old_callback=rejected pending=not_redispatched recovered=画册 second_failure=isolated personal=unchanged
NATIVE_PROCESS_PASS: owned process tree contained no JVM tool
NATIVE_STORAGE_PASS: isolated private view directories
```

两包均为 arm64，分别用 `codesign --verify --deep --strict` 复核通过，各 3 文件。正式、测试的离线锁定依赖树分别 620、655 行，`otool -L` 含文件头分别 34、35 行。包内容、依赖、构建日志及被测进程树检查通过，编译警告 0。对两包各自的 `Contents/MacOS/Pawko` 用 `nm` 检查 `mock_auth|pawko_test_album_entries|pawko_services_|testExportAuth|authReason|canReadAlbumResult`，正式 0 行、测试 36 行。正式包 `strings` 通过脚本全量隔离标记检查，隔离包可检出 `NATIVE_P07_` 和 `auth-callback`。结束后本轮目录下运行进程为 0。仅保留本页证据，私有离线缓存副本、两包、临时安装和日志随本轮目录清理。

## 验证范围

模拟响应和撤权使用合成身份与目录，迟到回调由同一进程显式延后。未验真实语音及其他语音命令、系统目录授权、正式鉴权、跨重启防重放、实际模型与个人数据。跳过系统面板。P07 仅记 Mac 隔离子集。
