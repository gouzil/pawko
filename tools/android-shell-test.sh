#!/bin/sh
set -eu

. "$(dirname -- "$0")/android-shell-common.sh"

trap cleanup_nsh_patches EXIT HUP INT TERM
resolve_nsh
prepare_nsh_patches

for recipe in \
  native-test \
  window-test \
  build-pawko-main \
  build-pawko-companion \
  mac-shell-test \
  android-shell-test \
  android-shell-build \
  android-shell-screenshot; do
  grep -Eq "^${recipe}:" "$ROOT/justfile" || fail "justfile is missing recipe: $recipe"
done
printf '✓ justfile keeps the macOS and Android shell entry points\n'

python3 - "$ROOT" <<'PY'
import json
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
theme = json.loads((root / "shared/theme/pawko-shell.json").read_text())["cssVars"]
light, dark = theme["light"], theme["dark"]
required = {
    ("light", "paper"): "#f9f5ef",
    ("light", "cardP"): "#fffefa",
    ("light", "ink"): "#302922",
    ("light", "orange"): "#c9521b",
    ("light", "brand"): "#ef6e2d",
    ("light", "rose"): "#fce6df",
    ("light", "red"): "#c14731",
    ("dark", "rose"): "#422824",
    ("dark", "red"): "#ff8277",
    ("dark", "softgreen"): "#213a30",
    ("dark", "green"): "#79d6a8",
}
for (scheme, name), expected in required.items():
    actual = (light if scheme == "light" else dark).get(name)
    if actual != expected:
        raise SystemExit(f"{scheme}.{name}: expected {expected}, got {actual}")
if theme["theme"].get("mapAction") != "#147a64":
    raise SystemExit("theme.mapAction must be #147a64")

source = "\n".join(
    (root / "android" / name).read_text()
    for name in ("App.tsx", "Shell.tsx", "TestControls.tsx")
)
used = set(re.findall(r'token\("([^"]+)"\)', source))
declared = set(theme["theme"]) | set(light) | set(dark)
# `brand` stays in the shared theme for future shell reuse. The
# Android cat blush is the prototype illustration constant #f0794b.
allowed_unused = {"brand"}
unused = sorted(declared - used - allowed_unused)
missing = sorted(used - declared)
if unused:
    raise SystemExit(f"unused Android shell theme tokens: {unused}")
if missing:
    raise SystemExit(f"undeclared Android shell theme tokens: {missing}")
if "brand" in used:
    raise SystemExit("brand token must stay unused in the Android shell")
shell_art = (root / "android" / "shell-art.ts").read_text()
if "#f0794b" not in shell_art:
    raise SystemExit("shell-art.ts must keep the #f0794b blush illustration constant")
print("✓ Android shell theme tokens are wired and match the prototype")
PY

rust_bin=$(rust_bin_dir)
cargo="$rust_bin/cargo"
rustc="$rust_bin/rustc"
target=${CARGO_TARGET_DIR:-$ROOT/build/android-shell-target}
offline=${OFFLINE:-0}
if [ "$offline" = 1 ]; then
  offline_flag=--offline
else
  offline_flag=
fi

(
  cd "$ROOT/android"
  run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
    PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    CARGO_TARGET_DIR="$target" \
    PAWKO_SHELL_TEST=1 \
    "$NSH_BIN" check "$ROOT/android/App.tsx" $offline_flag
)

(
  cd "$ROOT/android"
  run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
    PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    CARGO_TARGET_DIR="$target" \
    PAWKO_SHELL_TEST=1 \
    "$NSH_BIN" check "$ROOT/android/AppTestEntry.tsx" $offline_flag
)

(
  cd "$ROOT/android"
  run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH \
    PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    CARGO_TARGET_DIR="$target" \
    PAWKO_SHELL_TEST=1 \
    "$NSH_BIN" test "$ROOT/android" $offline_flag
)

(
  cd "$ROOT/android/native"
  run_without_java env -u JAVA_HOME -u JDK_HOME -u CLASSPATH -u PAWKO_SHELL_TEST \
    PATH="$rust_bin:/usr/bin:/bin:/usr/sbin:/sbin" \
    CARGO="$cargo" \
    RUSTC="$rustc" \
    CARGO_TARGET_DIR="$target/formal" \
    "$cargo" test $offline_flag
)
printf '✓ product-mode Rust tests reject the test-only entry\n'
