"""Hook the N04 probe only into a disposable copy of the personal test host/page."""
import hashlib
from pathlib import Path
import shutil
import sys

here = Path(__file__).resolve().parent
tests = Path(sys.argv[1])
source_path = Path(sys.argv[2])

app = source_path / "App.tsx"
original = app.read_bytes()
assert hashlib.sha256(original).hexdigest() == "ba47f5d1d23d7ebe64e8cbc194c7f07d174add471b0d5374ce40b9d65f07f52f"
text = original.decode()
assert text.count("\n</View>; }") == 1
app.write_text('import { ManualBoundaryProbe } from "./ManualBoundaryProbe";\n' +
               text.replace("\n</View>; }", "\n  <ManualBoundaryProbe />\n</View>; }", 1))
shutil.copyfile(here / "ManualBoundaryProbe.tsx", source_path / "ManualBoundaryProbe.tsx")

model = tests / "offline_model.rs"
source = model.read_text()
start = source.index("fn signed_pages_without_model() {")
fixture = source.index("    let key = SecretKey::generate()", start)
stop = source.index("    let expected = [", fixture)
end = source.index("\n}", stop) + 2
source = source[:start] + '''fn signed_pages_without_model() {
    let d = PathBuf::from(env::var("PAWKO_REPLAY_DIR").unwrap());
    let phase = env::var("PAWKO_N04_PHASE").unwrap();
    if phase != "setup" {
        view::n04::phase(&d, &phase);
        return;
    }
''' + source[fixture:stop] + '''    view::n04::install(&d, &key, &cert, &t);
}''' + source[end:]
model.write_text(source)
view = tests / "offline_model/view.rs"
source = view.read_text()
assert source.count("mod cycles;") == 1
view.write_text(source.replace("mod cycles;", 'mod cycles;\n#[path = "n04.rs"]\npub(super) mod n04;'))
path = tests / "offline_model/retention.rs"
source = path.read_text()
assert source.count("fn show(lines:") == 1
path.write_text(source.replace("fn show(lines:", "pub(super) fn show(lines:"))
shutil.copyfile(here / "n04.rs", tests / "offline_model/n04.rs")
