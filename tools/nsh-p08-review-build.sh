#!/bin/sh
# The enclosing Android runner owns the temporary directory and removes it on exit.
set -eu
umask 077
out=$1
shared=$2
: "${CARGO_HOME:?offline test cache required}" "${RUSTC:?native rustc required}"
[ "$(stat -f '%u:%Lp' "$out")" = "$(id -u):700" ]
pin=714a4bd9e57e4b04b04688c695ac4966a1697771
mode=${3:-}
set --
if [ "$shared" = fef753bf31a8c7f1991a2ff43215d4f4de7d36e2 ]; then
    pin=54446f4d7a37e1c2ab8a7a6809112167c8b8c992
    set -- --refusal
fi
mkdir "$out/mac-window" "$out/mac-window/home" "$out/review-source" "$out/mac-window/cargo"
git archive "$pin" tools/build-mac-p08-window.sh test/mac-p08-window/Review.swift | tar -x -C "$out/review-source"
[ "$(git hash-object "$out/review-source/tools/build-mac-p08-window.sh")" = "$(git rev-parse "$pin:tools/build-mac-p08-window.sh")" ]
review="$out/review-source/test/mac-p08-window/Review.swift"
pinned_review=$(git rev-parse "$pin:test/mac-p08-window/Review.swift")
[ "$(git hash-object "$review")" = "$pinned_review" ]
if [ "$mode" = window-pair ]; then
    [ "$pin" = 714a4bd9e57e4b04b04688c695ac4966a1697771 ]
    git -C "$out/review-source" apply --no-index "$PWD/androidTest/p08/Review.gated.patch"
    echo "P08_MAC_REVIEW_GATED base=$pin:$pinned_review source=$(git hash-object "$review")"
fi
if [ "$#" = 1 ]; then
    rg -Fq "core=$shared" "$out/review-source/tools/build-mac-p08-window.sh"
    rg -Fq 'archive "$core" shared/album' "$out/review-source/tools/build-mac-p08-window.sh"
else
    rg -Fq "archive $shared shared/album" "$out/review-source/tools/build-mac-p08-window.sh"
fi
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
  sh "$out/review-source/tools/build-mac-p08-window.sh" "$@" "$out/mac-window"
