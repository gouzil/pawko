"""Wire the existing activation, receipt and Headless fixtures in the temporary copy."""
from pathlib import Path
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


tests = Path(sys.argv[1])
harness = tests / "activation_transaction.rs"
source = harness.read_text()
source = edit(source, "mod live;", "mod live;\nmod install;")
source = edit(source, "    live::run();", "    install::run();")
source = edit(source, 'const PAGE: &str = "build";', 'const PAGE: &str = "main-conversation";')
source = edit(
    source,
    '        "page" => child_page(),',
    '''        "page" => child_page(),
        "n01-reopen" => n02::page(mode),
        mode if mode.starts_with("install-") => install::child(mode),''',
)
source = edit(
    source,
    '    let bootstrap = fs::read(public.join("bootstrap.nshpkg")).unwrap();',
    "    let bootstrap = Vec::new();",
)
source = edit(
    source,
    '    let v2 = live::read_revision(&public.join("v2.nshpkg"));',
    '    let v2 = install::read_page_revision(&public.join("v2.nshpkg"));',
)
source = edit(
    source,
    '    let source2 = String::from_utf8(live::read_revision(&public.join("bundle-2.js"))).unwrap();',
    '    let source2 = String::from_utf8(install::read_page_revision(&public.join("bundle-2.js"))).unwrap();',
)
harness.write_text(source)

evidence = tests.parents[2]
upgrade = evidence / "task-e96c89e9d370/upgrade.rs"
source = upgrade.read_text()
source = edit(source, 'const NEXT: &str = "revision-three";', "const NEXT: &str = REQ;")
source = edit(
    source,
    "impl UpgradeAuthority for HeadFiles {",
    """impl UpgradeAuthority for HeadFiles {
    fn approved_first(&self, initial: [u8; 32], request: &str) -> Result<Vec<u8>, String> {
        if request != BASE_REQ || self.pointer()? != (0, initial) {
            return Err("first approval scope mismatch".into());
        }
        let history = fs::read_to_string(self.dir.join("accepted.log"))
            .map_err(|_| "first initialization history missing")?;
        if history.lines().count() != 1 || !publishes(&self.dir).is_empty() {
            return Err("first initialization history unsettled".into());
        }
        let decision: Value = serde_json::from_slice(
            &fs::read(self.dir.join("decision.json")).map_err(|_| "first decision unavailable")?,
        ).map_err(|_| "invalid first decision")?;
        if decision["prior"] != json!((0, initial)) || decision["approved"] != true {
            return Err("first install not approved".into());
        }
        serde_json::to_vec(&decision["record"]).map_err(|e| e.to_string())
    }
""",
)
upgrade.write_text(source)

receipt = evidence / "task-0b7ffcbd7bd7/receipt.rs"
source = receipt.read_text()
source = edit(source, "pub(super) fn grant(", "pub(crate) fn grant(")
source = edit(
    source,
    "    for (index, line) in log.lines().enumerate() {",
    """    let first = log.lines().next().is_some_and(|line| {
        serde_json::from_str::<Value>(line).is_ok_and(|entry| entry["version"] == 0)
    });
    let origin = usize::from(!first);
    for (index, line) in log.lines().enumerate() {""",
)
source = edit(source, 'if entry["version"] != index + 1', 'if entry["version"] != index + origin')
source = edit(
    source,
    "            if record[key] != entry[key] {",
    '''            if key == "operation" && first && index == 0 && record[key].is_null() && entry[key] == "" {
                continue;
            }
            if record[key] != entry[key] {''',
)
source = edit(
    source,
    "if log.lines().count() as u64 != version",
    "if log.lines().count() as u64 != version + u64::from(first)",
)
receipt.write_text(source)

page = tests / "n02.rs"
source = page.read_text()
start = source.index("    let source = live::CREATE;")
end = source.index("    db.execute_batch(", start)
source = source[:start] + source[end:]
source = edit(source, 'let base = mode == "n02-base";', 'let base = matches!(mode, "n02-base" | "n01-reopen");')
start = source.index("    let prepared = if base {")
end = source.index("    let expected = if base", start)
source = source[:start] + """    let digest = if base { &ctx.arts.hash1 } else { &ctx.arts.hash2 };
    let prepared = h.begin_start_experimental(&st, &o, APP, digest, mode, &t, &ctx.head).unwrap();
""" + source[end:]
source = edit(
    source,
    "    if base {\n        let defaults",
    """    let edited = (30000, Some(0), [9, 10, 10], [9310, 10345, 10345]);
    if mode == "n01-reopen" {
        view_receipt(&app, &calls, &db, "first_reopen", open, edited);
        assert_eq!(writes(&db), initial_writes);
        println!("N01_REOPEN_OK");
    } else if base {
        let defaults""",
)
source = edit(
    source,
    '        println!("N02_BASE_OK");',
    """        let before = writes(&db);
        app.drag(ADULT, Point::new(Points(-30.), Points(0.)), DragOptions::default()).unwrap();
        settle(&mut app);
        view_receipt(&app, &calls, &db, "first_drag", update, edited);
        assert_eq!(writes(&db), before + 1);
        println!("N02_BASE_OK");""",
)
source = edit(source, '"revision_preserved", open, equal', '"revision_preserved", open, edited')
page.write_text(source)
