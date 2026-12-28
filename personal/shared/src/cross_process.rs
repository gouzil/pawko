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
        for (action, switch) in [
            ("draft.write", false),
            ("draft.enqueue", false),
            ("draft.write", true),
            ("draft.enqueue", true),
        ] {
            issue(&mut s, "alice", action);
            let socket = dir.join(format!("sync-{}-{switch}.sock", action));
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
}
