"""Attach the N02 page probe to the pinned experimental activation fixture."""
from pathlib import Path
import sys

tests = Path(sys.argv[1])
file = tests / "activation_transaction.rs"
source = file.read_text()


def edit(old, new):
    global source
    assert source.count(old) == 1, old
    source = source.replace(old, new)


edit('''    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../task-3e584a018c3b/observed/generated-bundle.js")''',
     '    fixture_path().join("bundle-2.js")')
edit("    experimental_matrix(&job, &arts);", "    n02::run(&job, &arts);")
edit("        \"page\" => child_page(),", """        "page" => child_page(),
        "n02-base" | "n02-revision" | "n02-reopen" => n02::page(mode),""")
edit('const APP: &str = "com.example.n07.healthy";', '''const APP: &str = "com.example.chat-split";
mod n02;''')
begin = source.index('        let w = issue(&mut h, "draft.write", "good", BASE_REQ);',
                     source.index("fn setup_scenario("))
end = source.index('        h.execute(|s| s.preview_candidate(&p, APP, BASE_REQ', begin)
source = source[:begin] + '''        let p = issue(&mut h, "version.preview", "good", BASE_REQ);
        let e = issue(&mut h, "version.enable", "good", BASE_REQ);
        let o = issue(&mut h, "version.open", "good", BASE_REQ);
        n02::stage_base(&install);
''' + source[end:]
before_setup = source[:source.index("fn setup_scenario(")]
after_setup = source[source.index("#[cfg(feature = \"experimental\")]\nfn experimental_matrix"):]
source = source[len(before_setup):len(source) - len(after_setup)]
edit('        let cq = issue(&mut h, "conversation.queue", PAGE, REQ);', '''        drop(h);
        let sc = Scenario { install: install.clone(), head: head.clone() };
        print!("{}", child_ok("n02-base", &sc.envs(), "N02_BASE_OK"));
        let mut h = open_host(&install);
        let cq = issue(&mut h, "conversation.queue", PAGE, REQ);''')
edit('prompt: "synthetic revision".into(),', 'prompt: n02::REVISION.into(),')
edit('assert_eq!(job.prompt, "synthetic revision");', 'assert_eq!(job.prompt, n02::REVISION);')
file.write_text(before_setup + source + after_setup)
