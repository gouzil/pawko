"""Extend only the archived personal integration test in this temporary installation."""
from pathlib import Path
import shutil
import sys

job = Path(sys.argv[1])
album = job / "shared/album/src"
driver = Path("tests/offline_model")
base = Path("tests/offline_model.rs")
# FileJournal and Room are the same test-only fixture used by the prior N07 probe.
source = (album / "voice_service.rs").read_text()
fixture = source.split("mod tests {", 1)[1].split("    use super::*;", 1)[1].split("    #[test]", 1)[0]
fixture = fixture.split("    fn result_digest(")[0].replace("        process::{Command as ProcessCommand, Stdio},", "")
fixture = fixture.replace('"synthetic-user"', '"alice"').replace('"synthetic-mac"', '"test-device"')
assert "impl Journal for FileJournal" in fixture and "fn setup(" in fixture
Path("tests/fixture.inc").write_text(fixture)

# D03 owner check and D04 progress model have no standalone public dispatcher.
scenario = (album / "d_scenarios.rs").read_text()
model = scenario[scenario.index("#[derive", scenario.index("fn digest(")):scenario.index("fn list_view(")]
handler = scenario[scenario.index("fn control("):scenario.index("#[test]", scenario.index("fn control("))]
assert "struct AlbumProgress" in model and "fn confirm_pause" in model
assert "ScriptedCommand::ResumeAlbum" in handler
Path("tests/scene.inc").write_text(model + handler)
shutil.copyfile(Path(__file__).with_name("voice.rs"), driver / "voice.rs")

# The old mock imports crate::policy. Both pinned revisions have identical source blobs.
def edit(path, changes):
    code = path.read_text()
    for old, new in changes:
        assert code.count(old) == 1, old
        code = code.replace(old, new)
    path.write_text(code)


edit(base, [("mod policy;", "use pawko_album::policy;")])
edit(driver / "view.rs", [("mod p07;", 'mod p07;\n#[path = "voice.rs"]\nmod voice;')])

hooks = [
    ("let mut policy = Policy::default();",
     "let (mut policy, mut voice) = super::voice::Driver::new(shared, phase);"),
    ("let result = reserve(id, answer,", """voice.begin(shared, &policy, id);
            let result = reserve(id, answer,"""),
    ("policy.revoke(&directory);\n        let refused", """policy.revoke(&directory);
        voice.begin(shared, &policy, "revoked-before");
        let refused"""),
    ('let old = reserve(', '''voice.begin(shared, &policy, "revoked-after");
        let old = reserve('''),
    ('assert!(policy.grant(directory.clone()));\n        assert_eq!(save(&old,',
     '''voice.begin(shared, &policy, "regrant");
        assert!(policy.grant(directory.clone()));
        assert_eq!(save(&old,'''),
    ('let mut view = shared.lock().unwrap();\n        let h = &mut view.h;',
     '''voice.begin(shared, &policy, "owner-fence");
        let mut view = shared.lock().unwrap();
        let h = &mut view.h;'''),
    ('gesture(page, shared, &db, "stale-claim", false);',
     '''voice.blocked(shared, &policy);
        gesture(page, shared, &db, "stale-claim", false);'''),
]
for event in ['id', '"revoked-before"', '"revoked-after"', '"regrant"']:
    point = f'gesture(page, shared, &db, {event}, true);'
    indent = " " * (12 if event == "id" else 8)
    hooks.append((point, f"voice.finish(shared, &policy, {event});\n{indent}assert_eq!(files(d), 0);\n{indent}{point}"))
hooks.append(('let (count, inputs) = snapshot(&db);', '''voice.check(phase);
    let (count, inputs) = snapshot(&db);'''))
edit(driver / "p07.rs", hooks)
