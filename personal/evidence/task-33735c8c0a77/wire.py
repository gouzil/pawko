"""Add the concurrency observations to a temporary copy of the first-install fixture."""
from pathlib import Path
import sys


def edit(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


tests = Path(sys.argv[1])
fixture = tests / "activation_transaction.rs"
source = fixture.read_text()
source = edit(source, "mod install;", "mod install;\nmod race;")
source = edit(
    source,
    '        mode if mode.starts_with("install-") => install::child(mode),',
    '''        mode if mode.starts_with("install-") => install::child(mode),
        "race-worker" => race::child(),''',
)
source = edit(
    source,
    "        upgrade::receipt::publication(self, prior, approved)",
    '''        race::inside_receipt()?;
        upgrade::receipt::publication(self, prior, approved)''',
)
source = edit(
    source,
    '        let kind = match phase {',
    '''        if phase == "confirmed" {
            race::inside_confirmation().map_err(|_| PublishError::Unavailable)?;
        }
        let kind = match phase {''',
)
fixture.write_text(source)

install = tests / "install.rs"
source = install.read_text()
source = edit(
    source,
    '''    let mut plan = None;
    claim(&sc, &public, |request| {
        plan = Some(live::generate(&job, "create", request, None)?);
        Ok(())
    });''',
    '''    claim(&sc, &public, |request| {
        live::generate(&job, "create", request, None)?;
        fs::write(job.join("build-dispatched"), b"one replay build").map_err(|e| e.to_string())
    });''',
)
start = source.index("    for (name, mode) in [")
end = source.index("\nfn decision(", start)
source = source[:start] + '''    race::verify(&sc, &db, &public_dir.join("v1.nshpkg"));
}
''' + source[end:]
install.write_text(source)
