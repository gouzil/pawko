"""Assemble a disposable candidate from the fixture and the exact model output."""
import hashlib
import pathlib
import shutil
import sys

root = pathlib.Path(__file__).resolve().parent
out = pathlib.Path(sys.argv[1])
fragment = (root / "model-reset.generated.txt").read_text()
if hashlib.sha256(fragment.encode()).hexdigest() != "5797b7971c0cfd737b90bf4f9c8d6e80865f81c98e8dcede2bfe5aabe0169fac":
    raise ValueError("model fragment differs from observed result")
if any(token in fragment for token in ("import", "fetch", "Storage", "host.", "require", "eval")) or "onPress={resetHalf}" not in fragment:
    raise ValueError("unexpected dependencies or interaction")
shutil.copytree(root, out, ignore=shutil.ignore_patterns("signer", "__pycache__"))
page = out / "page.tsx"
source = page.read_text()
marker = '    <Text>{`Adult A ${fmt(amounts()[0])}`}</Text>'
if source.count(marker) != 1: raise ValueError("fixture marker changed")
if source.count('  const fmt = (cents: number)') != 1: raise ValueError('fixture callback marker changed')
source = source.replace('  const fmt = (cents: number)',
    '  function resetHalf() { a.set(2); b.set(2); child.set(1); void save(); }\n  const fmt = (cents: number)')
page.write_text(source.replace(marker, '    ' + fragment + '\n' + marker))
test = out / "App.test.tsx"
source = test.read_text().replace('  await app.press("label:Add ten");',
    '  await app.press("label:Reset half shares");\n  await app.waitFor("Adult A 120.00");\n  expect(app.texts()).toContain("Adult B 120.00");\n  expect(app.texts()).toContain("Child 60.00");\n  await app.press("label:Add ten");')
test.write_text(source)
