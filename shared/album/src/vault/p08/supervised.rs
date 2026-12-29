//! P10 uses the existing synthetic handoff and the real fenced export inside the owned child.
use super::*;
pub(crate) const TASK: &str = ID;
pub(crate) const DEVICE: &str = MAC;
pub(crate) const PACKAGE: &str = EXPORTER;
pub(crate) const OPERATION: &str = OP;

pub(crate) fn storage(path: &Path) -> NativeVault {
    NativeVault::open(File::open(path).unwrap(), [27; 32], "fixture-user".into(), MAC.into()).unwrap()
}

pub(crate) fn run(path: &Path, approve: bool) -> ! {
    let vault = storage(path);
    let mut phone = Phone::new(Offer::inspect(true), path.join("synthetic-source"));
    let grants = phone.consent(&FILES);
    phone.dispatch(&grants, |wire, first| {
        assert!(first);
        let digest = export(&vault, delivery(wire).unwrap(), Export::Review);
        let task = vault.restore(ID).unwrap();
        assert_eq!(task.snapshot().status, Status::Review);
        assert!(!task.snapshot().confirmed);
        assert_eq!(task.bound_preview_digest(), Some(digest.as_str()));
        let pid = std::process::id();
        let progress = task.progress();
        eprintln!("P10 pid={pid} built_in={EXPORTER} task={ID} review=1 cover=2 progress={progress} digest={digest} confirmed=false");
        if approve {
            submit(&vault, wire);
            panic!("expected injected exit after guarded export");
        }
        std::process::exit(74)
    });
    panic!("synthetic dispatch denied")
}

pub(crate) fn verify(vault: &NativeVault) -> Option<String> {
    probe(vault)
}
