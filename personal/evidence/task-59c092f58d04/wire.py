"""Build the unchanged N05 gate and exercise the personal copy receipt in Headless."""
from pathlib import Path
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


stage = Path(sys.argv[1])
runner = stage / "run.sh"
source = runner.read_text()
source = edit(source, 'root=$(git -C "$here" rev-parse --show-toplevel)', 'root=${PAWKO_N05_WORKSPACE:?}')
source = edit(source,
              'git -C "$root" archive "$base" "$native" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"',
              '''owner=e82064bf816b68233b83b04ae8e65411a98e292a
echo "personal_rust_host=$owner"
git -C "$root" archive "$base" "$native" | tar -xf - -C "$job"
git -C "$root" archive "$owner" personal/policy.rs personal/split.rs personal/shared personal/trust | tar -xf - -C "$job"''')
source = edit(source, 'cp "$here/n05.rs" "$job/$native/tests/"',
              'cp "$here/"{n05.rs,durable_probe.rs,copy_receipt.rs} "$job/$native/tests/"')
source = edit(source, '("revoked", "issued"):', '("revoked", "issued", "durable-normal", "durable-restart", "durable-unknown"):')
start = source.index('for case_name in revoked issued; do')
end = source.index('\nfile "$exe"', start)
source = source[:start] + """
audit_copy() {
    python3 -B - "$1" "$2" <<'PYDISK'
import hashlib, json, pathlib, sys
install, phase = pathlib.Path(sys.argv[1]), sys.argv[2]
copies = list((install / "positive").iterdir())
assert len(copies) == 1
copy = copies[0]
metadata = copy.stat()
bytes_ = copy.read_bytes()
assert bytes_ == (install / "private-album.html").read_bytes()
result = [copy.name, metadata.st_dev, metadata.st_ino, metadata.st_size,
          metadata.st_mtime_ns, hashlib.sha256(bytes_).hexdigest()]
audit = install / "independent-disk-audit.json"
if phase == "initial":
    audit.write_text(json.dumps(result))
else:
    assert json.loads(audit.read_text()) == result
print(f"DISK_OBSERVER case={install.name} phase={phase} copies=1 sha256={result[-1]} changed_after_initial=0")
PYDISK
}

tests=0
for case_name in revoked issued durable-normal durable-restart durable-unknown; do
    for phase in initial reopen revoked-reopen; do
        if [[ "$case_name:$phase" == durable-normal:reopen ]]; then continue; fi
        if [[ "$phase" == revoked-reopen && "$case_name" != durable-restart ]]; then continue; fi
        profile="$job/sandbox.sb"
        if [[ "$phase" == revoked-reopen ]]; then
            profile="$job/revoked-copy.sb"
            cp "$job/sandbox.sb" "$profile"
            printf '(deny file-read* (subpath "%s"))\\n(deny file-write* (subpath "%s"))\\n' \\
                "$job/$case_name/positive" "$job/$case_name/positive" >> "$profile"
            echo 'CASE_SANDBOX revoked-reopen denies target directory file reads and writes'
        fi
        label="$case_name-$phase"
        PAWKO_N05_CASE="$case_name" PAWKO_N05_PHASE="$phase" PAWKO_N05_DIR="$job/$case_name" \\
            observe "$label" -f "$profile" "$exe" --ignored --exact album_preview_and_export --nocapture
        cat "$job/$label.log"
        grep -F '1 passed; 0 failed' "$job/$label.log" >/dev/null
        tests=$((tests + 1))
        if [[ $case_name == durable-* ]]; then audit_copy "$job/$case_name" "$phase"; fi
    done
done
test "$tests" = 10
test "$(awk '/^N05 case=/{print $4}' "$job/"*-initial.log "$job/"*-reopen.log | sort -u | wc -l | tr -d ' ')" = 10
""" + source[end:]
runner.write_text(edit(source, 'echo N05_OFFLINE_NO_JAVA_OK', 'echo N05_DURABLE_COPY_OFFLINE_NO_JAVA_OK'))

fixture = stage / "n05.rs"
source = edit(fixture.read_text(), "use base64::{", '#[path = "durable_probe.rs"]\nmod durable_probe;\n\nuse base64::{')
source = edit(source, '    let reopened = phase == "reopen";', '    let reopened = phase != "initial";')
source = edit(source, '    let positive = dir.join("positive").canonicalize().unwrap();\n    if !reopened && !interrupted {',
              '''    let durable = case.starts_with("durable-");
    let positive = if durable { dir.join("positive") } else { dir.join("positive").canonicalize().unwrap() };
    if durable {
        durable_probe::fixture_policy(&mut policy, &dir, &phase);
    } else if !reopened && !interrupted {''')
source = edit(source, '            "reopened-view".into(),', '            format!("album-{phase}"),')
source = edit(source, '    let (mut page, shared) = open_page(\n        owner,\n        Album {', '    let album = Album {')
source = edit(source, '            actions: vec![],\n        },\n    );', '''            actions: vec![],
        };
    if durable {
        durable_probe::run(owner, album, &case, &phase, &positive);
        return;
    }
    let (mut page, shared) = open_page(owner, album);''')
fixture.write_text(source)
