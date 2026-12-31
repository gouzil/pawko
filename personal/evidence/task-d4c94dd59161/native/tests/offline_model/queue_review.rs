//! Ordinary draft queue only. A simulated host withdrawal revokes tickets, not queue rows.
use super::*;

#[path = "offline_list.rs"]
mod offline_list;

const BATCH: &str = "offline-preview";
const HELD: &str = "preview-withdrawn";
const FRESH: &str = "separate-revision";

fn pending(h: &mut ExclusiveHost, expected: &[&str]) -> Vec<String> {
    let read = issue(h, CHECK, "draft.read");
    let items = h.execute(|s| s.pending(&read, APP)).unwrap();
    assert_eq!(items.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), expected);
    for (_, source, hash) in &items {
        assert_eq!(source, "approved test");
        assert_eq!(*hash, digest(source.as_bytes()));
    }
    println!("PENDING ids={expected:?}");
    items.into_iter().map(|row| row.0).collect()
}

fn count(db: &Connection, sql: &str) -> i64 {
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn no_approval(h: &mut ExclusiveHost, id: &str) {
    assert!(
        h.execute(|s| Ok(s.authorize(scope(id, "version.enable"))))
            .unwrap()
            .is_err()
    );
}

fn review(d: &Path, mut h: ExclusiveHost, t: &TrustInput, db: &Connection, retry: bool) {
    let denied = fs::read(d.join("v2.nshpkg")).unwrap();
    let legal = fs::read(d.join("v3.nshpkg")).unwrap();
    let mut store = open_store(t.directory, StoreAccess::Existing).unwrap();
    store.add_root(t.root.clone());
    let verified =
        pawko_personal_trust::verify(&store, &legal, "", APP, &HostProfile::new(t.runtime), t.approved)
            .unwrap();
    assert_eq!(verified.app.build, 3);
    assert_eq!(&verified.capabilities, t.approved);
    assert_eq!(verified.source, store.verify(&denied, "").unwrap().source);
    drop(store);

    pending(&mut h, &[REVIEW]);
    let preview = draft_preview::select(d, &mut h, REVIEW, REVIEW, 2).unwrap();
    for _ in 0..2 {
        let queue = issue(&mut h, REVIEW, "draft.enqueue");
        assert_eq!(
            h.execute(|s| s.enqueue(&queue, APP, REVIEW)).unwrap(),
            digest(b"approved test")
        );
        let current = draft_preview::select(d, &mut h, REVIEW, REVIEW, 2).unwrap();
        assert_eq!(
            current.deliver(&mut h, REVIEW, &denied, t).unwrap_err(),
            "capability approval mismatch"
        );
        h.recover().unwrap();
    }
    pending(&mut h, &[REVIEW]);
    let fresh = draft_preview::select(d, &mut h, REVIEW, REVIEW, 2).unwrap();
    assert_eq!(
        preview.deliver(&mut h, REVIEW, &denied, t).unwrap_err(),
        "stale or denied"
    );
    h.recover().unwrap();
    no_approval(&mut h, REVIEW);
    println!(
        "REPLAY enqueue_twice=one_row fresh_preview_twice=policy_denied stale_preview=denied network_enable_ticket=absent"
    );
    assert_eq!(
        fresh.deliver(&mut h, REVIEW, &legal, t).unwrap_err(),
        "build attestation mismatch"
    );
    if retry {
        // This separate installation explicitly dispatches a new trusted result for REVIEW.
        let q = issue(&mut h, REVIEW, "draft.enqueue");
        let source = h.execute(|s| s.enqueue(&q, APP, REVIEW)).unwrap();
        draft_preview::dispatch(d, REVIEW, &source, REVIEW, 3);
        let retry = draft_preview::select(d, &mut h, REVIEW, REVIEW, 3).unwrap();
        retry.deliver(&mut h, REVIEW, &legal, t).unwrap();
        pending(&mut h, &[REVIEW]);
        assert_eq!(
            count(
                db,
                "SELECT count(*) FROM candidates WHERE request='network-preview' AND build=3"
            ),
            1
        );
        assert_eq!(count(db, "SELECT count(*) FROM recovery_intents"), 0);
        assert_eq!(count(db, "SELECT count(*) FROM activations WHERE build<>1"), 0);
        println!(
            "RETRY same_request=true stale_digest=denied fresh_attestation=true preview3=true pending=1 enable=0"
        );
        return;
    }
    {
        let id = REVIEW;
        let generate = issue(&mut h, id, "conversation.generate");
        let open = issue(&mut h, id, "version.open");
        let error = conversation::claim(&mut h, &generate, &open, APP, id, t, |_| {
            panic!("ordinary draft must not reach conversation callback");
        })
        .unwrap_err();
        assert_eq!(error, "invalid queued request");
        println!("CLAIM ordinary_as_chat={error} dispatched=0");
        h.recover().unwrap();
    }
    let q = issue(&mut h, HELD, "draft.enqueue");
    let source = h.execute(|s| s.enqueue(&q, APP, HELD)).unwrap();
    draft_preview::dispatch(d, HELD, &source, BATCH, 3);
    let job = draft_preview::select(d, &mut h, HELD, BATCH, 3).unwrap();
    job.deliver(&mut h, HELD, &legal, t).unwrap();
    let enable = issue(&mut h, HELD, "version.enable");
    h.execute(|s| s.revoke(&scope(HELD, "version.enable"))).unwrap();
    no_approval(&mut h, HELD);
    assert_eq!(
        h.execute(|s| Ok(s.prepare_recovery(&enable, APP, HELD, &digest(&legal), t)))
            .unwrap()
            .unwrap_err(),
        "stale or denied"
    );
    assert_eq!(
        h.execute(|s| Ok(s.resume_recovery(&enable, APP, HELD, &digest(&legal), t)))
            .unwrap()
            .unwrap_err(),
        "stale or denied"
    );
    pending(&mut h, &[REVIEW, HELD]);
    assert_eq!(count(db, "SELECT count(*) FROM candidates WHERE build=3"), 1);
    assert_eq!(count(db, "SELECT count(*) FROM candidates WHERE build=2"), 0);
    assert_eq!(count(db, "SELECT count(*) FROM recovery_intents"), 0);
    assert_eq!(count(db, "SELECT count(*) FROM activations WHERE build<>1"), 0);
    println!(
        "WITHDRAW verified=3 host_revoke_before_prepare=true late_prepare=denied late_resume=denied candidate_retained=1 intent=0 user_cancel=unavailable"
    );
}

pub(crate) fn run(d: &Path, phase: &str) {
    println!("QUEUE phase={phase} pid={}", std::process::id());
    let public = root(d);
    let approved = caps();
    let t = TrustInput {
        directory: &d.join("trust"),
        root: &public,
        approved: &approved,
        runtime: "0.11.1",
    };
    let db = Connection::open_with_flags(d.join("state.sqlite"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap();
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM authority_grants WHERE action='version.enable' AND task IN ('network-preview','preview-withdrawn')"
        ),
        0
    );
    let mut h = host(d);
    let read = issue(&mut h, CHECK, "draft.read");
    let (title, source, raw) = h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap();
    assert_eq!((title.as_str(), source.as_str()), (TITLE, "approved test"));
    let saved: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM write_audit"), 2);
    assert_eq!(count(&db, "SELECT count(*) FROM candidates WHERE build=2"), 0);
    assert_eq!(count(&db, "SELECT count(*) FROM recovery_intents"), 0);
    assert_eq!(
        count(&db, "SELECT count(*) FROM activations WHERE build IN (2,3)"),
        0
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM startup_attempts WHERE build IN (2,3)"),
        0
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM activations WHERE build=4"),
        i64::from(matches!(phase, "check" | "repeat"))
    );
    if phase.starts_with("list_") {
        offline_list::inspect(d, h, &t, &db, phase);
        return;
    }
    if matches!(phase, "review" | "retry") {
        fs::write(d.join("before-revoke.sha256"), digest(raw.as_bytes())).unwrap();
        review(d, h, &t, &db, phase == "retry");
        return;
    }
    let listed = if phase == "restore" {
        pending(&mut h, &[REVIEW, HELD, FRESH])
    } else {
        pending(&mut h, &[REVIEW, HELD])
    };
    for id in [REVIEW, HELD] {
        no_approval(&mut h, id);
    }
    assert_eq!(
        digest(raw.as_bytes()),
        fs::read_to_string(d.join("before-revoke.sha256")).unwrap()
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM candidates WHERE request='preview-withdrawn' AND build=3"
        ),
        1
    );
    let new = fs::read(d.join("v4.nshpkg")).unwrap();
    if matches!(phase, "approve" | "restore") {
        let old = fs::read(d.join("v1.nshpkg")).unwrap();
        let (page, shared) = open_page(d, h, (1, &old), &t, "after-revoke", &saved);
        cycles::stop(page);
        drop(shared);
        h = host(d);
        let request = if phase == "restore" {
            let selected = listed.iter().find(|id| *id == FRESH).unwrap().as_str();
            println!("RESTORE explicit_host_selection={selected} grant_fixture=existing_build4");
            selected
        } else {
            let q = issue(&mut h, FRESH, "draft.enqueue");
            let source = h.execute(|s| s.enqueue(&q, APP, FRESH)).unwrap();
            draft_preview::dispatch(d, FRESH, &source, BATCH, 4);
            pending(&mut h, &[REVIEW, HELD, FRESH]);
            FRESH
        };
        let job = draft_preview::select(d, &mut h, request, BATCH, 4).unwrap();
        job.deliver(&mut h, request, &new, &t).unwrap();
        let hash = job.attestation().unwrap();
        no_approval(&mut h, request);
        assert_eq!(count(&db, "SELECT count(*) FROM activations WHERE build<>1"), 0);
        let e = issue(&mut h, request, "version.enable");
        no_approval(&mut h, HELD);
        no_approval(&mut h, REVIEW);
        let previous_hash = digest(&fs::read(d.join("v3.nshpkg")).unwrap());
        assert_eq!(
            h.execute(|s| Ok(s.prepare_recovery(&e, APP, request, &previous_hash, &t)))
                .unwrap()
                .unwrap_err(),
            "candidate attestation mismatch"
        );
        assert_eq!(count(&db, "SELECT count(*) FROM recovery_intents"), 0);
        h.execute(|s| s.prepare_recovery(&e, APP, request, hash, &t))
            .unwrap();
        assert!(
            h.execute(|s| s.resume_recovery(&e, APP, request, hash, &t))
                .unwrap()
        );
        assert!(
            !h.execute(|s| s.resume_recovery(&e, APP, request, hash, &t))
                .unwrap()
        );
        pending(&mut h, &[REVIEW, HELD]);
        println!(
            "APPROVE separate_request=true host_simulated=true old_digest=denied build=4 resume=true repeat=false"
        );
    } else {
        assert!(matches!(phase, "check" | "repeat"));
        no_approval(&mut h, FRESH);
    }
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM activations WHERE build=4 AND request='separate-revision'"
        ),
        1
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM candidates WHERE request='network-preview'"
        ),
        0
    );
    assert_eq!(count(&db, "SELECT count(*) FROM recovery_intents"), 0);
    let (page, shared) = open_page(d, h, (4, &new), &t, phase, &saved);
    cycles::stop(page);
    drop(shared);
    assert_eq!(count(&db, "SELECT count(*) FROM write_audit"), 2);
    println!(
        "RESULT enabled4=1 started2=0 started3=0 draft_writes_delta=0 title_preserved=true old_pending=2"
    );
}
