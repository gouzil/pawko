"""Keep the fixed personal management action implementation in the Android probe."""

import sys
from pathlib import Path

out = Path(sys.argv[1]).resolve()
assert out.parent == Path.cwd() / "build" and out.name.startswith("nsh-split-window.")
source = (out / "app_retained.rs").read_text()
imports = source.split("pub const ACTIONS", 1)[0].replace(
    "use nsh_engine::{Bundle, HostChannel};", "use nsh_engine::HostChannel;"
)
selection = (
    "pub struct ReinstallSelection"
    + source.split("pub struct ReinstallSelection", 1)[1].split("pub fn bundle(", 1)[0]
)
actions = "pub(super) fn perform(" + source.split("\nfn perform(", 1)[1]
(out / "src/retained_adapter.rs").write_text(imports + selection + actions)
