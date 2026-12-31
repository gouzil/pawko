"""Expose the pinned core's own isolated test journals inside a temporary archive."""

from pathlib import Path
import sys

src = Path(sys.argv[1]).resolve()
if (
    not src.parents[3].name.startswith("native-p08-dual.")
    or src.parts[-3:] != ("shared", "album", "src")
    or src.parents[3].parent != Path.cwd() / "build"
):
    raise RuntimeError("isolated build required")
file = src / "voice_service.rs"
core, tests = file.read_text().split("#[cfg(test)]\nmod tests {", 1)
journal = tests.split("    struct Room(PathBuf);", 1)[0].replace("    mod mute;", "")
journal = journal.replace(
    "        process::{Command as ProcessCommand, Stdio},", ""
).replace("        time::Duration,", "")
journal = journal.replace("AtomicU64, ", "").replace("io::{Read, Write}", "io::Write")
journal = journal.replace("path::{Path, PathBuf}", "path::PathBuf")
file.write_text(core + "mod isolated {" + journal + """
    pub(super) fn open(root: PathBuf) -> Box<dyn Journal> {
        Box::new(FileJournal::new(root, Arc::new(AtomicU8::new(FAULT_NONE)), Arc::default()))
    }
}
pub fn test_journal(root: std::path::PathBuf) -> Box<dyn Journal> { isolated::open(root) }
""")
file = src / "interaction.rs"
core, tests = file.read_text().split("#[cfg(test)]", 1)
journal = tests.split("    fn fixture()", 1)[0].split("mod tests {", 1)[1]
file.write_text(core + "mod isolated {" + journal + """
    pub(super) fn open() -> Box<dyn Journal> { Box::new(MemoryJournal::default()) }
}
pub fn test_journal() -> Box<dyn Journal> { isolated::open() }
""")
