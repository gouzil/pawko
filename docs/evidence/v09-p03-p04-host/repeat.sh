#!/bin/sh
# 复现事项 105 第一阶段（P03/P04 宿主接线）的证据。
# 用法：sh docs/evidence/v09-p03-p04-host/repeat.sh [all|p03-p04]
# 默认在无 Java 的隔离 PATH 下运行：先跑新增场景，再跑八条既有配方。
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
cd "$root"

: "${PATH_NOJAVA:=/tmp/pawko105-nojava/bin}"
: "${RUST_TOOLCHAIN_BIN:=$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin}"
: "${CARGO_HOME:=/tmp/pawko105-cargo}"
: "${TMPDIR:=/tmp/pawko105-tmp}"
: "${NSH_BIN:=$HOME/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-official/nsh/bin/nsh}"
: "${NSH_SOURCE:=$HOME/orca/workspaces/pawko/pawko-android-nsh-v08/build/nsh-mac-source}"
# 只使用无 Java 的隔离 PATH；工具链 bin 仅在隔离目录缺 rustdoc 时补入（该目录无 java/javac/jar）。
PATH="$PATH_NOJAVA"
if ! command -v rustdoc >/dev/null 2>&1 && [ -d "$RUST_TOOLCHAIN_BIN" ]; then
  PATH="$PATH:$RUST_TOOLCHAIN_BIN"
fi
export PATH
export CARGO_HOME TMPDIR
export PAWKO_OFFLINE_CARGO_HOME="${PAWKO_OFFLINE_CARGO_HOME:-$CARGO_HOME}"
export NSH_BIN NSH_SOURCE

if command -v java >/dev/null 2>&1 || command -v javac >/dev/null 2>&1 || command -v jar >/dev/null 2>&1; then
  echo "repeat.sh: java/javac/jar must not be on PATH" >&2
  exit 2
fi

# 输出经 sanitize.sh 过滤：把本机绝对路径替换为 $WORKSPACE / $NSH_BIN / $NSH_SOURCE / ~/...，
# 保证重新生成证据时不会带回绝对路径；命令退出码保持原样。
sanitize="$root/docs/evidence/v09-p03-p04-host/sanitize.sh"
run() {
  log=$(mktemp)
  rc=0
  "$@" > "$log" 2>&1 || rc=$?
  sh "$sanitize" < "$log"
  rm -f "$log"
  return "$rc"
}

mode="${1:-all}"
run just v09-p03-p04-host-test
if [ "$mode" = "all" ]; then
  for recipe in build-pawko-main build-pawko-companion mac-shell-test window-test native-test \
                mac-v07-host-test mac-native-session-test mac-core-contract-test; do
    echo "== just $recipe"
    run just "$recipe"
  done
fi
