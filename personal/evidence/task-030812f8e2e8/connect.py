"""Attach only to the disposable offline_model integration test."""
from pathlib import Path
import shutil
import sys

job = Path(sys.argv[1])
tests = Path("tests")
view = tests / "offline_model/view.rs"
for source in [
    job / "shared/album/src/mock_auth.rs",
    job / "shared/album/vendor/policy.rs",
    job / "personal/shared/tests/support/auth_anchor.rs",
]:
    shutil.copyfile(source, tests / source.name)

# Use the original durable challenge and synthetic create-new sink verbatim.
prior = (job / "personal/evidence/task-e5a64a8617dd/p07_durable.rs").read_text()
pieces = [prior[prior.index("const APP:"):prior.index("const TEST:")],
          prior[prior.index("const OLD:"):prior.index("fn personal_scope()")],
          prior[prior.index("fn scope()"):prior.index("fn host(")],
          prior[prior.index("fn claim("):prior.index("fn child(")]]
(tests / "offline_model/durable.inc").write_text("".join(pieces))
shutil.copyfile(Path(__file__).with_name("p07.rs"), tests / "offline_model/p07.rs")
main = tests / "offline_model.rs"
main.write_text(main.read_text() + "\nmod mock_auth;\nmod policy;\nmod auth_anchor;\n")

code = view.read_text()


def inject(old, new):
    global code
    assert code.count(old) == 1, old
    code = code.replace(old, new)


inject('mod cycles;', 'mod cycles;\n#[path = "p07.rs"]\nmod p07;')

inject('assert_eq!(phase, "reopen");\n        assert_eq!(count(), 1);', '''assert!(matches!(phase, "reopen" | "fresh" | "verify"));
        let checkpoint = d.join("p07-checkpoint.json");
        if phase == "reopen" {
            assert_eq!(count(), 1);
            assert_eq!(saved, fs::read_to_string(d.join("updated-input.json")).unwrap());
        } else {
            let prior = jsonfile(&checkpoint);
            assert_eq!(prior["inputs"], saved);
            assert_eq!(prior["audit"], count());
        }''')
inject('        assert_eq!(\n            saved,\n            fs::read_to_string(d.join("updated-input.json")).unwrap()\n        );\n        pawko_personal_trust::verify(', '        pawko_personal_trust::verify(')
inject('    let before_other: String = Connection::open(d.join("state.sqlite"))', '''    if matches!(phase, "reopen" | "fresh" | "verify") {
        assert_eq!(prepared.package, packages[2]);
        p07::run(d, phase, &mut page, &shared, &saved);
        cycles::stop(page);
        cycles::stop(other_page);
        return;
    }
    let before_other: String = Connection::open(d.join("state.sqlite"))''')
view.write_text(code)
