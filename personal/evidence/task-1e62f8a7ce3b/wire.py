"""Reuse the pinned N05 fixture and sandbox in a disposable directory."""
from pathlib import Path
import shutil
import sys

stage = Path(sys.argv[1])


def replace(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


runner = stage / "run.sh"
source = runner.read_text()
for old, new in [
    ('root=$(git -C "$here" rev-parse --show-toplevel)', 'root=${PAWKO_N05_WORKSPACE:?}'),
    ("base=49feeca439d62ebf9b9496e7383b17dffdc63f21", "base=19f1a301d1fdea9ccc405ddfd5e11b4d99287026"),
    ('cp "$here/n05.rs" "$job/$native/tests/"', 'cp "$here/"{n05.rs,copy_probe.rs} "$job/$native/tests/"'),
    ('("revoked", "issued"):', '("revoked", "issued", "copy-live", "copy-restart"):'),
    ('for case_name in revoked issued; do', 'for case_name in revoked issued copy-live copy-restart; do'),
    ('    for phase in initial reopen; do', '    for phase in initial reopen; do\n        if [[ "$case_name:$phase" == copy-live:reopen ]]; then continue; fi'),
    ('"$job/"{revoked,issued}-{initial,reopen}.log | sort -u | wc -l | tr -d \' \')" = 4',
     '"$job/"{revoked,issued,copy-restart}-{initial,reopen}.log "$job/copy-live-initial.log" | sort -u | wc -l | tr -d \' \')" = 7'),
    ('"$job/revoked/positive/"Pawko-*.html', '"$job/"{revoked,copy-live,copy-restart}/positive/Pawko-*.html'),
]:
    source = replace(source, old, new)
runner.write_text(source)

fixture = stage / "n05.rs"
source = fixture.read_text()
for old, new in [
    ("use base64::{", '#[path = "copy_probe.rs"]\nmod copy_probe;\n\nuse base64::{'),
    ("fn copy_with_gate(dir: &Path, snapshot: &Snapshot, data: &[u8]) {",
     "fn copy_with_gate(dir: &Path, snapshot: &Snapshot, data: &[u8]) -> Vec<u8> {"),
    ('    println!("EVENT verified_copy_gate=written gate_pid={pid}");',
     '    println!("EVENT verified_copy_gate=written gate_pid={pid}");\n    output.stdout'),
    ('    copies: usize,', '    copies: usize,\n    gate_calls: usize,\n    gate_reply: Option<Vec<u8>>,'),
    ('                        copy_with_gate(target, self.task.snapshot(), &bytes);\n'
     '                        assert_eq!(sha(&fs::read(target.join(COPY_NAME)).unwrap()), digest);',
     '                        self.gate_calls += 1;\n'
     '                        self.gate_reply = Some(copy_with_gate(target, self.task.snapshot(), &bytes));'),
    ('    let (mut page, shared) = open_page(\n        owner,\n        Album {',
     '    let album = Album {'),
    ('            copies: 0,\n            actions: vec![],\n        },\n    );',
     '            copies: 0,\n            gate_calls: 0,\n            gate_reply: None,\n            actions: vec![],\n        };\n'
     '    if case.starts_with("copy-") {\n        copy_probe::run(owner, album, &dir, &case, reopened);\n        return;\n    }\n'
     '    let (mut page, shared) = open_page(owner, album);'),
]:
    source = replace(source, old, new)
fixture.write_text(source)
shutil.copyfile(Path(__file__).with_name("copy_probe.rs"), stage / "copy_probe.rs")
