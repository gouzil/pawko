## 来源

- 来源：v07 分支 `gouzil/pawko-mac-desktop-v07` 提交 `38ecf564506fef3252a210578f4d6452f351df2e`（2026-12-29 12:30:44 +0800，该文件最后一次改动）。
- 文档日期：2026-12-29。
- 性质：这是旧 AppKit 宿主（`PawkoTest.app` / `mac/Companion.swift`）下的隔离或合成证据，属于历史快照，不代表现版产品壳已通过。

# P08 Mac 隔离接收端与回读证据

本轮沿用共用 `ef2b42a4f4fecb4daded63b4cf3ea54eedb59344` 的独立调试 example，Mac 端无需另写传输协议。源代码和协议以该提交 `shared/album/src/vault/p08/isolated.rs`、`shared/album/src/vault/p08.rs`、`shared/album/tests/p08_host.py` 以及 `docs/evidence/p08-phone-restart/README.md` 为准。它只接受合成安装、固定素材与模拟审批。正式 Mac 应用保持锁定。双方须使用同版原生夹具。

## 离线重建

在含该提交的原仓库根执行。使用当前用户的私有临时目录，提前提供独立离线 Cargo 缓存和原生工具链绝对路径。用新的安装对进行下一场景，保留同轮状态直到收到验收结论。

```sh
set -eu
umask 077
BASE=$(mktemp -d /private/tmp/pawko-mac-p08.XXXXXXXX)
mkdir -m 700 "$BASE/source" "$BASE/scratch" "$BASE/mac" "$BASE/target"
git archive ef2b42a4f4fecb4daded63b4cf3ea54eedb59344 shared/album > "$BASE/source.tar"
tar -xf "$BASE/source.tar" -C "$BASE/source"
TC="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin"
env -i PATH="$TC:/usr/bin:/bin:/usr/sbin:/sbin" CARGO_HOME="$CARGO_HOME" TMPDIR="$BASE/scratch" \
  CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$BASE/target" RUSTC="$TC/rustc" \
  "$TC/cargo" build --offline --locked --manifest-path "$BASE/source/shared/album/Cargo.toml" \
  --features experimental-p08-fixture --example p08-isolated
BIN="$BASE/target/debug/examples/p08-isolated"
MAC_PRIVATE="$BASE/mac"
```

由控制器提供同一组 32 位小写十六进制 RUN，严格串行。手机端和 Mac 端的 TMPDIR 必须相互独立。Mac 控制器每次新开以下进程，沿用本安装 MAC_PRIVATE 和 RUN，转交一条 UTF-8 JSON 加 LF，含换行不超过 4096 字节，立即 flush；stdout 与 stderr 各自留证。仅本地管道，超时、错误、断流或证据不完整时停在待核实。

```sh
env -i PATH=/usr/bin:/bin TMPDIR="$MAC_PRIVATE" "$BIN" mac "$RUN"
```

- 只将手机 send 的 submitted.frame 值原样转给 receive。确认 review 中执行者、任务、操作、封面 2 和 red.png、blue.png 两项素材，write_calls 必须是 0。review 字符串用于当前 Mac 审核。先留待确认，reject 须为 denied 且 0，拒绝后旧审批仍 denied。
- 独立新场景，经显式测试批准再用 approve，要求 written 且 write_calls=1。另一个新场景用 approve-loss，要求退出 73、stdout 空，保留 stderr 中操作绑定的 write_calls=1 receipt=lost。不得在未知结果后补批或重新投递素材。
- 写后原手机 recover 返回 pending，payload_bytes=0、submissions=0。原样保留 pending.frame 供原安装 Mac 重开查询，只转 query。unknown 继续待核实。verified.frame 才交手机 accept。控制器保留同安装、同操作完整的每次动作、输出计数、退出码、回读摘要与 stderr，避免把恢复过程算成新导出。

## 独立核对

PENDING 指向手机 recover 的原始 pending 单行响应，仅保存到本轮私有目录。提供同版本原生调试产物、原 Mac 安装和原 RUN，关闭对该安装的并行访问，再运行：

```sh
/usr/bin/python3 tools/verify-mac-p08.py "$BIN" "$MAC_PRIVATE" "$RUN" < "$PENDING"
```

核对脚本仅接受 pending 查询，启动两次 Mac query，逐次检查 stderr 许可回读、固定合成任务与内容摘要、产物 inode 和密文摘要，输出脱敏结果。回执交付由控制器原样转交，对比双方的同一回执。原端启动、协议流和动作记录仍由控制器保管。

断言 status=verified、cover=2、write_calls=0，且 frame 的 install、task、operation、executor 和 digest 均与原回执匹配。stderr 应有 delivery_reads=1、write_calls=0、cover=2 和对应的 verified 摘要。Rust probe 在授权后用原任务和操作绑定的只读许可读取密文结果，校验摘要及 HTML 中“封面 · 第 2 张”、蓝图排在红图前、两图各一次。只读比对查询前后同一私有目录下 out_* 的数量、inode 和密文摘要，检测替换或改写。验收次数由唯一一次批准的计数、故障退出记录及完整查询记录共同佐证。

**证据限制**：query 的 write_calls 仅表示当次导出调用数，现有协议没有历史累计写入审计计数。即使已核实，probe 也会 rebind_view 并 checkpoint，首次恢复还可能更新核对状态。这里是导出零补写；本轮以控制器审批及查询完整记录核对导出次数。

## 本轮 Mac 独立实测

原生 arm64，稳定 rustc 1.99.1，私有 target、空白名单环境、离线锁定构建成功，otool 显示仅 libiconv 和 libSystem。自有 0700 空安装单测写完 LF 保持 stdin 打开，错误安装号退出 2 且 stdout 空，有效查询及重开再次查询均退出 0 返回 unknown、write_calls=0，输出文件数始终为 0。第一次手拼请求把 query 键误写为 operation，退出 2，改按固定源的 query_bytes 复验通过。联测请直接转发原查询帧。未重跑手机收发、批准或导出，成功导出和封面断言为共用代码核对，实际双端由 Android 统筹留证。真实配对、系统身份、权限、目录同意、受保护密钥、防回滚与网络故障仍待测。
