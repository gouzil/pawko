# P08 手机请求 Mac 导出，写后失联恢复

本次隔离复测使用本地提交 `00c669484e317819de935bbade923789a895ecb2`，工作基线 `be0a777`。执行代码在 [P08 测试模块](../../../shared/album/src/vault/p08.rs)，入口由 [Vault 的测试条件](../../../shared/album/src/vault.rs) 控制。使用 Rust 1.99.1、Cargo 1.99.1 和本机 Apple Silicon。构建使用白名单 PATH、离线依赖、锁文件和独立 target。测试运行时只创建本轮的临时工作目录、合成图、任务检查点及加密产物。

## 实际调用与结果

| 场景 | 手机角色 | Mac 角色 | 观察 |
| --- | --- | --- | --- |
| 在线、已配对、拒绝传输 | 只展示执行端、内置实现和必要文件。检查全部文件授权后拒绝 | 没有启动接收进程 | 素材 0 B，管道请求 0 B，提交 0，目标文件 0。仅允许第一张、传输或来源撤权后重授并沿用旧票据、版本变化、执行位置换云也被阻断。断线和未配对返回等待 |
| 允许传输 | 进程 74865 选择 Mac 独有的画册 1.0.0，接口 1，封面 2。三张只读合成源图中只批准 red.png 和 blue.png | 进程 74873 以独立策略核验目的目录和模拟鉴权，预览、确认后通过 NativeAlbumHost 写出并回读，随即以 73 退出 | 两张 PNG 共 138 B，首个完整请求 JSON 为 605 B，提交 1 次。记录保持 Submitted，手机返回 Unknown，导出写回调 1 次，未收到完成回执 |
| 恢复与重复 | 先等待恢复，撤去传文件的授权，使用同一任务与操作查询。手机重复点击命中已有回执。额外注入一次相同查询核实接收端 | 新进程 74876 先核对 1 次并授权回读 1 次。再开进程 74877 直接核对已有凭证并授权回读 1 次 | 两个查询帧各 109 B，额外素材 0 B，核对阶段导出回调 0 次。一次提交对应一个加密结果，核对前后密文字节相同 |
| 产物丢失对照 | 独立临时任务，丢回执后连续两次查询 | 进程 74878 写后退出，夹具删除本轮独立输出，74881 和 74882 各次核对返回未知 | 1 次提交，2 次查询，零补写，未交付结果 |

实测输出为一个 979 B 加密文件，隔离目录中的任务检查点另计。Mac 角色借助 `AlbumTask::deliver_result` 和一次 `ReadPermit` 在接收进程内解密回读 947 B HTML，核验封面标记、第二张蓝图位于第一张红图之前、两张各出现一次。恢复和重复查询均得到 SHA-256 Base64url 摘要 `9l3okB0Eu19gP2ctaIlm7dMCBOIH3B8bvGjofiNnL20`。手机收到摘要，HTML 留在 Mac 角色。源端文件在测试布置后为只读，传输路径只读已准许素材。核对源端目录项、内容、权限和 inode 一致。这里的源写入为业务调用零写，未做内核级全系统写入追踪。计数涵盖交付 JSON、两张 PNG 和查询 JSON，进程启动参数、测试日志和状态摘要回传另计。所有标识、密钥、照片及授权仅供本地隔离用例。

## 两端可复用的契约

- 可信宿主把本地声明、远端清单、实际观测和指定目标交给 `discovery::discover`。用 `Selection` 固定操作端与接口，读取 `Entry` 的位置、版本和实际状态。手机本地还有紧凑布局，画册仅由模拟 Mac 报告。内置 `AlbumLifecycle::refresh` 保持 `WaitingRemote`，网络或配对标志只影响是否等待。
- 隔离手机侧的 `Offer::inspect` 给出执行位置、版本、两个必要素材标识、封面和在线状态。测试宿主通过 `Phone::consent` 为每个文件绑定 `album.read` 和 `album.transfer` 的独立票据，传输范围包含任务、目标、实现、操作和素材标识。两种权限均经 `Policy::current` 重查后，`Phone::request` 才构造 `Delivery` 并调用一次本机管道。拒绝时没有提交、查询、落盘、云端目标或备用派发。
- 接收端 `submit` 只接固定测试操作、执行端、版本、第二张封面和限定的两个素材。Mac 角色在自己的目录和策略下调用 `MockAuth::challenge`、`AlbumTask::preview`、`confirm`、`execute`，由已有 Vault 持久化提交状态并消费写许可。回执缺失时手机保留原操作，后续只发 `query_bytes()`。接收端 `probe` 使用 `restore`、`rebind_view`、`activate_recovery`、`NativeAlbumHost::recover` 和 `AlbumTask::reconcile` 核对已提交操作；已核实的重复查询直接使用验证后的结果许可。核对失败保留 Unknown。
- 这些接口通过 `cfg(test)` 组成共享复测夹具。手机和 Mac 可共同复用相同的结构和验收断言，平台接线仍需各自提供可信身份、文件授权、受保护密钥、独立防回滚状态、操作绑定和认证传输。此处断线由写后接收子进程退出和在线观测切换模拟，手机侧待核对记录仅保存在本次父进程。真实进程、匿名管道、加密文件写入和回读均发生在同一台机器。未验真机、真实设备配对、OS 文件权限、真实网络故障、手机进程退出后的持续去重、端上展示或云端路由。验收索引保持部分完成。

## 复测和失败记录

在仓库根运行以下命令，先在本机配置可用的离线原生 Rust 工具链。下列临时脚本复用[无 Java 环境监测入口](../no-java-core-8b7dc22/monitor.py)，定向测试启用单线程展示便于逐行对照，完整回归使用默认并发。

```sh
mkdir -p build
P08_ROOT="$(mktemp -d "$PWD/build/p08-core.XXXXXXXX")"
mkdir -p "$P08_ROOT/bin" "$P08_ROOT/tmp"
for name in env cc clang ld ar as ranlib strip xcrun uname sed awk perl; do
  ln -s "/usr/bin/$name" "$P08_ROOT/bin/$name"
done
ln -s /bin/sh "$P08_ROOT/bin/sh"
cp docs/evidence/no-java-core-8b7dc22/monitor.py "$P08_ROOT/monitor.py"
/opt/homebrew/bin/python3 - "$P08_ROOT/monitor.py" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
phase="commands['p08']=[str(pathlib.Path(env['RUSTC']).with_name('cargo')),'test','--offline','--locked','--manifest-path','shared/album/Cargo.toml','vault::p08::tests','--','--nocapture','--test-threads=1']"
p.write_text(s.replace('seen={};start=',phase+'\nseen={};start='))
PY
/opt/homebrew/bin/python3 "$P08_ROOT/monitor.py" p08
/opt/homebrew/bin/python3 "$P08_ROOT/monitor.py" native
/opt/homebrew/bin/python3 "$P08_ROOT/monitor.py" native-test
/opt/homebrew/bin/python3 "$P08_ROOT/monitor.py" features
```

定向 [P08 日志](p08.txt) 为 4 个测试入口，包含 1 个子进程入口和 3 个场景。[原生构建](native.txt)、[完整回归](native-test.txt) 和 [离线全实验特性检查](features.txt) 通过。完整结果为 79 单测、8 集成、4 编译拒绝。[进程采样](observed.tsv) 各阶段 Java 命中数为零，采样有漏掉极短进程的可能。

[首次并发失败记录](p08-first-failure.txt) 中有一例因时间戳临时目录重名发生 AlreadyExists。测试目录改为每次使用 128 位随机标识后，全套并发复测通过。复测结束后由创建者核实并清理自己的临时目录。
