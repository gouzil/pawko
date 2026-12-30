"""Prepare a separate offline test signing round with the upstream N08 slider."""
import subprocess
import sys
from pathlib import Path

src, out = map(Path, sys.argv[1:3])
if sys.argv[3:] not in ([], ["--inflight"]):
    raise ValueError("expected optional --inflight")
signer = out / "signer"
signer.mkdir()
(signer / "src").mkdir()


def source(ref):
    return subprocess.check_output(["git", "show", ref], text=True)


handoff = "948c31b805f19afca1cd2b7b3e1804d352992c41:personal/evidence/task-e5a64a8617dd/android_signer/"
(signer / "Cargo.toml").write_text(source(handoff + "Cargo.toml"))
code = source(handoff + "src/main.rs")
if sys.argv[3:] == ["--inflight"]:
    # The original U signer pins both public JS bundles and the capability bytes.
    (signer / "Cargo.lock").write_text(source(handoff + "Cargo.lock"))
    (signer / "src/main.rs").write_text(code)
    for build in (1, 2):
        (out / f"bundle-{build}.js").write_bytes((src / f"verified-{build}.js").read_bytes())
    (out / "capabilities.json").write_bytes((src / "capabilities.json").read_bytes())
    sys.exit(0)
ref = source("6c9e73ce710decaf9355f5781c3033a01e7c0af2:personal/evidence/task-d4c94dd59161/native/tests/offline_n08.rs")
start = ref.index('let needle = "return __nsh_hv0;"')
end = ref.index("for (i, src)", start)
edit = ref[start:end]
if edit.count("Quick adjust") != 1 or code.count("let content = Contents::new(") != 1:
    raise ValueError("unexpected signer or fixture")
# The unmodified sources and capabilities are pinned by the original signer.
# The only transformation is the shared fixture's literal insertion before signing.
code = code.replace("let content = Contents::new(", '''
        let b = if i == 2 {
            let s2 = String::from_utf8(b)?;
            ''' + edit + '''
            s2.into_bytes()
        } else { b };
        let content = Contents::new(''')
code = code.replace('"source2_sha256":expected[1]', '"source2_sha256":hash(&packages[1].1)')
code = code.replace("run3 model-produced structure translated to checked TSX",
                    "N08 test copy with a hand-inserted Quick adjust control")
(signer / "src/main.rs").write_text(code)
for build in (1, 2):
    page = (src / f"verified-{build}.js").read_bytes()
    (out / f"bundle-{build}.js").write_bytes(page)
(out / "capabilities.json").write_bytes((src / "capabilities.json").read_bytes())
