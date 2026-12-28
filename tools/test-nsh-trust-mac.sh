#!/bin/sh
set -eu
: "${NSH_SOURCE:?Set NSH_SOURCE to the official NSH v0.11.1 checkout}"
: "${PAWKO_SIGNED_FIXTURES:?Set PAWKO_SIGNED_FIXTURES to the isolated split test directory}"
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ "$(git -C "$NSH_SOURCE" rev-parse HEAD)" = 9b9260cd8ce04e797729e424c6188f79715bce85 ]
[ -z "$(git -C "$NSH_SOURCE" status --porcelain)" ]
check() { [ "$(shasum -a 256 "$PAWKO_SIGNED_FIXTURES/$1" | cut -d ' ' -f 1)" = "$2" ]; }
case "${PAWKO_TRUST_TEST_KIND:-split}" in
  split)
    check 1.nshpkg 8ad6c2945879189efc15970ac1f170b99175db250c288ef64ecc5f7bab63be51
    check 2.nshpkg 909a9c3d635d6955c7f3c29b5e45867af564bb5d6a1a3c8c410fc7b387b995b7
    check root.pub 8c1aeba473be9135e4a5e1ee9a3aea4cdd8ee7da862c4b3087a5f377ebcd40f1 ;;
  plan)
    check plan-1.nshpkg 21b608f77f8434a511cda509d2815876078776ce5679022f643ce0defacce0f8
    check plan-2.nshpkg e6420463386c408a8499fd741bb95068ff28999922a5036f09e67b94a89f8156
    check root.pub dd6b39dd003018dd27c8cc3316f1a3505ecbbe770e5425f8bf42b0f83bf09aca ;;
  host-plan)
    check plan-1.nshpkg 09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6
    check plan-2.nshpkg 171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb
    check root.pub f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85 ;;
  *) echo 'Unknown isolated fixture' >&2; exit 1 ;;
esac
work=$(mktemp -d "${TMPDIR:-/tmp}/pawko-nsh-trust.XXXXXXXX")
mkdir -p "$work/trust/src" "$work/harness/src"
cp "$root/mac/nsh-trust-check/trust.rs" "$work/trust/src/lib.rs"
cp "$root/mac/nsh-trust-check/main.rs" "$work/harness/src/main.rs"
cp "$root/mac/nsh-trust-check/Cargo.lock" "$work/harness/Cargo.lock"
python3 - "$work" "$NSH_SOURCE" <<'PY'
import json,sys
from pathlib import Path
work=Path(sys.argv[1]); package=json.dumps(str(Path(sys.argv[2])/'crates/nsh-package'))
(work/'trust/Cargo.toml').write_text('[package]\nname="pawko-personal-trust"\nversion="0.1.0"\nedition="2024"\n[dependencies]\nnsh-package={path='+package+'}\nserde_json="1"\n')
(work/'harness/Cargo.toml').write_text('[package]\nname="pawko-trust-audit"\nversion="0.1.0"\nedition="2024"\n[dependencies]\npawko-personal-trust={path="../trust"}\nnsh-package={path='+package+'}\nserde_json="1"\n')
PY
CARGO_TARGET_DIR="$work/target" MACOSX_DEPLOYMENT_TARGET=15.2 cargo build --offline --locked --manifest-path "$work/harness/Cargo.toml"
"$work/target/debug/pawko-trust-audit" "$PAWKO_SIGNED_FIXTURES" "$work/store"
printf 'Isolated trust audit directory: %s\n' "$work"
