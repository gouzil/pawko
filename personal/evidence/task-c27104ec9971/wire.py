"""Attach N03 to the archived personal test target only."""
from pathlib import Path
import shutil
import sys

tests = Path(sys.argv[1])
view = tests / "offline_model" / "view.rs"
model = tests / "offline_model.rs"


def replace(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


source = model.read_text()
branch = source.index('        "fresh" => {')
start = source.index('            fs::create_dir(&fresh)', branch)
end = source.index('            view::run(d, &fresh, 2, "fresh");', start)
# Share the existing empty-install workflow, including its normal candidate approval.
install = ''.join(line[8:] for line in source[start:end].splitlines(keepends=True))
install = install.replace('fs::create_dir(&fresh)', 'fs::create_dir(fresh)')
install = install.replace('host(&fresh)', 'host(fresh)')
# Current default preview intentionally refuses the historical conversation request.
# Stage only ordinary request metadata, keeping the independently authorized chain below it.
first = install.index('    let q = issue(&mut h, "fresh", "conversation.queue");')
last = install.index('    let pkg =', first)
install = install[:first] + '    view::n03::stage_install_request(fresh);\n' + install[last:]
install = replace(install, '    let digest = digest(&pkg);',
                  '    let digest = fs::read_to_string(d.join("v2.sha256")).unwrap();')

source = source[:start] + '            install_fresh(d, &fresh);\n' + source[end:]
source += """
fn install_fresh(d: &Path, fresh: &Path) {
    let public = root(d);
    let approved = caps();
""" + install + "}\n"
tag = 'fn signed_pages_without_model() {\n    let d = PathBuf::from(env::var("PAWKO_REPLAY_DIR").unwrap());'
source = replace(source, tag, tag + """
    let n03 = env::var("PAWKO_N03_PHASE").unwrap();
    if n03 != "sign" {
        view::n03::phase(&d, &n03);
        return;
    }""")
# Reuse the existing signing inputs and tool. Produce one candidate and the public trust seed.
start = source.index('    let mut store =', source.index(tag))
end = source.index('    let approved = caps();', start)
source = source[:start] + """    fs::write(d.join("bootstrap.nshpkg"), &seed).unwrap();
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
""" + source[end:]
start = source.index('    let trust_dir = d.join("trust");', start)
end = source.index('    let expected =', start)
source = source[:start] + source[end:]
source = source[:source.index('    let mut packages = Vec::new();', start)] + """
    let source = fs::read(d.join("output-2/build/bundle.js")).unwrap();
    assert_eq!(digest(&source), expected[1]);
    let contents = Contents::new(
        App { id: APP.into(), name: "synthetic".into(), version: "1".into(), build: 2 },
        String::from_utf8(source).unwrap(),
    ).capabilities(approved.unwrap());
    let pkg = build(&contents, &key, &cert).unwrap();
    fs::write(d.join("v2.nshpkg"), &pkg).unwrap();
    fs::write(d.join("v2.sha256"), digest(&pkg)).unwrap();
    println!(
        "SIGN pid={} package={} source={} not_before={} not_after={}",
        std::process::id(), digest(&pkg), expected[1], now - 60, now + 3600,
    );
}
""" + source[source.index('fn install_fresh', start):]
start = source.index('    let retention =', source.index(tag))
end = source.index('    let key = SecretKey::generate()', start)
source = source[:start] + source[end:]
source = replace(source, '    let public = root.public();\n    let expected =', '    let expected =')
model.write_text(source)

source = view.read_text()
source = replace(source, 'mod cycles;', 'mod cycles;\n#[path = "n03.rs"]\npub(super) mod n03;')
source = replace(source, '    let mut h = host(installation);', '''
    let mut h = if mode.starts_with("n03-") {
        n03::open_host(installation, mode)
    } else {
        host(installation)
    };'''.lstrip('\n'))
source = replace(source, '    if mode == "create" {', '''    if mode.starts_with("n03-") {
        assert_eq!(verified.app.id, APP);
        assert_eq!(verified.app.version, "1");
        assert_eq!(verified.app.build, 2);
        assert_eq!(trust.accepted_build(APP), Some(2));
        println!("VERIFY mode={mode} id={APP} version=1 build=2 package={} source={} caps={captext}",
            digest(&pkg), digest(&built));
        n03::exercise(installation, mode, &mut app, &shared);
    } else if mode == "create" {''')
view.write_text(source)
shutil.copyfile(Path(__file__).with_name("n03.rs"), view.with_name("n03.rs"))
