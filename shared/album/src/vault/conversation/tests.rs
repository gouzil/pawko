use super::*;
use crate::session::Evidence;
use std::{
    cell::{Cell, RefCell},
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
};

#[derive(Default)]
struct Login {
    locked: bool,
    grant: u64,
    login: u64,
    checks: u64,
    refuse_at: Option<u64>,
    wrong_version: bool,
}
impl Authority for Login {
    fn current(&mut self, scope: &Scope) -> Option<Evidence> {
        self.checks += 1;
        if self.locked || self.refuse_at == Some(self.checks) {
            return None;
        }
        Some(Evidence {
            scope: scope.clone(),
            session_id: format!("test-{}", self.login),
            grant_id: "grant".into(),
            grant_source: "isolated".into(),
            grant_generation: self.grant + 1,
            expires_at: 25,
            now: 10,
            checkpoint_version: 1,
            trusted_version: if self.wrong_version { 2 } else { 1 },
        })
    }
}

#[derive(Clone, Copy, Default)]
enum Failure {
    #[default]
    None,
    Unavailable,
    Reserve,
    Publish,
    Ack,
}
#[derive(Default)]
struct Anchor {
    head: RefCell<Option<Head>>,
    fail: Cell<Failure>,
}
impl HeadReader for Anchor {
    fn load(&self, key: &Scope) -> std::result::Result<Option<Head>, ()> {
        assert_eq!(key.action, "snapshot.head");
        if matches!(self.fail.get(), Failure::Unavailable) {
            return Err(());
        }
        Ok(self.head.borrow().clone())
    }
}
impl HeadStore for Anchor {
    fn advance(&self, key: &Scope, old: Option<&Head>, next: &Head) -> std::result::Result<(), ()> {
        if self.load(key)?.as_ref() != old {
            return Err(());
        }
        let mode = self.fail.get();
        match (mode, next) {
            (Failure::Reserve, Head::Pending { .. }) | (Failure::Publish, Head::Current { .. }) => {
                return Err(())
            }
            _ => {}
        }
        *self.head.borrow_mut() = Some(next.clone());
        if matches!((mode, next), (Failure::Ack, Head::Current { .. })) {
            return Err(());
        }
        Ok(())
    }
}

fn scope(id: &str, action: &str) -> Scope {
    Scope {
        user: "synthetic".into(),
        device: "fixture-device".into(),
        page: if action.starts_with("transcript.") {
            "interview"
        } else {
            "conversation"
        }
        .into(),
        task: id.into(),
        resource: format!("private-{id}"),
        action: action.into(),
    }
}
struct Room {
    dir: PathBuf,
    anchor: Anchor,
    policy: Policy,
    auth: Login,
    vault: Option<NativeVault>,
}
impl Drop for Room {
    fn drop(&mut self) {
        self.vault.take();
        fs::remove_dir_all(&self.dir).unwrap();
    }
}
impl Room {
    fn new() -> Self {
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!("m03-{:x}", u128::from_ne_bytes(nonce)));
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let mut policy = Policy::default();
        for id in ["main", "b", "c"] {
            for action in [
                "conversation.read",
                "conversation.edit",
                "transcript.read",
                "transcript.write",
            ] {
                policy.grant(scope(id, action));
            }
        }
        let mut r = Room {
            dir,
            policy,
            auth: Login::default(),
            anchor: Anchor::default(),
            vault: None,
        };
        r.reopen();
        r
    }
    fn open(&self) -> io::Result<NativeVault> {
        NativeVault::open(
            File::open(&self.dir)?,
            [65; 32],
            "synthetic".into(),
            "fixture-device".into(),
        )
    }
    fn reopen(&mut self) {
        self.vault.take();
        // A parallel process-exit test can briefly retain an inherited fd until exec.
        for _ in 0..40 {
            match self.open() {
                Ok(vault) => {
                    self.vault = Some(vault);
                    return;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => panic!("isolated reopen failed: {e}"),
            }
        }
        panic!("private fixture directory still locked after its own handle was dropped");
    }
    fn host(&mut self) -> Host<'_, Login> {
        Host {
            vault: self.vault.as_ref().unwrap(),
            policy: &self.policy,
            authority: &mut self.auth,
            heads: &self.anchor,
        }
    }
    fn bind(&mut self, id: &str, action: &str) -> View {
        View::bind(&mut self.host(), scope(id, action)).unwrap()
    }
    fn edit(&mut self, id: &str) -> View {
        self.bind(id, "conversation.edit")
    }
    fn init(&mut self) -> View {
        let a = self.edit("main");
        assert_eq!(a.initialize(&mut self.host()), Ok(1));
        a
    }
    fn bytes(&self) -> Vec<u8> {
        fs::read(self.dir.join(NAME)).unwrap()
    }
}
fn segment<'a>(id: &'a str, n: u64, text: &'a str) -> Speech<'a> {
    Speech::Append {
        id,
        stream: "fixture-channel",
        source_order: n,
        text,
    }
}

#[test]
fn reopen_original_link_switch_drafts_and_send_in_one_commit() {
    let mut r = Room::new();
    let main = r.init();
    let b = r.edit("b");
    let c = r.edit("c");
    let m = &mut r.host();
    assert_eq!(main.apply(m, 1, Change::Draft("合成原话")), Ok(2));
    assert_eq!(main.apply(m, 2, Change::Send { message_id: "msg1" }), Ok(3));
    assert_eq!(main.apply(m, 3, Change::Draft("主会话草稿")), Ok(4));
    assert_eq!(
        b.apply(
            m,
            4,
            Change::Create {
                origin: Some((&main, "msg1"))
            }
        ),
        Ok(5)
    );
    assert_eq!(c.apply(m, 5, Change::Create { origin: None }), Ok(6));
    assert_eq!(b.apply(m, 6, Change::Select), Ok(7));
    assert_eq!(b.apply(m, 7, Change::Draft("画册草稿")), Ok(8));
    assert_eq!(c.apply(m, 8, Change::Select), Ok(9));
    assert_eq!(
        b.apply(
            m,
            9,
            Change::Send {
                message_id: "wrong"
            }
        ),
        Err(Error::Conflict)
    );
    assert_eq!(c.apply(m, 9, Change::Draft("访谈草稿")), Ok(10));
    r.reopen();
    let b = r.edit("b");
    let c = r.edit("c");
    let main = r.bind("main", "conversation.read");
    let h = &mut r.host();
    assert!(c.read(h).unwrap().active);
    let page = b.read(h).unwrap();
    assert!(!page.active && page.messages.is_empty());
    assert_eq!(page.draft, "画册草稿");
    assert_eq!(page.original_refs[0].conversation, "main");
    assert_eq!(page.original_refs[0].message_id, "msg1");
    assert_eq!(main.read(h).unwrap().messages[0].text, "合成原话");
    assert_eq!(b.apply(h, 10, Change::Select), Ok(11));
    assert_eq!(b.apply(h, 11, Change::Send { message_id: "b1" }), Ok(12));
    r.reopen();
    let page = b.read(&mut r.host()).unwrap();
    assert!(page.active && page.draft.is_empty());
    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].text, "画册草稿");
    assert_eq!(main.read(&mut r.host()).unwrap().draft, "主会话草稿");
    assert_eq!(c.read(&mut r.host()).unwrap().draft, "访谈草稿");
    for s in ["合成原话", "主会话草稿", "画册草稿", "访谈草稿"] {
        assert!(!r.bytes().windows(s.len()).any(|w| w == s.as_bytes()));
    }
}

#[test]
fn speech_tracks_original_session_after_selection_and_reopen() {
    let mut r = Room::new();
    let a = r.init();
    let b = r.edit("b");
    b.apply(&mut r.host(), 1, Change::Create { origin: None })
        .unwrap();
    let mic = r.bind("main", "transcript.write");
    let other = r.bind("b", "transcript.write");
    let readable = r.bind("main", "transcript.read");
    let child = r.bind("b", "transcript.read");
    let h = &mut r.host();
    assert_eq!(mic.record(h, 2, segment("one", 1, "旧会话合成片段")), Ok(3));
    assert_eq!(b.apply(h, 3, Change::Select), Ok(4));
    assert_eq!(
        mic.record(h, 3, segment("two", 2, "迟到")),
        Err(Error::Conflict)
    );
    assert_eq!(mic.record(h, 4, segment("two", 2, "迟到")), Ok(5));
    assert_eq!(mic.record(h, 5, segment("two", 2, "迟到")), Ok(5));
    assert_eq!(
        mic.record(h, 5, segment("two", 2, "冲突")),
        Err(Error::Conflict)
    );
    assert_eq!(other.record(h, 5, segment("one", 1, "另一会话")), Ok(6));
    assert_eq!(mic.record(h, 6, Speech::Phase(Phase::Paused)), Ok(7));
    assert_eq!(
        mic.record(h, 7, segment("three", 3, "暂停后")),
        Err(Error::Denied)
    );
    assert!(matches!(mic.transcript(h), Err(Error::Denied)));
    assert!(matches!(a.transcript(h), Err(Error::Denied)));
    r.reopen();
    let h = &mut r.host();
    let saved = readable.transcript(h).unwrap().unwrap();
    assert_eq!(saved.phase(), Phase::Paused);
    assert_eq!(saved.events().len(), 2);
    assert_eq!(saved.events()[1].text, "迟到");
    assert_eq!(
        child.transcript(h).unwrap().unwrap().events()[0].text,
        "另一会话"
    );
    assert!(b.read(h).unwrap().active && b.read(h).unwrap().messages.is_empty());
    assert_eq!(
        readable.record(h, 7, Speech::Phase(Phase::Accepting)),
        Err(Error::Denied)
    );
}

#[test]
fn locked_revoked_regranted_wrong_identity_and_task_metadata_are_denied() {
    let mut r = Room::new();
    let a = r.init();
    a.apply(&mut r.host(), 1, Change::Draft("仅授权正文"))
        .unwrap();
    let old = r.bind("main", "conversation.read");
    let original = r.bytes();
    for field in ["user", "device", "resource", "task"] {
        let mut wrong = scope("main", "conversation.read");
        match field {
            "user" => wrong.user = "another".into(),
            "device" => wrong.device = "other".into(),
            "task" => wrong.task = "other".into(),
            _ => wrong.resource = "different".into(),
        }
        r.policy.grant(wrong.clone());
        assert!(View::bind(&mut r.host(), wrong)
            .and_then(|v| v.read(&mut r.host()))
            .is_err());
    }
    for action in ["task.read", "export.write", "snapshot.head"] {
        let mut scope = scope("main", action);
        scope.page = "task".into();
        r.policy.grant(scope.clone());
        assert!(matches!(
            View::bind(&mut r.host(), scope),
            Err(Error::Denied)
        ));
    }
    r.auth.locked = true;
    assert!(matches!(old.read(&mut r.host()), Err(Error::Denied)));
    r.auth.locked = false;
    r.auth.login += 1;
    assert_eq!(
        a.apply(
            &mut r.host(),
            2,
            Change::Send {
                message_id: "stale"
            }
        ),
        Err(Error::Denied)
    );
    let reader = r.bind("main", "conversation.read");
    r.auth.refuse_at = Some(r.auth.checks + 2);
    assert!(matches!(reader.read(&mut r.host()), Err(Error::Denied)));
    r.auth.refuse_at = None;
    r.auth.grant += 1;
    assert!(matches!(reader.read(&mut r.host()), Err(Error::Denied)));
    r.auth.wrong_version = true;
    assert!(matches!(
        View::bind(&mut r.host(), scope("main", "conversation.edit")),
        Err(Error::Denied)
    ));
    r.auth.wrong_version = false;
    let editor = r.edit("main");
    r.policy.revoke(&scope("main", "conversation.edit"));
    r.policy.grant(scope("main", "conversation.edit"));
    assert_eq!(
        editor.apply(&mut r.host(), 2, Change::Draft("旧票")),
        Err(Error::Denied)
    );
    assert_eq!(
        reader.apply(&mut r.host(), 2, Change::Draft("只读")),
        Err(Error::Denied)
    );
    assert_eq!(r.bytes(), original);
}

#[test]
fn stale_editors_and_duplicate_ids_do_not_bypass_whole_book_cas() {
    let mut r = Room::new();
    let a = r.init();
    let second = r.edit("main");
    let competing = r.dir.clone();
    let held = std::thread::spawn(move || {
        NativeVault::open(
            File::open(competing).unwrap(),
            [65; 32],
            "synthetic".into(),
            "fixture-device".into(),
        )
        .is_err()
    });
    assert!(held.join().unwrap());
    assert_eq!(a.apply(&mut r.host(), 1, Change::Draft("先提交")), Ok(2));
    assert_eq!(
        second.apply(&mut r.host(), 1, Change::Draft("覆盖")),
        Err(Error::Conflict)
    );
    assert_eq!(
        a.apply(&mut r.host(), 2, Change::Send { message_id: "msg" }),
        Ok(3)
    );
    assert_eq!(a.apply(&mut r.host(), 3, Change::Draft("新草稿")), Ok(4));
    let before = r.bytes();
    assert_eq!(
        a.apply(&mut r.host(), 4, Change::Send { message_id: "msg" }),
        Err(Error::Conflict)
    );
    assert_eq!(r.bytes(), before);
    assert_eq!(a.read(&mut r.host()).unwrap().draft, "新草稿");
    let b = r.edit("b");
    r.policy.revoke(&scope("main", "conversation.read"));
    assert_eq!(
        b.apply(
            &mut r.host(),
            4,
            Change::Create {
                origin: Some((&a, "msg"))
            }
        ),
        Err(Error::Denied)
    );
    assert_eq!(r.bytes(), before);
}

#[test]
fn unknown_before_after_publication_and_fences_never_replay_a_send() {
    for fail in [Failure::Reserve, Failure::Publish, Failure::Ack] {
        let mut r = Room::new();
        let a = r.init();
        a.apply(&mut r.host(), 1, Change::Draft("模拟发送"))
            .unwrap();
        r.anchor.fail.set(fail);
        assert_eq!(
            a.apply(&mut r.host(), 2, Change::Send { message_id: "once" }),
            Err(Error::Unknown)
        );
        r.anchor.fail.set(Failure::None);
        assert_eq!(
            a.apply(&mut r.host(), 2, Change::Draft("结果未知")),
            Err(Error::Unknown)
        );
        r.reopen();
        let next = r.edit("main");
        match fail {
            Failure::Reserve => {
                let page = next.read(&mut r.host()).unwrap();
                assert_eq!(page.draft, "模拟发送");
                assert!(page.messages.is_empty());
            }
            Failure::Publish => {
                assert!(matches!(next.read(&mut r.host()), Err(Error::Unavailable)));
                assert_eq!(
                    next.apply(&mut r.host(), 2, Change::Send { message_id: "once" }),
                    Err(Error::Unavailable)
                );
                assert_eq!(next.initialize(&mut r.host()), Err(Error::Unavailable));
            }
            Failure::Ack => {
                let page = next.read(&mut r.host()).unwrap();
                assert_eq!(page.version, 3);
                assert!(page.draft.is_empty());
                assert_eq!(page.messages.len(), 1);
                assert_eq!(page.messages[0].id, "once");
                assert_eq!(
                    next.apply(&mut r.host(), 2, Change::Send { message_id: "once" }),
                    Err(Error::Conflict)
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn missing_corrupt_or_replayed_inputs_are_not_empty_books() {
    let mut r = Room::new();
    let a = r.init();
    let first = r.bytes();
    let first_head = r.anchor.head.borrow().clone();
    a.apply(&mut r.host(), 1, Change::Draft("新版")).unwrap();
    let current = r.bytes();
    let current_head = r.anchor.head.borrow().clone();
    let path = r.dir.join(NAME);
    for (head, bytes) in [
        (None, current.clone()),
        (first_head, current.clone()),
        (current_head.clone(), first),
        (current_head.clone(), vec![0; 24]),
    ] {
        r.anchor.head.replace(head);
        fs::write(&path, bytes).unwrap();
        r.reopen();
        assert!(matches!(a.read(&mut r.host()), Err(Error::Unavailable)));
        assert_eq!(a.initialize(&mut r.host()), Err(Error::Unavailable));
        assert!(a
            .apply(&mut r.host(), 2, Change::Draft("不得覆盖"))
            .is_err());
    }
    r.anchor.head.replace(current_head);
    fs::write(&path, current).unwrap();
    r.anchor.fail.set(Failure::Unavailable);
    assert!(matches!(a.read(&mut r.host()), Err(Error::Unavailable)));
    r.anchor.fail.set(Failure::None);
    assert_eq!(a.read(&mut r.host()).unwrap().draft, "新版");
    fs::remove_file(&path).unwrap();
    assert!(matches!(a.read(&mut r.host()), Err(Error::Unavailable)));
    assert_eq!(a.initialize(&mut r.host()), Err(Error::Unavailable));
}

#[test]
fn lock_during_publication_fences_the_snapshot_and_forbids_reset() {
    let mut r = Room::new();
    let a = r.init();
    let previous = r.bytes();
    // Two grants at entry and two per check on load, delivery and before reserve.
    r.auth.refuse_at = Some(r.auth.checks + 9);
    assert_eq!(
        a.apply(&mut r.host(), 1, Change::Draft("锁定时的合成草稿")),
        Err(Error::Unknown)
    );
    assert_eq!(r.bytes(), previous);
    assert_eq!(*r.anchor.head.borrow(), Some(Head::Pending { version: 2 }));
    r.reopen();
    let current = r.edit("main");
    assert!(matches!(
        current.read(&mut r.host()),
        Err(Error::Unavailable)
    ));
    assert_eq!(current.initialize(&mut r.host()), Err(Error::Unavailable));
}

#[test]
fn read_only_grants_cannot_edit_and_transcript_grants_cannot_cross_scopes() {
    let mut r = Room::new();
    let a = r.init();
    let mic = r.bind("main", "transcript.write");
    let viewer = r.bind("main", "transcript.read");
    let reader = r.bind("main", "conversation.read");
    r.policy.revoke(&scope("main", "conversation.edit"));
    assert_eq!(
        mic.record(&mut r.host(), 1, segment("seg", 1, "撤权")),
        Err(Error::Denied)
    );
    assert_eq!(
        a.apply(&mut r.host(), 1, Change::Select),
        Err(Error::Denied)
    );
    assert!(matches!(
        View::bind(&mut r.host(), scope("main", "conversation.edit")),
        Err(Error::Denied)
    ));
    assert!(reader.read(&mut r.host()).unwrap().draft.is_empty());
    assert_eq!(
        reader.apply(&mut r.host(), 1, Change::Draft("不可写")),
        Err(Error::Denied)
    );
    assert!(viewer.transcript(&mut r.host()).unwrap().is_none());
    r.policy.revoke(&scope("main", "transcript.read"));
    assert!(matches!(
        viewer.transcript(&mut r.host()),
        Err(Error::Denied)
    ));
    assert_eq!(
        r.anchor.load(&a.anchor()).unwrap().unwrap(),
        Head::Current {
            version: 1,
            digest: Sha256::digest(r.bytes()).into()
        }
    );
}
