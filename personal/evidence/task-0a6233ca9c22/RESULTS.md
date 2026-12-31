# 事项 100 个人分支合并复验

2026-12-31 在 `gouzil/pawko-personal-nsh-v08` 合并个人基线 `209238179a81606ef90e1358a18dc00376cf4c4e` 与指定 main 对象 `09849b529d8a2838f6d2212f77a3c701c244fc55`。共同祖先 `40aca4b3ba2a2944bd17bdf64a28d84ea48d555e`。合并前跟踪文件干净，四个未跟踪的 Python 缓存文件校验值保持一致。本地 main 和 origin/main 当时均在 `c76ac603`，直接使用本仓已有对象。验证的合并树为 `c93a120bcd0149b907dd467aa245026f9269506d`，之后只补本记录和索引。

## 合并范围

- `experimental_activation.rs` 采用 main 的显式基版字段和已领取请求校验。已存在的 `chat_claimed` 记录须匹配来源、摘要和改版内容才能转交接。保留个人应用停用、重装及原包吊销检查。会话读取基版调用 `reopen_inner` 时传入 `false`，只执行普通打开检查，显式再启用仍要求独立票据。
- `offline_model.rs` 和 `offline_model/retention.rs` 保留个人侧吊销夹具和预览前手势保存，同时采用 main 的构建回执与请求选择核对。两份验收文档合并历史记录，标明 `40aca4b` 的首装缺口已由 `5c19159` 补齐。
- `Makefile`、`tools/`、`shared/` 和平台代码与指定对象逐文件一致。清理提交列出的 75 个删除路径均不在索引，跟踪的 Java 文件为 0。`tools/model.py` 仅声明 `root` 参数。现行入口未引用已删除路径。历史 N05 夹具在独立目录读取固定旧对象，保留该复现记录。
- 相对指定 main 的 `git diff --cached --check` 通过。相对个人旧基线的检查报 8 处上游已有空白，位于 `docs/V09_60_ITEM_EVIDENCE.md`、N08 历史日志和 `shared/album/src/legacy_contract_tests.rs`，保持上游原样。

## 离线结果

| 范围 | 结果 |
| --- | --- |
| 个人库默认、`experimental-build-activation` | 每种配置 17 单测、6 授权重放通过。默认跳过的 5 个签名夹具和 1 个版本围栏分别按名补跑，均通过。启动失败与恢复另各通过 1 个顶层测试。 |
| 现签与拒绝对照 | 两个合成包通过 NSH 验签，签发时刻在证书有效期内。缺夹具和过期签名分别报 `PAWKO_HOST_PLAN fixture required`、`certificate not currently valid`，两项预期退出 101。 |
| 普通预览 | 30 个 Rust 进程、3 次 Python 重开。8 组错配均拒绝，候选和启用增量为 0，业务快照一致。正常新项启用 1 次，旧项 0 次。 |
| 个人生命周期 | 普通停用、重装及失败对照 17 阶段通过。受保护首装 3 组并发恢复，批准、启用、确认各 1 次，重建 0 次。受保护第二版重装的 7 组拒绝均零注册、零草稿写入。正常重装后拖动 10→11 写，重开仍为 11。Head 发布 7 次、启用 2 次及信任状态保持一致。 |
| 构建 | 个人实验库 `rlib`、相册 `a`、`dylib`、`rlib` 构建成功。相册测试 178 单测、6 和 1 个集成测试、4 文档测试通过。个人生成器 6 项通过。 |

N08 使用两份已验收的响应回放，各派发一次，现场推理 0 次。原测试输出中的模型尝试次数来自存档。原构建、签名、审批、Head、Rust 存储和真实 NSH Headless 流程均执行。三次构建成功，三包独立验签通过且与候选 BLOB 逐字节一致。第三版故障对照实际报 `TS1109`，旧页能重开并拖动。后续合法第三版交接后撤票，启用拒绝，两个旧页重开入口均拒绝。

只读回查 SQLite 完整性为 `ok`。5 条请求中两条旧待办仍为 `pending`，首版和改版各启用 1 次，第三版仍为 `chat_claimed`，启用 0 次。3 候选、3 交接、1 待恢复意图、5 次启动，当前版本及信任下限均为 2，Head 为 7。标题「旅行分账（离线草稿）」及权重 `[4,7,7]` 保留，页面金额为 6667、11667、11666 分，合计 30000 分。

首次 `make native` 在个人专用缓存缺 `syn 3.0.10`，改用本机已有 Cargo 缓存，锁文件不变。N08 临时提取先漏了 `personal/policy.rs` 和 `split.rs`，之后缺 `plan_compile.py`。补齐后外层沙箱与页面自带沙箱嵌套报 `sandbox_apply: Operation not permitted`。分开编译和执行，沿用原页面沙箱及无网络容器后通过。部分 `rust-objcopy` 因缺 `libLLVM.dylib` 无法剥离调试信息，生成的测试程序仍实际执行通过。

## 复跑

在仓库根目录执行，使用已有离线缓存、固定输入和 NSH 源码 `9b9260cd8ce04e797729e424c6188f79715bce85`。两配置完整库测、围栏、启动失败的命令和固定输入摘要见 [PR 1 复跑](../task-6b1e4c0a9d27/PR1_RESULTS.md#复跑)。下列命令沿用该节的 `job`、`sandbox` 和工具链。

```sh
export PAWKO_CARGO_HOME="$PWD/build/task-f77315418bd4-cargo"
export CARGO_HOME="$PAWKO_CARGO_HOME" CARGO_NET_OFFLINE=true PYTHONDONTWRITEBYTECODE=1
export GIT_NO_LAZY_FETCH=1 CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=4
job=$(mktemp -d /private/tmp/pwm.XXXXXX)
sandbox='(version 1)(allow default)(deny network* (remote ip))(deny process-exec (regex #"/(java|javac|jar|jpackage|jlink|javadoc|javap|javaw|ant|gradle|gradlew|kotlinc|kotlin)$"))'
bash personal/evidence/task-068da8869f93/run.sh "$job/s"
bash personal/evidence/task-70ef976bdaa5/run.sh "$job/preview"
bash personal/evidence/task-f932b7730a5a/run.sh "$job/lifecycle"
export CARGO_TARGET_DIR="$job/s/target"
/usr/bin/sandbox-exec -p "$sandbox" cargo build --offline --locked --manifest-path personal/shared/Cargo.toml --features experimental-build-activation
(cd personal && /usr/bin/sandbox-exec -p "$sandbox" python3 -B -m unittest -v test_plan_compile)
for target in native native-test; do
  CARGO_HOME="$HOME/.cargo" /usr/bin/sandbox-exec -p "$sandbox" make "$target" NATIVE_TARGET="$job/native-target"
done
```

受保护重装沿用原夹具，仅将临时脚本的源码基线替换为当前合并树。

```sh
export PAWKO_REMOVAL_MODE=check
prior="$PWD/personal/evidence/task-33735c8c0a77"
revision="$PWD/personal/evidence/task-645686726445"
here="$PWD/personal/evidence/task-8bf8385bf3f5"
tree=$(git rev-parse 'HEAD^{tree}')
git show cf56c9adb10e:personal/evidence/task-33735c8c0a77/run.sh \
  | /usr/bin/python3 -B "$revision/wire.py" runner \
  | /usr/bin/python3 -B "$here/wire.py" runner \
  | sed "s/^base=.*$/base=$tree/" > "$job/protected.sh"
/bin/bash "$job/protected.sh" "$job/protected" "$prior" "$revision" "$here"
```

N08 在临时副本中只替换模型调用，保留请求核对和一次派发标记。使用本机已有镜像 `bbf0c3acf77c`，原测试规定 `--pull=never --network none`。编译阶段使用外层沙箱，执行时由页面子进程各自应用原沙箱。

```sh
fixture=personal/evidence/task-6b1e4c0a9d27
mkdir "$job/replay"
git archive HEAD personal/shared personal/trust personal/{policy,split}.rs \
  personal/{plan_compile,plan_host_compile,plan_probe}.py "$fixture" | tar -x -C "$job/replay"
python3 -B - "$job/replay/$fixture" <<'PY'
from pathlib import Path
import sys
path = Path(sys.argv[1]) / 'native/tests/n08_flow.rs'
s = path.read_text()
a = s.index('    let worker =', s.index('fn launch_model'))
b = s.index('    Ok(())\n}', a)
s = s[:a] + '''    let fixed = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("observed");
    let name = format!("model-{phase}.json");
    let expected = if phase == FIRST { CREATE } else { REVISE };
    assert_eq!(job.prompt, expected);
    assert_eq!(job.base.is_some(), phase == REQ);
    assert_eq!(base.is_some(), phase == REQ);
    if let Some(prior) = base {
        assert_eq!(prior, jsonfile(&fixed.join("model-create.json"))["raw_plan"]);
        assert_eq!(job.base.as_ref().unwrap().build, 1);
    }
    assert_eq!(jsonfile(&fixed.join(&name))["accepted"], true);
    fs::copy(fixed.join(&name), d.join(&name)).map_err(|e| e.to_string())?;
    println!("REPLAY {phase} no model invocation");
''' + s[b:]
path.write_text(s)
PY
export PAWKO_DOCKER="$HOME/.local/bin/docker" PAWKO_OFFLINE_DIR="$job/current"
export CARGO_TARGET_DIR="$job/n08-target"
manifest="$job/replay/$fixture/native/Cargo.toml"
/usr/bin/sandbox-exec -p "$sandbox" cargo test --offline --locked --manifest-path "$manifest" --features experimental --test n08_flow --no-run
cargo test --offline --locked --manifest-path "$manifest" --features experimental --test n08_flow \
  -- --ignored --exact continuous_offline_recovery --test-threads=1 --nocapture
for n in 1 2 3; do
  /usr/bin/sandbox-exec -p "$sandbox" /tmp/pawko-nsh-v08-100/nsh/bin/nsh verify \
    "$PAWKO_OFFLINE_DIR/v$n.nshpkg" --offline --root "$PAWKO_OFFLINE_DIR/root.pub"
done
```

检查了依赖树、进程采样、动态链接和产物，未发现 Java 运行时或 Java 构建产物。未启动真实模型、正式平台、真机或原播报，未验证跨端同步及正式授权。
