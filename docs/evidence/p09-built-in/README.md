# P09 同一内置画册的版本交接

基线 `a8e3b46550d5cf5ffd5e98fd7d8bdbbaa36f3707`，被测代码 `c726f1fe72c8c1248e560e8be2ab77b8ca66ac5e`。按 PRD 0.9 第 22 章的预览、停旧、接手和清理顺序验证。此前 `dd061d6` 验证权限名差异、停用及运行票据，`cb13a5e` 补进程内监听清理。[原用例](prior.txt) 以两个布局验证替换，两个包各自只有 1.0.0。此处只补同包升级和任务交接。

## 生效条件与观测

[监管器](../../../shared/album/src/supervisor.rs) 的 `upgrade_condition` 只查询选中内置包的授权及停机条件。实际版本来自 [运行时](../../../shared/album/src/services.rs) 的 `effective`，包括包名、包版本和接口版本。启动时只接受编译进宿主的实现，再验当前任务的权限，票据在出图、监听、确认和实际执行时复查新增许可的代次。[渲染器](../../../shared/album/src/render.rs) 与确认、执行共用内置绑定校验。具体版本选择保留在共用监管器内部，隔离记录按包保存故障，重开需要显式选回受信内置版。

[同任务用例](../../../shared/album/src/supervisor/tests/business/upgrade.rs) 的新旧版都执行内置画册，接口 1，相同的合成 PNG 和任务。1.1.0 只随单测静态编译，额外计算每张原图的 SHA-256 并在离线 HTML 中嵌入按原序号索引的两条摘要。测试逐张重算校验，检查第二张先出现、两张原图各自匹配、相同 figure 结构及最终回读摘要。[定向日志](p09.txt) 中受监护的任务预览依次为 1.0.0 一次 947 B、1.1.0 两次各 1095 B。第二次候选预览由撤权复权后的新代次生成。P08 夹具创建原任务时另有一次初始预览。健康检查与导出计数独立。

| 条件 | 同一任务的观测 |
| --- | --- |
| 拒绝新增联网权限 | upgrade_condition 返回 Denied。旧版票据继续渲染，监听一次，候选初始化回调零次。任务目录受保护文件字节不变，零导出。 |
| 已获同任务授权，旧进程尚在运行 | 返回 StopRequired。先停用并隔离旧票，宿主通过关闭专属管道和 wait 确认停止，显式启用后才能启动。期间撤销同意并只给另一任务授权时，真正启动仍拒绝且落盘阻断。 |
| 重新核实并授权 | Ready 后复查构建、接口及当前权限。候选两次成功初始化均实际渲染并自检。撤权再授不能复用旧票。旧版预览和上一代次的预览均无法凭新票确认，需重新预览。复用同一事件编号，三个有效代次各执行一次回调，重复注册与旧回调均拒绝。 |
| 待确认与批准 | 对照同一任务的第二张封面、进度 2、草稿、来源计划、任务资源、租约、未确认和无回执。旧票提交两次均被拒，实际加密写入口计数仍为 0。仅新确认通过模拟鉴权写入且回读一次，随后注入丢回执，当前会话被阻断。 |
| 候选再次初始化失败 | 在单张自检输入中注入越界封面 2，实际渲染返回 InvalidCover。重开隔离记录保留 RestartFailed，操作保持 Submitted。核实旧实例停止仍隔离，宿主显式启用并启动 1.0.0 一次，原任务与密文未变，联网许可已撤销。 |
| 结果未知 | 重绑视图后旧任务票失效。旧版、旧候选和当前恢复方尝试执行都被拒，断言检查点与导出均不可达。两个独立进程分别核对后交付、重复交付，原摘要一致、封面二、各 0 次导出。另逐字节比对唯一加密文件。 |

运行次数来自初始化回调、真实渲染结果和监听回调断言。计数包装器委托现有 NativeAlbumHost 执行写入回读并丢弃确认。预览、重绑、提交、核对会保存任务检查点，和产物导出分列。旧结果采用独立的本地核对和交付授权，恢复不重新索取来源或联网权。

## 失败与复测

- [筛选遗漏](p09-filter-miss.txt) 为零匹配。改用包含 upgrade 模块的完整筛选名，定向日志必须出现 1 项通过。
- [目录锁冲突](first-lock.txt) 是夹具重复打开已独占的 Vault。复用当前持有者，交接前才关闭。[旧会话状态](second-stale-state.txt) 中内存已阻断，持久租约为 Submitted，改从重开的受保护记录断言。[同 PID 重绑](third-view.txt) 返回 Denied，改用两个独立的核对进程。
- [首次全监管失败](permission-failure.txt) 为启动授权检查移到持久化前，旧回归发现撤权启动后缺少阻断记录。恢复先保存阻断再复查授权。新增撤权及异任务授权拒绝，原断言保留。[修复前采样](before-fix.txt) 和 [修复后采样](summary.txt) 分列。

原生离线 [make native](native.txt)、[make native-test](native-test.txt) 通过 91 单测、8 集成和 4 编译拒绝。另测 [监管组](supervisor.txt) 11 项、[实验监管组](p10-feature.txt) 11 项、[全特性离线编译](features.txt) 和 [M03 文档](m03.txt) 5 项，计数重叠。默认三种库扫描 `per_source_digests=`、`<meta name=photo-` 和本场景测试名均零命中，两个测试二进制为[阳性对照](artifacts.txt)。测试工具链白名单、无 Java 环境变量、原生 Rust 绝对路径、离线锁定、禁 wrapper 和增量，进程树采样零 Java 命中，可能漏掉短进程。

在仓库根目录用 Bash 和现有原生工具链运行，保持 build 目录存在。临时脚本来自 [原监控器](../no-java-core-8b7dc22/monitor.py)，完成复核后仅清理本轮的 R 目录。Cargo 定向命令为 `cargo test --offline --locked --manifest-path shared/album/Cargo.toml --lib supervisor::tests::business::upgrade::p09 -- --nocapture --test-threads=1`，下例用白名单环境调用同一命令。

```sh
set -eu
R="$(/usr/bin/mktemp -d "$PWD/build/p09-retest.XXXXXXXX")"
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
commands['p09']=[cargo_path,'test',*base,'--lib','supervisor::tests::business::upgrade::p09','--','--nocapture','--test-threads=1']
commands['prior']=[cargo_path,'test',*base,'--lib','guarded_provider','--','--nocapture','--test-threads=1']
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
for phase in prior p09 supervisor native native-test features p10-feature m03
do
  /opt/homebrew/bin/python3 "$R/monitor.py" "$phase"
  /usr/bin/tail -n 3 "$R/$phase.log"
done
```

## 实测范围

**实际**　Rust 内置相册、加密任务与结果、同包两套业务代码、本机受监管的旧版健康预览及停用回收、本机独立核对进程、隔离记录重开和显式恢复。候选业务在本机测试宿主进程中运行。默认库仍只提供已有内置版本，正式写入与外部加载关闭。

**模拟**　身份与授权、联网权限声明及其批准和撤销、素材、私有密钥、回执丢失和启动自检失败。没有发起网络连接。检查点在合成测试存储中，授权的网络项仅用于观察权限差异和撤权围栏。

**未验**　第三方加载、平台安装包卸载与重装、真实系统监听和权限、平台防回滚及真机。个人应用签名包的校验与安装由个人应用侧独立记录。本次证明的停用、显式启用和回退范围是内置运行实例，无个人数据接入。
