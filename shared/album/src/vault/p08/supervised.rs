//! Shared synthetic review and protected write fixtures for supervised built-ins.
use super::*;
pub(crate) const TASK: &str = ID;
pub(crate) const DEVICE: &str = MAC;
pub(crate) const PACKAGE: &str = EXPORTER;
pub(crate) const OPERATION: &str = OP;

pub(crate) fn storage(path: &Path) -> NativeVault {
    NativeVault::open(File::open(path).unwrap(), [27; 32], "fixture-user".into(), MAC.into()).unwrap()
}

pub(crate) fn run(path: &Path, approve: bool) -> ! {
    review(path, approve);
    std::process::exit(74)
}

pub(crate) fn review(path: &Path, approve: bool) {
    let vault = storage(path);
    let mut phone = Phone::new(Offer::inspect(true), path.join("synthetic-source"));
    let grants = phone.consent(&FILES);
    let reply=phone.dispatch(&grants, |wire, first| {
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
        Reply::Unknown
    });
    assert!(matches!(reply, Reply::Unknown));
    assert_eq!(phone.calls.submissions, 1);
}

pub(crate) fn verify(vault: &NativeVault) -> Option<String> {
    probe(vault)
}

pub(crate) fn permission(action: &str) -> Scope {
    scope(MAC, action, if action == "album.read" { "received-selection" } else { "private-album" })
}

pub(crate) fn render_review(
    vault: &NativeVault,
    task: &mut AlbumTask,
    policy: &Policy,
    access: &RuntimeAccess<'_>,
) -> Vec<u8> {
    let pngs = [RED, BLUE].map(|data| STANDARD.decode(data).unwrap());
    let photos: Vec<_> =
        pngs.iter().enumerate().map(|(i, data)| crate::agent::Photo { data, captured_at: i as i64 }).collect();
    let binding = access.runtime.effective(access.ticket, policy).unwrap();
    let html = task
        .preview(
            policy,
            &permission("export.confirm"),
            &permission("album.read"),
            1,
            task.snapshot().revision,
            &task.lease().token(),
            &photos,
            binding,
            access,
            |t| vault.checkpoint(t).map_err(|_| ()),
        )
        .unwrap();
    let text = std::str::from_utf8(&html).unwrap();
    assert!(text.contains("封面 · 第 2 张") && text.find(BLUE).unwrap() < text.find(RED).unwrap());
    assert_eq!(text.matches("<figure>").count(), 2);
    let markers = text.matches("<meta name=photo-").count();
    if binding.package_version == crate::services::CANDIDATE {
        for (i, photo) in pngs.iter().enumerate() {
            assert!(text.contains(&format!(
                "photo-{} content=\"{}\"",
                i + 1,
                STANDARD.encode(Sha256::digest(photo))
            )));
        }
        assert_eq!(markers, 2);
    } else {
        assert_eq!(markers, 0);
    }
    eprintln!(
        "P09 preview={}@{} per_source_digests={markers} cover=2 bytes={} digest={}",
        binding.package,
        binding.package_version,
        html.len(),
        task.bound_preview_digest().unwrap()
    );
    html
}

/// Count entry to the actual encrypted writer. Only the acknowledgement is lost.
pub(crate) struct Lost<'a> {
    pub host: NativeAlbumHost<'a>,
    pub calls: usize,
}
impl AlbumTaskHost for Lost<'_> {
    fn checkpoint(&mut self, t: &AlbumTask) -> Result<(), ()> {
        self.host.checkpoint(t)
    }
    fn recheck(&mut self) -> bool {
        self.host.recheck()
    }
    fn write_and_readback(&mut self, op: &str, permit: WritePermit<'_>) -> Result<String, ()> {
        self.calls += 1;
        self.host.write_and_readback(op, permit)?;
        Err(())
    }
    fn readback(&mut self, _: &str, _: ReadPermit<'_>) -> Result<Option<String>, ()> {
        panic!("unexpected reconciliation")
    }
}
pub(crate) fn writer<'a>(vault: &'a NativeVault, policy: &'a Policy, task: &AlbumTask, html: Vec<u8>) -> Lost<'a> {
    let grant = permission("export.write");
    assert!(MockAuth::default()
        .challenge(policy, &grant, OP, Response::Approved)
        .unwrap()
        .current(policy, &grant, OP));
    Lost { host: NativeAlbumHost::new(vault, policy, grant, task, OP.into(), html).unwrap(), calls: 0 }
}
