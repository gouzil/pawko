"""Reuse the fixed personal experiment's file adapter in the temporary Android build."""

import ast
import re
import subprocess
import sys
from pathlib import Path

BASE = "aeb0afb61bbc971e105d432c851e0ee6fb720fc2"
PIN = "ca6ab0fa5c629dfb0adc177b17061932a2bb2070"
E = "personal/evidence/"
out = Path(sys.argv[1]).resolve()
assert out.parent == Path.cwd() / "build" and out.name.startswith("nsh-split-window.")


def read(commit, path):
    return subprocess.check_output(["git", "show", f"{commit}:{E}{path}"], text=True)


def section(source, first, last):
    return first + source.split(first, 1)[1].split(last, 1)[0]


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


native = read(BASE, "task-a0b854a2883a/native/tests/activation_transaction.rs")
adapter = "".join([
    section(native, "fn hash(", "fn initial_input"),
    section(native, "fn installation_slot(", "fn job_path"),
    section(native, "struct CasLock {", 'struct NoProofHead'),
    section(native, "impl pawko_personal_shared::experimental_activation::ActivationHeadStore for HeadFiles",
            "fn append_log("),
    section(native, "fn publishes(", "fn add_fault("),
    section(native, "fn digest_bytes(", "#[cfg(not"),
])
adapter = re.sub(r'^\s*#\[cfg\(feature = "(?:experimental|upgrade|receipts)"\)\]\s*$', "", adapter,
                 flags=re.MULTILINE)
adapter = edit(adapter, "upgrade::receipt::publication", "receipt::publication")
adapter += '#[cfg(any(feature = "first-recovery", feature = "protected-hot", feature = "retained-protected"))]\n'
adapter += section(native, "fn tree_hashes(", '#[cfg(feature = "experimental")]\nfn make_tree_readonly')

wire = ast.parse(read(PIN, "task-824e719fbdc2/wire.py"))
first_insert, = [node.value for node in ast.walk(wire) if isinstance(node, ast.Constant)
                 and isinstance(node.value, str) and "fn approved_first" in node.value]
upgrade = section(read(PIN, "task-e96c89e9d370/upgrade.rs"), "impl UpgradeAuthority for HeadFiles", "fn successor")
upgrade = edit(upgrade, "impl UpgradeAuthority for HeadFiles {", first_insert.rstrip())
upgrade = edit(upgrade, "request != NEXT", "request != REQ")
upgrade = edit(upgrade, '    #[cfg(feature = "receipts")]\n', "")

receipt = read(PIN, "task-0b7ffcbd7bd7/receipt.rs").split("fn confirm(", 1)[0]
receipt = edit(receipt, "ApprovalInspection, ", "")
receipt = edit(receipt, ", confirm_handoff_experimental,\n    inspect_upgrade_readonly,", ",")
for call in ast.walk(wire):
    if not isinstance(call, ast.Call) or not isinstance(call.func, ast.Name) or call.func.id != "edit":
        continue
    if len(call.args) == 3 and isinstance(call.args[0], ast.Name) and all(
        isinstance(arg, ast.Constant) for arg in call.args[1:]
    ):
        before, after = (arg.value for arg in call.args[1:])
        if any(marker in before for marker in ("fn grant", "log.lines()", "index + 1", "record[key] != entry[key]")):
            receipt = edit(receipt, before, after)

first = read(PIN, "task-824e719fbdc2/install.rs")
decision = section(first, "fn decision(", "pub(super) fn child(")
decision = edit(decision, "upgrade::receipt::grant", "receipt::grant")
decision = edit(decision, "live::CREATE", "CREATE")
decision = edit(decision, 'println!(\n        "N01_DECISION', 'log::warn!(\n        "N01_DECISION')
decision = edit(
    decision,
    'approved={approved} package={package_digest}",\n        std::process::id()',
    'approved={approved} package={package_digest} request_digest={stored} output={} caps={} run={RUN_ID}",\n'
    '        std::process::id(), decision["record"]["output_digest"], decision["record"]["capabilities_digest"]',
)
prompts = "".join(
    line.removeprefix("pub(super) ") + "\n"
    for line in read(PIN, "task-9db13283055d/live.rs").splitlines()
    if line.startswith(("pub(super) const CREATE:", "pub(super) const REVISE:"))
)
assert len(prompts.splitlines()) == 2
(out / "src/first_adapter.rs").write_text(adapter + upgrade + decision + prompts)
(out / "src/first_receipt.rs").write_text(receipt)
management = out / "app_management.rs"
if management.exists():
    source = management.read_text()
    # Android's existing trusted outer AppView owns the local controls.
    # Keep the original selected-app adapter and action implementation.
    adapter = source.split("pub const ACTIONS", 1)[0]
    adapter = edit(adapter, "use nsh_engine::{Bundle, HostChannel};", "use nsh_engine::HostChannel;")
    adapter = edit(adapter, "sync::{Arc, Mutex},", "sync::Arc,")
    adapter += section(source, "pub struct SelectedApp", "pub fn bundle(")
    adapter += "pub(super) fn perform(" + source.split("fn perform(", 1)[1]
    (out / "src/app_management.rs").write_text(adapter)
print(f"N01_PROTECTED_INPUT core={PIN} file_adapter={BASE}")
