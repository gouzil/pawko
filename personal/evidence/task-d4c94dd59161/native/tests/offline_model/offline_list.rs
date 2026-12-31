//! Explicit isolated host calls. No consumer loop, model, or dispatch on reopen.
use super::*;

fn list(h: &mut ExclusiveHost) -> Vec<String> {
    let r = issue(h, CHECK, "draft.read");
    let rows = h.execute(|s| s.pending(&r, APP)).unwrap();
    let ids: Vec<_> = rows
        .into_iter()
        .map(|(id, source, hash)| {
            assert_eq!(hash, digest(source.as_bytes()));
            id
        })
        .collect();
    println!("DRAFT visible={ids:?}");
    ids
}

fn snapshot(db: &Connection) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "requests",
        "drafts",
        "candidates",
        "recovery_intents",
        "activations",
        "current_versions",
        "startup_attempts",
    ] {
        let mut query = db
            .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
            .unwrap();
        let columns = query.column_count();
        rows.extend(
            query
                .query_map([], |row| {
                    let values = (0..columns)
                        .map(|i| row.get::<_, rusqlite::types::Value>(i))
                        .collect::<rusqlite::Result<Vec<_>>>()?;
                    Ok(digest(format!("{table}:{values:?}").as_bytes()))
                })
                .unwrap()
                .map(Result::unwrap),
        );
    }
    rows
}

fn chat_read(h: &mut ExclusiveHost, id: &str) -> String {
    let read = issue(h, id, "conversation.read");
    let record = conversation::open(h, &read, APP, id).unwrap().unwrap();
    assert_eq!(record.request.prompt, "合成演示请求：增加分账图表");
    record.status
}

pub(super) fn inspect(d: &Path, mut h: ExclusiveHost, t: &TrustInput, db: &Connection, phase: &str) {
    let id = FRESH;
    no_approval(&mut h, id);
    let chat = phase.starts_with("list_chat");
    let old = [REVIEW, HELD];
    for id in old {
        no_approval(&mut h, id);
    }
    assert_eq!(
        count(
            db,
            "SELECT count(*) FROM requests WHERE status IN ('pending','chat_pending','chat_claimed')"
        ),
        if phase.ends_with("_offline") { 2 } else { 3 }
    );
    assert_eq!(count(db, "SELECT count(*) FROM activations WHERE build<>1"), 0);
    let v1 = fs::read(d.join("v1.nshpkg")).unwrap();
    let v4 = fs::read(d.join("v4.nshpkg")).unwrap();
    let hash = digest(&v4);
    let mut ids = list(&mut h);
    assert_eq!(&ids[..2], old);
    if phase.ends_with("_offline") {
        if chat {
            let q = issue(&mut h, id, "conversation.queue");
            let v = issue(&mut h, id, "version.open");
            let req = Request {
                prompt: "合成演示请求：增加分账图表".into(),
                base: Some(BaseVersion {
                    build: 1,
                    package_sha256: digest(&v1),
                }),
            };
            assert!(conversation::enqueue(&mut h, &q, &v, APP, id, &req, t).unwrap());
            assert_eq!(chat_read(&mut h, id), "chat_pending");
        } else {
            let q = issue(&mut h, id, "draft.enqueue");
            let source = h.execute(|s| s.enqueue(&q, APP, id)).unwrap();
            draft_preview::dispatch(d, id, &source, BATCH, 4);
        }
        ids = list(&mut h);
    }
    if chat {
        assert_eq!(ids, old)
    } else {
        assert_eq!(ids, [REVIEW, HELD, FRESH])
    }
    for name in &ids {
        no_approval(&mut h, name);
        let g = issue(&mut h, name, "conversation.generate");
        let v = issue(&mut h, name, "version.open");
        let err =
            conversation::claim(&mut h, &g, &v, APP, name, t, |_| panic!("ordinary callback")).unwrap_err();
        assert_eq!(err, "invalid queued request");
        println!("ORDINARY id={name} claim={err} callback=0");
        h.recover().unwrap();
    }
    assert_eq!(list(&mut h), ids);
    if chat {
        let state = chat_read(&mut h, id);
        let claimed = phase == "list_chat_repeat";
        assert_eq!(state, if claimed { "chat_claimed" } else { "chat_pending" });
        println!("CHAT before={state} via=open only explicit_id=true");
        if phase == "list_chat_claim" || claimed {
            let late = issue(&mut h, id, "conversation.generate");
            let prior = issue(&mut h, id, "version.open");
            h.recover().unwrap();
            issue(&mut h, id, "conversation.generate");
            issue(&mut h, id, "version.open");
            let error = conversation::claim(&mut h, &late, &prior, APP, id, t, |_| panic!("retired ticket"))
                .unwrap_err();
            assert_eq!(error, "stale or denied");
            h.recover().unwrap();
            println!("CHAT stale_ticket=denied callback=0");
            for name in &ids {
                let g = issue(&mut h, id, "conversation.generate");
                let v = issue(&mut h, id, "version.open");
                let err =
                    conversation::claim(&mut h, &g, &v, APP, name, t, |_| panic!("misdirected callback"))
                        .unwrap_err();
                assert_eq!(err, "request scope mismatch");
                println!("CHAT new_ticket_for={name} result={err} callback=0");
                h.recover().unwrap();
            }
            let g = issue(&mut h, id, "conversation.generate");
            let v = issue(&mut h, id, "version.open");
            let mut sent = 0;
            let result = conversation::claim(&mut h, &g, &v, APP, id, t, |r| {
                assert_eq!(r.prompt, "合成演示请求：增加分账图表");
                assert_eq!(r.base.as_ref().unwrap().package_sha256, digest(&v1));
                sent += 1;
                Ok(())
            })
            .unwrap();
            assert_eq!(result, !claimed);
            assert_eq!(sent, usize::from(!claimed));
            assert_eq!(chat_read(&mut h, id), "chat_claimed");
            println!("CHAT id={id} sent={sent} post=chat_claimed");
            let p = issue(&mut h, id, "version.preview");
            assert_eq!(
                h.execute(|s| Ok(s.preview_candidate(&p, APP, id, &v4, &hash, t)))
                    .unwrap()
                    .unwrap_err(),
                "conversation build authority unavailable"
            );
        }
    } else {
        let fresh = ids.iter().find(|name| name.as_str() == FRESH).unwrap();
        if phase == "list_fault" {
            let before = snapshot(db);
            let err = draft_preview::select(d, &mut h, fresh, BATCH, 4)
                .and_then(|job| job.deliver(&mut h, fresh, &v4, t))
                .unwrap_err();
            assert_eq!(snapshot(db), before);
            assert_eq!(count(db, "SELECT count(*) FROM candidates WHERE build=4"), 0);
            println!("FAULT rejected={err} candidates_delta=0 activation_delta=0 snapshots_equal=true");
            return;
        }
        let before = snapshot(db);
        let job = draft_preview::select(d, &mut h, fresh, BATCH, 4).unwrap();
        for old in &ids[..2] {
            let original = fs::read(d.join(if old == REVIEW { "v2.nshpkg" } else { "v3.nshpkg" })).unwrap();
            let result = job.deliver(&mut h, fresh, &original, t).unwrap_err();
            assert_eq!(result, "build attestation mismatch");
            println!("STALE callback={old} fresh_attestation=denied");
        }
        assert_eq!(snapshot(db), before);
        if phase == "list_mix" {
            // HELD and FRESH have different immutable jobs, but share a task and source.
            assert!(
                matches!(draft_preview::select(d,&mut h,&ids[0],BATCH,4), Err(ref e) if e=="host build record missing")
            );
            assert!(
                matches!(draft_preview::select(d,&mut h,fresh,REVIEW,4), Err(ref e) if e=="host selection mismatch")
            );
            let older = draft_preview::select(d, &mut h, HELD, BATCH, 3).unwrap();
            assert_eq!(
                older.deliver(&mut h, HELD, &v4, t).unwrap_err(),
                "build attestation mismatch"
            );
            let denied = TrustInput {
                approved: &None,
                ..*t
            };
            assert_eq!(
                job.deliver(&mut h, fresh, &v4, &denied).unwrap_err(),
                "preview authority changed"
            );
            assert_eq!(snapshot(db), before);
            for old in &ids[..2] {
                let result = job.deliver(&mut h, old, &v4, t);
                println!("MIX selected={fresh} old_id={old} package=4 result={result:?}");
                assert_eq!(result.unwrap_err(), "preview request mismatch");
                assert_eq!(snapshot(db), before);
            }
            h.recover().unwrap();
            draft_preview::select(d, &mut h, fresh, BATCH, 4).unwrap();
            assert_eq!(job.deliver(&mut h, fresh, &v4, t).unwrap_err(), "stale or denied");
            h.recover().unwrap();
            assert_eq!(snapshot(db), before);
            assert_eq!(count(db, "SELECT count(*) FROM candidates WHERE build=4"), 0);
            println!(
                "BOUNDARY old_candidate=0 enable_grants=0 host_guard=true same_task=true same_source=true stale_session=denied"
            );
        } else if phase == "list_preview" {
            job.deliver(&mut h, fresh, &v4, t).unwrap();
            println!("PREVIEW list_selected={fresh} activation=0");
        } else {
            assert!(matches!(phase, "list_offline" | "list_read"));
        }
    }
    assert_eq!(count(db, "SELECT count(*) FROM recovery_intents"), 0);
    assert_eq!(
        count(
            db,
            "SELECT count(*) FROM authority_grants WHERE action='version.enable'"
        ),
        0
    );
    assert_eq!(count(db, "SELECT count(*) FROM write_audit"), 2);
    let read = issue(&mut h, CHECK, "draft.read");
    let (title, _, text) = h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap();
    assert_eq!(title, TITLE);
    assert_eq!(
        digest(text.as_bytes()),
        fs::read_to_string(d.join("before-revoke.sha256")).unwrap()
    );
    assert_eq!(count(db, "SELECT count(*) FROM activations WHERE build<>1"), 0);
    assert_eq!(list(&mut h), ids);
    println!("OFFLINE phase={phase} grants_old=0 extra_writes=0 activation_delta=0");
}
