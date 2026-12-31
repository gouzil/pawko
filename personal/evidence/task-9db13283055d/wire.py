"""Connect the archived activation and page fixtures to one live local run."""
from pathlib import Path
import sys

tests = Path(sys.argv[1])
file = tests / "activation_transaction.rs"
source = file.read_text()


def edit(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new)


source = edit(source, 'const APP: &str = "com.example.n07.healthy";',
              'const APP: &str = "com.example.chat-split";\nmod live;\nmod n02;')
source = edit(source, '    parent();', '    live::run();')
source = edit(source, '        "page" => child_page(),', '''        "page" => child_page(),
        "live-base-preview" | "live-base-enable" => live::base_review(mode),
        "n02-base" | "n02-revision" | "n02-reopen" => n02::page(mode),''')
source = edit(source, '    let v2 = fs::read(public.join("v2.nshpkg")).unwrap();',
              '    let v2 = live::read_revision(&public.join("v2.nshpkg"));')
source = edit(source, '    let source2 = fs::read_to_string(public.join("bundle-2.js")).unwrap();',
              '    let source2 = String::from_utf8(live::read_revision(&public.join("bundle-2.js"))).unwrap();')
if (tests / "first.rs").is_file():
    source = edit(source, "mod live;", "mod live;\nmod first;")
    source = edit(source, "    live::run();", "    first::run();")
    source = edit(source, '        "page" => child_page(),',
                  '        "page" => child_page(),\n        mode if mode.starts_with("first-") => first::review(mode),')
file.write_text(source)

page = tests / "n02.rs"
source = page.read_text()
source = edit(source, '    let source = "isolated signed N02 base fixture";',
              '    let source = live::CREATE;')
source = edit(source, '(28000, Some(0), [10; 3], [9334, 9333, 9333])', 'equal')
start = source.index('            enter(&mut app, FARE, "12");')
end = source.index('            enter(&mut app, FARE, "0");', start)
source = source[:start] + source[end:]
source = edit(source, '            enter(&mut app, FARE, "0");',
              '''            let before_fare = writes(&db);
            enter(&mut app, FARE, "0");
            assert_eq!(writes(&db), before_fare + 1);''')
page.write_text(source)
