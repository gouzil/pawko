"""Compile the fixed directory adapter in the Android test host without stdio."""

import hashlib
import sys
from pathlib import Path

out = Path(sys.argv[1]).resolve()
assert out.parent == Path.cwd() / "build" and out.name.startswith("native-p08-dual.")
source = (out / "source/shared/album/src/bin/pawko-album-gate.rs").read_bytes()
blob = hashlib.sha1(f"blob {len(source)}\0".encode() + source).hexdigest()
assert blob == "be1f839544d74e09ae24bb2d165d8434befe936c"
helpers, pipe = source.decode().split("fn main() -> io::Result<()> {")
assert pipe.count("let response=match line.ok()") == 1
request = pipe.split("let response=match line.ok()")[1].split(";\n        writeln!")[0]
inline = helpers.replace("self, BufRead, ", "")
(out / "src/n05_gate.rs").write_text(
    inline + "pub(super) fn submit(line: &str) -> &'static str {\n"
    "match Some(line)" + request + "\n}\n"
)
print(f"N05_FIXED_ADAPTER blob={blob} request_validation_and_copy_body_preserved=1")
