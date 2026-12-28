#[cfg(test)]
mod tests {
    use crate::{Service, policy::Scope};
    use std::{
        env, fs,
        io::{Read, Write},
        os::unix::net::{UnixListener, UnixStream},
        process::{Command, Stdio},
    };
    fn scope(user: &str, action: &str) -> Scope {
        Scope {
            user: user.into(),
            device: "device".into(),
            page: "page".into(),
            action: action.into(),
            task: "task".into(),
            resource: "app".into(),
        }
    }
    fn issue(s: &mut Service, user: &str, action: &str) -> crate::Ticket {
        let p = scope(user, action);
        s.grant(p.clone()).unwrap();
        s.authorize(p).unwrap()
    }
    fn sync(path: &str) -> UnixStream {
        UnixStream::connect(path).unwrap()
    }
    #[test]
    fn revoked_and_switched_requests_never_commit() {
        if let Ok(dir) = env::var("PAWKO_WRITE_CHILD") {
            let action = env::var("PAWKO_SYNC_ACTION").unwrap();
            let sock = env::var("PAWKO_SYNC_SOCKET").unwrap();
            let mut s = Service::open(
                &std::path::Path::new(&dir).join("state.sqlite"),
                "alice",
                "device",
            )
            .unwrap();
            let t = issue(&mut s, "alice", &action);
            let attempt = |s: &mut Service, t: &crate::Ticket| {
                if action == "draft.write" {
                    s.save_draft(t, "app", "unexpected", "bad", "{}")
                } else {
                    s.enqueue(t, "app", "forbidden").map(|_| ())
                }
            };
            assert!(attempt(&mut s, &t).is_err());
            assert!(s.authorize(scope("alice", &action)).is_err());
            let mut stream = sync(&sock);
            stream.write_all(b"D").unwrap();
            let mut one = [0];
            stream.read_exact(&mut one).unwrap();
            assert!(attempt(&mut s, &t).is_err());
            let fresh = s.authorize(scope("alice", &action)).unwrap();
            if action == "draft.write" {
                s.save_draft(&fresh, "app", "fresh", "safe", r#"{"total":31000}"#)
                    .unwrap();
            } else {
                s.enqueue(&fresh, "app", "permitted").unwrap();
            }
            return;
        }
        let dir = env::temp_dir().join(format!("pawko-revoke-probe-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("state.sqlite");
        assert!(Service::open(&path, "alice", "device").is_err());
        assert!(!path.exists());
        let mut s = Service::initialize(&path, "alice", "device").unwrap();
        assert!(Service::initialize(&path, "alice", "device").is_err());
        let w = issue(&mut s, "alice", "draft.write");
        s.save_draft(&w, "app", "original", "original", r#"{"total":30001}"#)
            .unwrap();
        for (action, switch, fail) in [
            ("draft.write", false, false),
            ("draft.enqueue", false, false),
            ("draft.write", true, false),
            ("draft.enqueue", true, false),
            ("draft.write", false, true),
            ("draft.enqueue", false, true),
        ] {
            issue(&mut s, "alice", action);
            let socket = dir.join(format!(
                "{}{}{}",
                if action == "draft.write" { "w" } else { "q" },
                u8::from(switch),
                u8::from(fail)
            ));
            let listener = UnixListener::bind(&socket).unwrap();
            let mut child = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "cross_process::tests::revoked_and_switched_requests_never_commit",
                ])
                .env("PAWKO_WRITE_CHILD", &dir)
                .env("PAWKO_SYNC_ACTION", action)
                .env("PAWKO_SYNC_SOCKET", &socket)
                .env("PAWKO_SYNC_SWITCH", if switch { "yes" } else { "no" })
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let (mut paused, _) = listener.accept().unwrap();
            let mut msg = [0];
            paused.read_exact(&mut msg).unwrap();
            assert_eq!(&msg, b"R");
            if switch {
                s.switch_identity("bob", "device").unwrap();
                let bob = issue(&mut s, "bob", "draft.write");
                s.save_draft(&bob, "app", "bob", "bob", r#"{"total":9000}"#)
                    .unwrap();
            } else if fail {
                let status = Command::new(env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "cross_process::tests::failed_revoke_blocks_other_process_after_exit",
                    ])
                    .env("PAWKO_FAILED_REVOKE_CHILD", &dir)
                    .stdout(Stdio::null())
                    .status()
                    .unwrap();
                assert_eq!(status.code(), Some(78));
                assert!(s.authority_blocked().unwrap());
            } else {
                s.revoke(&scope("alice", action)).unwrap();
            }
            paused.write_all(b"X").unwrap();
            let (mut denied, _) = listener.accept().unwrap();
            denied.read_exact(&mut msg).unwrap();
            assert_eq!(&msg, b"D");
            let alice: (String, String) =
                s.db.query_row(
                    "SELECT title,inputs FROM drafts WHERE user='alice' AND app='app'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            if switch {
                assert_eq!(alice.0, "fresh");
                assert!(
                    s.db.query_row(
                        "SELECT inputs FROM drafts WHERE user='bob' AND app='app'",
                        [],
                        |r| r.get::<_, String>(0)
                    )
                    .unwrap()
                    .contains("9000")
                );
                s.switch_identity("alice", "device").unwrap();
            } else if fail {
                assert_eq!(alice.0, "fresh");
                assert_eq!(
                    s.db.query_row(
                        "SELECT count(*) FROM requests WHERE request='forbidden'",
                        [],
                        |r| r.get::<_, u32>(0)
                    )
                    .unwrap(),
                    0
                );
                s.recover_authority().unwrap();
            } else if action == "draft.write" {
                assert_eq!(alice.0, "original");
            } else {
                assert_eq!(
                    s.db.query_row(
                        "SELECT count(*) FROM requests WHERE request='forbidden'",
                        [],
                        |r| r.get::<_, u32>(0)
                    )
                    .unwrap(),
                    0
                );
            }
            issue(&mut s, "alice", action);
            denied.write_all(b"X").unwrap();
            assert!(child.wait().unwrap().success());
        }
        assert_eq!(
            s.db.query_row(
                "SELECT count(*) FROM requests WHERE request='permitted'",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            s.db.query_row(
                "SELECT count(*) FROM requests WHERE request='forbidden'",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
            0
        );
        let incomplete = dir.join("incomplete.sqlite");
        let db = rusqlite::Connection::open(&incomplete).unwrap();
        db.execute("CREATE TABLE old_data (value TEXT)", [])
            .unwrap();
        drop(db);
        assert!(Service::open(&incomplete, "alice", "device").is_err());
        let db = rusqlite::Connection::open(&incomplete).unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM sqlite_master WHERE name='authority'",
                [],
                |r| r.get::<_, u32>(0)
            )
            .unwrap(),
            0
        );
        drop(db);
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_authority_transactions_block_local_effects_until_explicit_recovery() {
        let dir = env::temp_dir().join(format!("pawko-authority-failure-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut s = Service::initialize(&dir.join("state.sqlite"), "alice", "device").unwrap();
        for mode in ["grant", "revoke", "switch"] {
            let old = issue(&mut s, "alice", "draft.write");
            s.save_draft(&old, "app", "safe", "safe", r#"{"total":30001}"#)
                .unwrap();
            let generation: i64 =
                s.db.query_row("SELECT generation FROM authority WHERE id=1", [], |r| {
                    r.get(0)
                })
                .unwrap();
            let table = if mode == "grant" {
                "authority_grants"
            } else {
                "authority"
            };
            let verb = if mode == "grant" { "INSERT" } else { "UPDATE" };
            s.db.execute_batch(&format!("CREATE TEMP TRIGGER fail_auth BEFORE {verb} ON {table} BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;")).unwrap();
            let result = match mode {
                "grant" => s.grant(scope("alice", "draft.enqueue")).map(|_| ()),
                "revoke" => s.revoke(&scope("alice", "draft.write")),
                _ => s.switch_identity("bob", "device"),
            };
            assert!(result.is_err());
            assert!(s.authority_blocked().unwrap());
            let mut peer = Service::open(&dir.join("state.sqlite"), "alice", "device").unwrap();
            assert!(peer.authority_blocked().unwrap());
            assert!(peer.grant(scope("alice", "draft.write")).is_err());
            drop(peer);
            assert_eq!(
                s.db.query_row("SELECT generation FROM authority WHERE id=1", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                generation
            );
            assert_eq!(
                s.db.query_row("SELECT user FROM authority WHERE id=1", [], |r| r
                    .get::<_, String>(0))
                    .unwrap(),
                "alice"
            );
            assert_eq!(
                s.db.query_row(
                    "SELECT count(*) FROM authority_grants WHERE action='draft.write'",
                    [],
                    |r| r.get::<_, u32>(0)
                )
                .unwrap(),
                1
            );
            assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
            assert!(s.authorize(scope("alice", "draft.write")).is_err());
            assert!(s.grant(scope("alice", "draft.write")).is_err());
            assert_eq!(
                s.db.query_row(
                    "SELECT inputs FROM drafts WHERE user='alice' AND app='app'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                r#"{"total":30001}"#
            );
            s.db.execute_batch("DROP TRIGGER fail_auth").unwrap();
            s.recover_authority().unwrap();
            assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
            assert!(s.authorize(scope("alice", "draft.write")).is_err());
            let fresh = issue(&mut s, "alice", "draft.write");
            s.save_draft(&fresh, "app", "safe", "safe", r#"{"total":30001}"#)
                .unwrap();
        }
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_revoke_blocks_other_process_after_exit() {
        if let Ok(dir) = env::var("PAWKO_FAILED_REVOKE_CHILD") {
            let mut s = Service::open(
                &std::path::Path::new(&dir).join("state.sqlite"),
                "alice",
                "device",
            )
            .unwrap();
            s.db.execute_batch("CREATE TEMP TRIGGER fail_revoke BEFORE UPDATE ON authority BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
            assert!(s.revoke(&scope("alice", "draft.write")).is_err());
            assert!(s.authority_blocked().unwrap());
            std::process::exit(78);
        }
        let dir = env::temp_dir().join(format!("pawko-failed-revoke-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("state.sqlite");
        let mut s = Service::initialize(&path, "alice", "device").unwrap();
        let w = issue(&mut s, "alice", "draft.write");
        let q = issue(&mut s, "alice", "draft.enqueue");
        let r = issue(&mut s, "alice", "draft.read");
        let c = issue(&mut s, "alice", "split.calculate");
        let input = serde_json::json!({"total":30001,"ids":["a","b","c"],"weights":[5,5,7]});
        s.save_draft(&w, "app", "original", "original", &input.to_string())
            .unwrap();
        let child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "cross_process::tests::failed_revoke_blocks_other_process_after_exit",
            ])
            .env("PAWKO_FAILED_REVOKE_CHILD", &dir)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(child.code(), Some(78));
        assert!(s.authority_blocked().unwrap());
        assert!(s.save_draft(&w, "app", "forbidden", "bad", "{}").is_err());
        assert!(s.enqueue(&q, "app", "forbidden").is_err());
        let ids = vec!["a".into(), "b".into(), "c".into()];
        assert!(
            crate::page::handle(&mut s, &r, &w, &c, "app", "bad", "bad", &ids, &input, true)
                .is_err()
        );
        assert!(s.authorize(scope("alice", "draft.write")).is_err());
        let mut reopened = Service::open(&path, "alice", "device").unwrap();
        assert!(reopened.authority_blocked().unwrap());
        assert!(reopened.grant(scope("alice", "draft.write")).is_err());
        drop(reopened);
        assert_eq!(
            s.db.query_row(
                "SELECT inputs FROM drafts WHERE user='alice' AND app='app'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            input.to_string()
        );
        assert_eq!(
            s.db.query_row("SELECT count(*) FROM requests", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            0
        );
        s.recover_authority().unwrap();
        assert!(!s.authority_blocked().unwrap());
        assert!(s.save_draft(&w, "app", "bad", "bad", "{}").is_err());
        assert!(s.enqueue(&q, "app", "forbidden").is_err());
        let fresh = issue(&mut s, "alice", "draft.write");
        let freshq = issue(&mut s, "alice", "draft.enqueue");
        s.save_draft(&fresh, "app", "original", "original", &input.to_string())
            .unwrap();
        s.enqueue(&freshq, "app", "permitted").unwrap();
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unpersisted_gate_requires_external_stop() {
        if let Ok(dir) = env::var("PAWKO_GATE_FAIL_CHILD") {
            let mut s = Service::open(
                &std::path::Path::new(&dir).join("state.sqlite"),
                "alice",
                "device",
            )
            .unwrap();
            s.db.execute_batch("CREATE TEMP TRIGGER fail_gate BEFORE UPDATE ON authority_gate BEGIN SELECT RAISE(ABORT, 'synthetic gate failure'); END;").unwrap();
            assert!(s.revoke(&scope("alice", "draft.write")).is_err());
            return;
        }
        let dir = env::temp_dir().join(format!("pawko-gate-failure-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut s = Service::initialize(&dir.join("state.sqlite"), "alice", "device").unwrap();
        let w = issue(&mut s, "alice", "draft.write");
        let child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "cross_process::tests::unpersisted_gate_requires_external_stop",
            ])
            .env("PAWKO_GATE_FAIL_CHILD", &dir)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(child.success());
        assert!(!s.authority_blocked().unwrap());
        // Deliberate negative control: the external host gate is necessary here.
        assert!(
            s.save_draft(&w, "app", "synthetic", "synthetic", "{}")
                .is_ok()
        );
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn armed_process_exit_and_explicit_legacy_migration() {
        if let Ok(dir) = env::var("PAWKO_ARM_EXIT_CHILD") {
            let mut s = Service::open(
                &std::path::Path::new(&dir).join("state.sqlite"),
                "alice",
                "device",
            )
            .unwrap();
            s.arm_authority().unwrap();
            std::process::exit(79);
        }
        let dir = env::temp_dir().join(format!("pawko-armed-exit-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("state.sqlite");
        let mut s = Service::initialize(&path, "alice", "device").unwrap();
        let old = issue(&mut s, "alice", "draft.write");
        let status = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "cross_process::tests::armed_process_exit_and_explicit_legacy_migration",
            ])
            .env("PAWKO_ARM_EXIT_CHILD", &dir)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(79));
        assert!(s.authority_blocked().unwrap());
        assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
        let reopened = Service::open(&path, "alice", "device").unwrap();
        assert!(reopened.authority_blocked().unwrap());
        drop(reopened);
        s.recover_authority().unwrap();
        assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
        let fresh = issue(&mut s, "alice", "draft.write");
        s.save_draft(&fresh, "app", "good", "good", "{}").unwrap();
        s.arm_authority().unwrap();
        assert!(s.authority_blocked().unwrap());
        s.revoke(&scope("alice", "draft.write")).unwrap();
        assert!(!s.authority_blocked().unwrap());
        assert!(s.save_draft(&fresh, "app", "bad", "bad", "{}").is_err());
        let legacy = dir.join("legacy.sqlite");
        let db = rusqlite::Connection::open(&legacy).unwrap();
        db.execute_batch("CREATE TABLE authority(id INTEGER PRIMARY KEY,user TEXT,device TEXT,generation INTEGER); INSERT INTO authority VALUES(1,'alice','device',8); CREATE TABLE authority_grants(user TEXT,device TEXT,page TEXT,action TEXT,task TEXT,resource TEXT); CREATE TABLE drafts(user TEXT,app TEXT,title TEXT,source TEXT,inputs TEXT,PRIMARY KEY(user,app)); INSERT INTO drafts VALUES('alice','app','old','old','{}'); CREATE TABLE requests(user TEXT,app TEXT,request TEXT,source TEXT,digest TEXT,status TEXT,PRIMARY KEY(user,app,request));").unwrap();
        drop(db);
        assert!(Service::open(&legacy, "alice", "device").is_err());
        Service::migrate_authority_gate(&legacy, "alice", "device").unwrap();
        assert!(Service::migrate_authority_gate(&legacy, "alice", "device").is_err());
        let mut migrated = Service::open(&legacy, "alice", "device").unwrap();
        assert!(migrated.authority_blocked().unwrap());
        migrated.recover_authority().unwrap();
        let read = issue(&mut migrated, "alice", "draft.read");
        assert_eq!(migrated.open_draft(&read, "app").unwrap().unwrap().0, "old");
        drop(migrated);
        drop(s);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exit_after_authority_mutation_keeps_barrier() {
        if let Ok(dir) = env::var("PAWKO_AFTER_MUTATION_CHILD") {
            let mut s = Service::open(
                &std::path::Path::new(&dir).join("state.sqlite"),
                "alice",
                "device",
            )
            .unwrap();
            if env::var("PAWKO_MUTATION_SWITCH").as_deref() == Ok("yes") {
                let _ = s.switch_identity("bob", "device");
            } else {
                let _ = s.revoke(&scope("alice", "draft.write"));
            }
            panic!("child should be stopped at synchronization point");
        }
        let base = env::temp_dir().join(format!("pawko-commit-gap-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        for switched in [false, true] {
            let dir = base.join(if switched { "b" } else { "a" });
            fs::create_dir(&dir).unwrap();
            let path = dir.join("state.sqlite");
            let mut s = Service::initialize(&path, "alice", "device").unwrap();
            let old = issue(&mut s, "alice", "draft.write");
            s.save_draft(&old, "app", "original", "original", "{}")
                .unwrap();
            let socket = dir.join("s");
            let listener = UnixListener::bind(&socket).unwrap();
            let mut child = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "cross_process::tests::exit_after_authority_mutation_keeps_barrier",
                ])
                .env("PAWKO_AFTER_MUTATION_CHILD", &dir)
                .env("PAWKO_MUTATION_SWITCH", if switched { "yes" } else { "no" })
                .env("PAWKO_SYNC_ACTION", "authority.after-mutation")
                .env("PAWKO_SYNC_SOCKET", &socket)
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let (mut stream, _) = listener.accept().unwrap();
            let mut b = [0];
            stream.read_exact(&mut b).unwrap();
            assert_eq!(&b, b"R");
            child.kill().unwrap();
            assert!(!child.wait().unwrap().success());
            assert!(s.authority_blocked().unwrap());
            assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
            assert_eq!(
                s.db.query_row(
                    "SELECT title FROM drafts WHERE user='alice' AND app='app'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                "original"
            );
            if switched {
                assert!(s.recover_authority().is_err());
                let mut bob = Service::open(&path, "bob", "device").unwrap();
                assert!(bob.authority_blocked().unwrap());
                bob.recover_authority().unwrap();
                let fresh = issue(&mut bob, "bob", "draft.write");
                bob.save_draft(&fresh, "app", "bob", "bob", "{}").unwrap();
                drop(bob);
            } else {
                let reopened = Service::open(&path, "alice", "device").unwrap();
                assert!(reopened.authority_blocked().unwrap());
                drop(reopened);
                s.recover_authority().unwrap();
                assert!(s.save_draft(&old, "app", "bad", "bad", "{}").is_err());
                let fresh = issue(&mut s, "alice", "draft.write");
                s.save_draft(&fresh, "app", "fresh", "fresh", "{}").unwrap();
            }
            drop(s);
        }
        fs::remove_dir_all(base).unwrap();
    }
}
