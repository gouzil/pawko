#!/bin/sh
# 把证据输出里的本机绝对路径替换为占位写法（不改变任何数字、结果、命令与结论）：
#   <工作树根>    -> $WORKSPACE
#   <$NSH_BIN>    -> $NSH_BIN
#   <$NSH_SOURCE> -> $NSH_SOURCE
#   其余 <$HOME>  -> ~
# 用法：sh docs/evidence/v09-p03-p04-host/sanitize.sh < raw.txt > evidence.txt
# 重新生成 v09-host.txt / recipes.txt / release-hygiene.txt 时，把命令输出经本脚本过滤。
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
escape() { printf '%s' "$1" | sed 's/[\\&|]/\\&/g'; }
script=$(mktemp)
trap 'rm -f "$script"' EXIT
: > "$script"
add() {
  [ -n "$1" ] || return 0
  printf 's|%s|%s|g\n' "$(escape "$1")" "$2" >> "$script"
}
add "$root" '$WORKSPACE'
add "${NSH_BIN:-}" '$NSH_BIN'
add "${NSH_SOURCE:-}" '$NSH_SOURCE'
add "${HOME:-}" '~'
sed -f "$script"
