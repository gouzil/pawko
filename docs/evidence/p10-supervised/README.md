# P10 受监管的内置相册业务

本地代码 478fee616f01cdae3a4ff43efa958125f4ae9bb4，基线 d40c1a690bb0c8adbf0654824855db56495104e0。较早的退出夹具保留在 [原七项回归](supervisor-before.txt)。新增 [监管器业务测试](../../../shared/album/src/supervisor/tests/business.rs) 与 [相册测试适配](../../../shared/album/src/vault/p08/supervised.rs) 只随单测编译。生产库、M03 会话接口、正式写入口及安装策略均沿用基线。

## 本机实测

[串行记录](p10.txt) 含两个场景组和一个子进程入口。父进程只持有自己通过 current_exe 启动的 Child，通过独占 stdin 指挥，按 PID 核对 stderr 和 wait 退出码。此轮回收 16 个不同 PID，9 个正常退出，2 个 74，1 个 73，4 个 75。复测 PID 和耗时会变化。

- 74 发生在画册按两张合成 PNG 实际预览、保存加密任务后。第二张封面、进度 2、未确认，未生成产物。73 发生在另一个任务实例批准、写入并回读后，提交回执未返回。两种状态恢复后双调度均无候选，后者同操作重复提交仍为 Pending，原任务和产物密文逐字节一致。
- 监管器观察到退出后，旧票据渲染和事件回调失效。隔离记录先存 ProcessExited，再存 RestartFailed。启动自检让真实内置渲染器在单张输入上选择第二张，断言 InvalidCover，父进程回收退出 75 后才报告失败。备用紧凑实现渲染 small 后返回 Ready。独立画册实例在同一 PID 前后均输出 figure。健康预览只用单独的合成样本，未获原任务的导出权限。
- 重开隔离记录时原选择、故障项和手动停用的备用项仍在。核实旧实例停止、显式启用并持有当前授权才可恢复。两项自检均失败时保持阻断，撤权后手动启用也不能启动。原有 [监管器用例](quarantine.txt) 同时覆盖启动结果不明、存档报错和活进程所有权。
- 单独授权的恢复进程核对原操作，临时移走合成结果时只查一次，零交付。归还后两个新进程回读第二张封面和同一份 947 B HTML，均零导出，密文未变。[实验计数](p10-feature.txt) 将检查点与导出分列，丢回执场景在第 5 次检查点发生唯一导出，后续至第 9 次检查点仍为一次导出。核对可更新任务检查点。

## 复测与失败

在仓库根目录使用 Bash、现有离线依赖和原生工具链，先确保 build 目录存在。下例在私有临时目录内分离工具、目标和合成数据。复用 [原采样脚本](../no-java-core-8b7dc22/monitor.py) 时只修改临时副本，复核后可删除本次新建的 R 目录。实际运行的 [环境及结果](summary.txt) 使用白名单 PATH、无 Java 相关环境变量、绝对路径 Rust 工具链和独立 target，禁用 wrapper 和增量。进程树采样零 Java 命中，采样可能漏掉短进程。默认三种库未命中本轮夹具标记，测试二进制正对照命中。

```sh
set -eu
R="$(/usr/bin/mktemp -d "$PWD/build/p10-retest.XXXXXXXX")"
/bin/mkdir -m 700 "$R/bin" "$R/tmp"
for tool in /usr/bin/{ar,as,awk,cc,clang,env,ld,perl,ranlib,sed,strip,uname,xcrun} /bin/sh
do
  /bin/ln -s "$tool" "$R/bin/"
done
/opt/homebrew/bin/python3 - "$R" <<'SETUP'
import pathlib, sys
source = pathlib.Path("docs/evidence/no-java-core-8b7dc22/monitor.py").read_text()
extra = '''cargo_path=str(pathlib.Path(env['RUSTC']).with_name('cargo'))
base=['--offline','--locked','--manifest-path','shared/album/Cargo.toml']
commands['supervisor']=[cargo_path,'test',*base,'--lib','supervisor::','--','--nocapture','--test-threads=1']
commands['p10']=[cargo_path,'test',*base,'--lib','supervisor::tests::business::','--','--nocapture','--test-threads=1']
commands['m03']=[cargo_path,'test',*base,'--features','experimental-native-vault','--doc']
commands['p10-feature']=[cargo_path,'test',*base,'--features','experimental-p08-fixture','--lib','supervisor::','--','--nocapture','--test-threads=1']
commands['quarantine']=[cargo_path,'test',*base,'--lib','supervisor::','--','--nocapture','--test-threads=1']
commands['p08']=[cargo_path,'test',*base,'--lib','vault::p08::','--','--nocapture','--test-threads=1']
commands['handoff']=[cargo_path,'test',*base,'--lib','native_process_exit_after_album_write','--','--nocapture','--test-threads=1']'''
assert source.count('seen={}') == 1
(pathlib.Path(sys.argv[1]) / 'monitor.py').write_text(source.replace('seen={}', extra + '\nseen={}'))
SETUP
for phase in p10 quarantine p08 handoff native native-test features p10-feature m03
do
  /opt/homebrew/bin/python3 "$R/monitor.py" "$phase"
  /usr/bin/tail -n 3 "$R/$phase.log"
done
```

[首次失败](p10-first-failure.txt) 为同一个进程连续恢复复用了按 PID 生成的视图，第二次绑定被拒。改用三个新进程分别核对缺失、归还与重复读取，保留原授权校验。最终定向和全量均无失败。

- [构建](native.txt) 和 [原生回归](native-test.txt) 对应 `make native`、`make native-test`，90 单测、8 集成及 4 编译拒绝通过。
- [P08](p08.txt)、[写后退出](handoff.txt)、[全特性离线检查](features.txt)、[实验 M03 文档测试](m03.txt) 均通过。M03 计数包含 4 项编译拒绝。
- [Android 外部模拟器与 Mac 进程证据](external-android.md) 单列 P03、P04。

## 边界

退出点及自检故障由测试注入，非零进程退出和加密文件读写为本机实测。授权、身份、密钥和通信均为合成夹具。模拟宿主隔离记录为明文测试文件，任务和结果使用独立加密存储。旧执行权在宿主观察退出并执行隔离后失效。真实平台插件宿主、系统授权、自然崩溃、断电、独立防回滚、物理手机及双端 P10 仍待验证。
