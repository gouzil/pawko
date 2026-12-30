"""Append-only effect observations in the disposable Rust archive."""
from pathlib import Path
import sys

root = Path(sys.argv[1])
if root.resolve().parent.parent.parent.parent != Path.cwd() / "build":
    raise RuntimeError("isolated build tree required")


def before(file, marker, statement):
    path = root / file
    source = path.read_text()
    if source.count(marker) != 1:
        raise RuntimeError("unexpected probe site: " + file)
    path.write_text(source.replace(marker, statement + "\n" + marker))


# All probes write only event types, never resources, frames, or task IDs.
with (root / "src/lib.rs").open("a") as lib:
    lib.write("""
fn catalog_event(kind: &str) {
    use std::io::Write;
    let mut log = std::fs::OpenOptions::new().create(true).append(true)
        .open("/data/user/0/com.example.pawkop01catalog/files/effects").unwrap();
    writeln!(log, "{kind}").unwrap();
}
""")
before("vendor/policy.rs", "        self.grants.insert(scope)", "        crate::catalog_event(&scope.action);")
before("src/services.rs", "self.active=Some(binding.clone());", 'crate::catalog_event("activate");')
before("src/vault/p08.rs", "let data = fs::read(self.source.join(name)).unwrap();", 'crate::catalog_event("read_png");')
before("src/vault/p08.rs", "relay(&wire, true)", 'crate::catalog_event("submit");')
before("src/vault/p08.rs", 'let confirm = scope(MAC, "export.confirm", "private-album");', 'crate::catalog_event("export");')
