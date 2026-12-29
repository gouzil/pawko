#!/bin/sh
# The enclosing Android runner owns the temporary directory and removes it on exit.
set -eu
umask 077
out=$1
shared=$2
: "${CARGO_HOME:?offline test cache required}" "${RUSTC:?native rustc required}"
[ "$(stat -f '%u:%Lp' "$out")" = "$(id -u):700" ]
pin=714a4bd9e57e4b04b04688c695ac4966a1697771
mkdir "$out/mac-window" "$out/mac-window/home" "$out/review-source" "$out/mac-window/cargo"
git archive "$pin" tools/build-mac-p08-window.sh test/mac-p08-window/Review.swift | tar -x -C "$out/review-source"
[ "$(git hash-object "$out/review-source/tools/build-mac-p08-window.sh")" = "$(git rev-parse "$pin:tools/build-mac-p08-window.sh")" ]
[ "$(git hash-object "$out/review-source/test/mac-p08-window/Review.swift")" = "$(git rev-parse "$pin:test/mac-p08-window/Review.swift")" ]
rg -Fq "archive $shared shared/album" "$out/review-source/tools/build-mac-p08-window.sh"
# git archive in the pinned script must resolve paths from the snapshot root.
objects=$(git rev-parse --path-format=absolute --git-path objects)
git init -q "$out/review-source"
printf '%s\n' "$objects" > "$out/review-source/.git/objects/info/alternates"
echo "P08_MAC_PIN $pin"
for home in "$CARGO_HOME" "$PWD/build/mac-cross-cargo"; do
    for kind in cache index; do
        mkdir -p "$out/mac-window/cargo/registry/$kind"
        /usr/bin/ditto --norsrc --noextattr "$home/registry/$kind" "$out/mac-window/cargo/registry/$kind"
    done
done
env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$out/mac-window/home" \
  NSH_SOURCE="$PWD/build/nsh-mac-source" NSH_BIN="$PWD/build/nsh-official/nsh/bin/nsh" \
  CARGO_HOME="$out/mac-window/cargo" RUST_TOOLCHAIN_BIN="${RUSTC%/*}" \
  CARGO_BUILD_JOBS=6 CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_DEV_STRIP=none \
  sh "$out/review-source/tools/build-mac-p08-window.sh" "$out/mac-window"
