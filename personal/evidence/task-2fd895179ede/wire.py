"""Attach the probe to the existing hosts in the disposable archive only."""
from pathlib import Path
import shutil
import sys

tests = Path(sys.argv[1])


def insert(path, old, new):
    source = path.read_text()
    assert source.count(old) == 1
    path.write_text(source.replace(old, new))


insert(tests / "offline_model.rs", "fn signed_pages_without_model() {",
       """fn signed_pages_without_model() {
    if let Ok(phase) = env::var("PAWKO_N06_PHASE") {
        view::n06::run(&phase);
        return;
    }""")
insert(tests / "offline_model/view.rs", "mod cycles;",
       'mod cycles;\n#[path = "n06.rs"]\npub(super) mod n06;')
for helper in ("show", "open_page", "exercise"):
    insert(tests / "offline_model/retention.rs", f"fn {helper}(", f"pub(super) fn {helper}(")
shutil.copyfile(Path(__file__).with_name("n06.rs"), tests / "offline_model/n06.rs")
