//! Business-input handoff only. Transport, pairing and identity are host duties.
use crate::{Service, Ticket, check_authority, page, recovery::TrustInput};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Derived by the trusted host from a currently authenticated and consented
/// same-user paired session; never deserialize this from a page or payload.
pub struct Peer<'a> {
    pub user: &'a str,
    pub device: &'a str,
}
fn valid_peer(s: &Service, peer: &Peer<'_>) -> Result<(), String> {
    if peer.user != s.user
        || peer.device.is_empty()
        || peer.device.len() > 128
        || !peer
            .device
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || peer.device == s.device
    {
        return Err("paired identity mismatch".into());
    }
    Ok(())
}
fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn canonical(v: &Value) -> String {
    v.to_string()
}
fn current_input(
    db: &rusqlite::Connection,
    user: &str,
    app: &str,
) -> Result<Option<String>, String> {
    let s: Option<String> = db
        .query_row(
            "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
            params![user, app],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    s.map(|x| {
        serde_json::from_str::<Value>(&x)
            .map(|v| digest(canonical(&v).as_bytes()))
            .map_err(|_| "invalid saved inputs".into())
    })
    .transpose()
}
impl Service {
    /// Trusted explicit per-install setup; host must distinguish first setup from
    /// lost protected state. Never use this to recreate a missing replay record.
    pub fn initialize_handoff(&mut self, t: &Ticket, app: &str) -> Result<(), String> {
        self.check(t, "handoff.setup", app)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, t)?;
        tx.execute_batch("CREATE TABLE handoff_counters (user TEXT NOT NULL,app TEXT NOT NULL,seq INTEGER NOT NULL,PRIMARY KEY(user,app)); CREATE TABLE handoff_received (user TEXT NOT NULL,app TEXT NOT NULL,peer TEXT NOT NULL,seq INTEGER NOT NULL,digest TEXT NOT NULL,PRIMARY KEY(user,app,peer));").map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }
    /// Host obtains this local snapshot for user-approved conflict checking.
    pub fn handoff_snapshot(&self, read: &Ticket, app: &str) -> Result<Option<String>, String> {
        self.check(read, "draft.read", app)?;
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        check_authority(&tx, read)?;
        let value = current_input(&tx, &self.user, app)?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(value)
    }
    /// Only selected business inputs and local verified package identity leave.
    pub fn export_handoff(
        &mut self,
        export: &Ticket,
        read: &Ticket,
        open: &Ticket,
        app: &str,
        peer: &Peer<'_>,
        approved_package: &str,
        trust: &TrustInput<'_>,
    ) -> Result<Value, String> {
        valid_peer(self, peer)?;
        self.check(export, "handoff.export", app)?;
        self.check(read, "draft.read", app)?;
        let package = self
            .reopen_version(open, app, approved_package, trust)?
            .ok_or("no current version")?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        check_authority(&tx, export)?;
        check_authority(&tx, read)?;
        check_authority(&tx, open)?;
        let (blob, build): (Vec<u8>, i64) = tx
            .query_row(
                "SELECT package,build FROM current_versions WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "current version missing")?;
        if blob != package || build < 1 {
            return Err("version changed".into());
        }
        let raw: String = tx
            .query_row(
                "SELECT inputs FROM drafts WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| r.get(0),
            )
            .map_err(|_| "draft missing")?;
        let input: Value = serde_json::from_str(&raw).map_err(|_| "invalid saved inputs")?;
        page::inputs(&input)?;
        tx.execute(
            "INSERT OR IGNORE INTO handoff_counters VALUES (?1,?2,0)",
            params![self.user, app],
        )
        .map_err(|_| "handoff state missing")?;
        if tx.execute("UPDATE handoff_counters SET seq=seq+1 WHERE user=?1 AND app=?2 AND seq<9223372036854775807",params![self.user,app]).map_err(|e|e.to_string())?!=1{return Err("sequence exhausted".into());}
        let seq: i64 = tx
            .query_row(
                "SELECT seq FROM handoff_counters WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let packet = json!({"app":app,"build":build,"package_sha256":digest(&package),"sequence":seq,"inputs":input});
        tx.commit().map_err(|e| e.to_string())?;
        Ok(packet)
    }
    /// `expected_input` is a recipient-host snapshot, not data from the peer.
    /// `title` and `source` are bound by the local trusted host.
    pub fn import_handoff(
        &mut self,
        import: &Ticket,
        read: &Ticket,
        write: &Ticket,
        calc: &Ticket,
        open: &Ticket,
        app: &str,
        peer: &Peer<'_>,
        packet: &Value,
        expected_ids: &[String],
        expected_input: Option<&str>,
        title: &str,
        source: &str,
        approved_package: &str,
        trust: &TrustInput<'_>,
    ) -> Result<bool, String> {
        valid_peer(self, peer)?;
        self.check(import, "handoff.import", app)?;
        self.check(read, "draft.read", app)?;
        self.check(write, "draft.write", app)?;
        let obj = packet.as_object().ok_or("invalid packet")?;
        if obj.len() != 5 || obj.get("app").and_then(Value::as_str) != Some(app) {
            return Err("invalid packet fields".into());
        }
        let build = obj
            .get("build")
            .and_then(Value::as_i64)
            .filter(|x| *x > 0)
            .ok_or("invalid build")?;
        let seq = obj
            .get("sequence")
            .and_then(Value::as_i64)
            .filter(|x| *x > 0)
            .ok_or("invalid sequence")?;
        let pkg = obj
            .get("package_sha256")
            .and_then(Value::as_str)
            .ok_or("invalid package")?;
        let input = obj.get("inputs").ok_or("input missing")?;
        let (total, ids, weights) = page::inputs(input)?;
        if ids != expected_ids {
            return Err("member ids mismatch".into());
        }
        self.calculate(calc, app, total, 0, &weights)?;
        let package = self
            .reopen_version(open, app, approved_package, trust)?
            .ok_or("no current version")?;
        if digest(&package) != pkg {
            return Err("package mismatch".into());
        }
        let wire = canonical(packet);
        if wire.len() > 8192 {
            return Err("packet too large".into());
        }
        let content_hash = digest(wire.as_bytes());
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        for t in [import, read, write, calc, open] {
            check_authority(&tx, t)?;
        }
        let (blob, local_build): (Vec<u8>, i64) = tx
            .query_row(
                "SELECT package,build FROM current_versions WHERE user=?1 AND app=?2",
                params![self.user, app],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "current version missing")?;
        if blob != package || local_build != build {
            return Err("version changed or stale".into());
        }
        let last: Option<(i64, String)> = tx
            .query_row(
                "SELECT seq,digest FROM handoff_received WHERE user=?1 AND app=?2 AND peer=?3",
                params![self.user, app, peer.device],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| "handoff state missing")?;
        if let Some((n, old)) = last {
            if seq < n {
                return Err("stale delivery".into());
            }
            if seq == n {
                if old == content_hash {
                    return Ok(false);
                }
                return Err("delivery conflict".into());
            }
        }
        if current_input(&tx, &self.user, app)?.as_deref() != expected_input {
            return Err("local input changed".into());
        }
        tx.execute("INSERT INTO drafts VALUES (?1,?2,?3,?4,?5) ON CONFLICT(user,app) DO UPDATE SET inputs=excluded.inputs",params![self.user,app,title,source,canonical(input)]).map_err(|e|e.to_string())?;
        tx.execute("INSERT INTO handoff_received VALUES (?1,?2,?3,?4,?5) ON CONFLICT(user,app,peer) DO UPDATE SET seq=excluded.seq,digest=excluded.digest",params![self.user,app,peer.device,seq,content_hash]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{exclusive::ExclusiveHost, policy::Scope, recovery::TrustInput};
    use nsh_package::{HostProfile, PublicKey};
    use pawko_personal_trust::{StoreAccess, accept, open_store, verify};
    use std::{
        env, fs,
        os::unix::fs::OpenOptionsExt,
        path::{Path, PathBuf},
    };
    const APP: &str = "com.example.pawko.planexperiment";
    struct Permits {
        read: Ticket,
        write: Ticket,
        calc: Ticket,
        open: Ticket,
        preview: Ticket,
        enable: Ticket,
        queue: Ticket,
        export: Ticket,
        import: Ticket,
        setup: Ticket,
    }
    fn sc(user: &str, device: &str, action: &str) -> Scope {
        Scope {
            user: user.into(),
            device: device.into(),
            page: "test-page".into(),
            action: action.into(),
            task: "test-task".into(),
            resource: APP.into(),
        }
    }
    fn issue(h: &mut ExclusiveHost, device: &str, action: &str) -> Ticket {
        let p = sc("alice", device, action);
        h.execute(|s| {
            s.grant(p.clone())?;
            s.authorize(p)
        })
        .unwrap()
    }
    fn permits(h: &mut ExclusiveHost, d: &str) -> Permits {
        Permits {
            read: issue(h, d, "draft.read"),
            write: issue(h, d, "draft.write"),
            calc: issue(h, d, "split.calculate"),
            open: issue(h, d, "version.open"),
            preview: issue(h, d, "version.preview"),
            enable: issue(h, d, "version.enable"),
            queue: issue(h, d, "draft.enqueue"),
            export: issue(h, d, "handoff.export"),
            import: issue(h, d, "handoff.import"),
            setup: issue(h, d, "handoff.setup"),
        }
    }
    fn input(weights: [u64; 3]) -> Value {
        json!({"total":30001,"ids":["a","b","child"],"weights":weights})
    }
    fn ids() -> Vec<String> {
        vec!["a".into(), "b".into(), "child".into()]
    }
    fn fixture() -> (PathBuf, PublicKey, Option<Value>) {
        let p = PathBuf::from(env::var("PAWKO_HOST_PLAN").expect("PAWKO_HOST_PLAN"));
        let root =
            PublicKey::from_base64(fs::read_to_string(p.join("root.pub")).unwrap().trim()).unwrap();
        let bytes = fs::read(p.join("plan-1.nshpkg")).unwrap();
        let n = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let h: Value = serde_json::from_slice(&bytes[12..12 + n]).unwrap();
        (p, root, h.get("capabilities").cloned())
    }
    fn install(
        dir: &Path,
        device: &str,
        root: &PublicKey,
        approved: &Option<Value>,
        one: &[u8],
    ) -> (ExclusiveHost, Permits) {
        fs::create_dir(dir).unwrap();
        drop(Service::initialize(&dir.join("state.sqlite"), "alice", device).unwrap());
        drop(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(dir.join("authority.lock"))
                .unwrap(),
        );
        let mut tr = open_store(
            &dir.join("trust"),
            StoreAccess::AuthorizedFirstInitialization,
        )
        .unwrap();
        tr.add_root(root.clone());
        let profile = HostProfile::new("0.11.1");
        let verified = verify(&tr, one, "", APP, &profile, approved).unwrap();
        accept(&mut tr, one, "", APP, &profile, approved).unwrap();
        drop(tr);
        let mut h = ExclusiveHost::acquire(dir, "alice", device).unwrap();
        h.recover().unwrap();
        let p = permits(&mut h, device);
        h.execute(|s| s.initialize_handoff(&p.setup, APP)).unwrap();
        h.execute(|s| {
            s.save_draft(
                &p.write,
                APP,
                "synthetic",
                "verified source",
                &input([1, 1, 1]).to_string(),
            )
        })
        .unwrap();
        h.execute(|s| s.enqueue(&p.queue, APP, "baseline").map(|_| ()))
            .unwrap();
        let ti = TrustInput {
            directory: &dir.join("trust"),
            root,
            approved,
            runtime: "0.11.1",
        };
        h.execute(|s| s.preview_candidate(&p.preview, APP, "baseline", one, &digest(one), &ti))
            .unwrap();
        // Synthetic pre-established baseline, written inside this device's host.
        h.execute(|s| {
            s.db.execute(
                "INSERT INTO current_versions VALUES (?1,?2,?3,?4,?5,?6)",
                params!["alice", APP, "baseline", one, verified.sha256, 1],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
        })
        .unwrap();
        let p = permits(&mut h, device);
        (h, p)
    }
    fn flow_ids() -> Vec<String> {
        env::var("PAWKO_FLOW_IDS").map(|v| serde_json::from_str(&v).expect("valid test member ids"))
            .unwrap_or_else(|_| ["alice", "bob", "child"].into_iter().map(String::from).collect())
    }
    #[test]
    #[ignore = "requires signed local PAWKO_HOST_PLAN fixture"]
    fn host_dispatch_saved_revision_and_denial() {
        let (fixtures, root, approved) = if let Ok(path)=env::var("PAWKO_FLOW_PACKAGES") {
            let path=PathBuf::from(path);
            let root=PublicKey::from_base64(fs::read_to_string(path.join("root.pub")).unwrap().trim()).unwrap();
            let bytes=fs::read(path.join("plan-1.nshpkg")).unwrap();
            let n=u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
            let header:Value=serde_json::from_slice(&bytes[12..12+n]).unwrap();
            (path,root,header.get("capabilities").cloned())
        } else { fixture() };
        let one = fs::read(fixtures.join("plan-1.nshpkg")).unwrap();
        let two = fs::read(fixtures.join("plan-2.nshpkg")).unwrap();
        assert_eq!(digest(&one),env::var("PAWKO_FLOW_SHA1").or_else(|_| env::var("PAWKO_HOST_SHA1")).unwrap_or_else(|_|"09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6".into()));
        assert_eq!(digest(&two),env::var("PAWKO_FLOW_SHA2").or_else(|_| env::var("PAWKO_HOST_SHA2")).unwrap_or_else(|_|"171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb".into()));
        if let Ok(path)=env::var("PAWKO_DISPATCH_CHILD") {
            let dir=PathBuf::from(path);
            let mut h=ExclusiveHost::acquire(&dir,"alice","B").unwrap();h.recover().unwrap();
            let p=permits(&mut h,"B");
            let ti=TrustInput {directory:&dir.join("trust"),root:&root,approved:&approved,runtime:"0.11.1"};
            assert_eq!(h.execute(|s|s.reopen_version(&p.open,APP,&digest(&two),&ti)).unwrap(),Some(two));
            let ids=flow_ids();
            let defaults=json!({"total":30000,"ids":ids,"weights":[10,10,5]});
            let reply=page::dispatch(&mut h,"pawko.split.open",&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&defaults).unwrap();
            assert_eq!(reply["inputs"],json!({"total":30001,"ids":ids,"weights":[5,5,7]}));
            assert_eq!(reply["amounts"],json!([8824,8824,12353]));
            return;
        }
        let base=env::temp_dir().join(format!("pawko-dispatch-{}",std::process::id()));
        fs::create_dir(&base).unwrap(); let dir=base.join("installation");
        let (mut h,mut p)=install(&dir,"B",&root,&approved,&one);
        let ti=TrustInput {directory:&dir.join("trust"),root:&root,approved:&approved,runtime:"0.11.1"};
        let ids=flow_ids();
        let mut draft=json!({"total":30001,"ids":ids,"weights":[10,10,10]});
        // Seed model-selected IDs in this synthetic installation; install() created another fixture draft.
        h.execute(|s|s.save_draft(&p.write,APP,"model plan","synthetic",&draft.to_string())).unwrap();
        for weights in [[5,10,10],[5,5,10],[5,5,7]] {
            draft["weights"]=json!(weights);
            let raw=page::dispatch_json(&mut h,"pawko.split.update",false,&p.read,&p.write,&p.calc,APP,"model plan","synthetic",&ids,&serde_json::to_vec(&draft).unwrap()).unwrap();
            let reply:Value=serde_json::from_slice(&raw).unwrap();
            assert_eq!(reply["inputs"],draft);
            assert_eq!(reply["amounts"].as_array().unwrap().iter().map(|v|v.as_u64().unwrap()).sum::<u64>(),30001);
        }
        h.execute(|s|s.enqueue(&p.queue,APP,"upgrade").map(|_|())).unwrap();
        // A failed candidate is not staged or activated and does not replace inputs.
        assert!(h.execute(|s|s.preview_candidate(&p.preview,APP,"upgrade",&two,"wrong",&ti)).is_err());
        h.recover().unwrap();p=permits(&mut h,"B");
        assert_eq!(h.execute(|s|s.open_draft(&p.read,APP)).unwrap().unwrap().2,draft.to_string());
        h.execute(|s|s.preview_candidate(&p.preview,APP,"upgrade",&two,&digest(&two),&ti)).unwrap();
        h.execute(|s|s.prepare_recovery(&p.enable,APP,"upgrade",&digest(&two),&ti)).unwrap();
        assert!(h.execute(|s|s.resume_recovery(&p.enable,APP,"upgrade",&digest(&two),&ti)).unwrap());
        drop(h);
        let status=std::process::Command::new(env::current_exe().unwrap())
            .args(["--ignored","--exact","handoff::tests::host_dispatch_saved_revision_and_denial","--test-threads=1"])
            .env("PAWKO_DISPATCH_CHILD",&dir).status().unwrap();
        assert!(status.success());
        let mut h=ExclusiveHost::acquire(&dir,"alice","B").unwrap();h.recover().unwrap();p=permits(&mut h,"B");
        assert_eq!(h.execute(|s|s.reopen_version(&p.open,APP,&digest(&two),&ti)).unwrap(),Some(two));
        let defaults=json!({"total":30000,"ids":ids,"weights":[10,10,5]});
        let reply=page::dispatch(&mut h,"pawko.split.open",&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&defaults).unwrap();
        assert_eq!(reply["inputs"],draft);
        assert_eq!(reply["amounts"],json!([8824,8824,12353]));
        let frame=serde_json::to_vec(&defaults).unwrap();
        assert!(page::dispatch_json(&mut h,"pawko.split.update",true,&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&frame).is_err());
        assert!(page::dispatch_json(&mut h,"pawko.split.delete",false,&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&frame).is_err());
        assert!(page::dispatch_json(&mut h,"pawko.split.update",false,&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&vec![b' ';4097]).is_err());
        assert!(page::dispatch_json(&mut h,"pawko.split.update",false,&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,b"{").is_err());
        h.execute(|s|s.revoke(&sc("alice","B","draft.write"))).unwrap();
        assert!(page::dispatch_json(&mut h,"pawko.split.update",false,&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&frame).is_err());
        h.recover().unwrap();p=permits(&mut h,"B");
        assert_eq!(h.execute(|s|s.open_draft(&p.read,APP)).unwrap().unwrap().2,draft.to_string());
        assert!(page::dispatch(&mut h,"pawko.split.delete",&p.read,&p.write,&p.calc,APP,"revised plan","synthetic",&ids,&defaults).is_err());
        drop(h);fs::remove_dir_all(base).unwrap();
    }
    #[test]
    #[ignore = "requires signed local PAWKO_HOST_PLAN fixture"]
    fn target_version_and_local_rule_without_input_transfer() {
        let (fixtures, root, approved) = fixture();
        let one = fs::read(fixtures.join("plan-1.nshpkg")).unwrap();
        let base = env::temp_dir().join(format!("pawko-version-only-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let b = base.join("target");
        let (mut host, p) = install(&b, "B", &root, &approved, &one);
        let trust = TrustInput { directory: &b.join("trust"), root: &root, approved: &approved, runtime: "0.11.1" };
        assert_eq!(host.execute(|s| s.reopen_version(&p.open, APP, &digest(&one), &trust)).unwrap(), Some(one.clone()));
        host.execute(|s| s.revoke(&sc("alice", "B", "version.open"))).unwrap();
        assert!(host.execute(|s| s.reopen_version(&p.open, APP, &digest(&one), &trust)).is_err());
        host.recover().unwrap();
        let p = permits(&mut host, "B");
        assert_eq!(host.execute(|s| s.reopen_version(&p.open, APP, &digest(&one), &trust)).unwrap(), Some(one));
        let local = json!({"total":30000,"ids":["a","b","child"],"weights":[2,2,1]});
        let view=host.execute(|s| page::handle(s, &p.read, &p.write, &p.calc, APP, "local", "local defaults", &ids(), &local, true)).unwrap();
        assert_eq!(view["amounts"], json!([12000,12000,6000]));
        drop(host);
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    #[ignore = "requires signed local PAWKO_HOST_PLAN fixture"]
    fn selected_inputs_between_independent_installations() {
        let (fixtures, root, approved) = fixture();
        assert_eq!(
            digest(&fs::read(fixtures.join("root.pub")).unwrap()),
            env::var("PAWKO_HOST_ROOT_SHA").unwrap_or_else(|_| "f9cf947b0427603f4708b3830b743ca2d537343e87ecf63afbca1e4292e6bf85".into())
        );
        let one = fs::read(fixtures.join("plan-1.nshpkg")).unwrap();
        let two = fs::read(fixtures.join("plan-2.nshpkg")).unwrap();
        assert_eq!(
            digest(&one),
            env::var("PAWKO_HOST_SHA1").unwrap_or_else(|_| "09682edfa130b0b7926a046c7ce7c5a432d0741e18cffe02e724535bc80074d6".into())
        );
        assert_eq!(
            digest(&two),
            env::var("PAWKO_HOST_SHA2").unwrap_or_else(|_| "171eb9cafadee7bf1e3b221feaec685fcef8bf4b5d8c6a32ae2054f2669645fb".into())
        );
        let base = env::temp_dir().join(format!("pawko-handoff-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let a = base.join("device-a");
        let b = base.join("device-b");
        let (mut ah, ap) = install(&a, "A", &root, &approved, &one);
        let (mut bh, mut bp) = install(&b, "B", &root, &approved, &one);
        let at = TrustInput {
            directory: &a.join("trust"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let bt = TrustInput {
            directory: &b.join("trust"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let to_b = Peer {
            user: "alice",
            device: "B",
        };
        let from_a = Peer {
            user: "alice",
            device: "A",
        };
        let changed = input([5, 5, 7]);
        let result = ah
            .execute(|s| {
                page::handle(
                    s,
                    &ap.read,
                    &ap.write,
                    &ap.calc,
                    APP,
                    "synthetic",
                    "verified source",
                    &ids(),
                    &changed,
                    true,
                )
            })
            .unwrap();
        assert_eq!(result["amounts"], json!([8824, 8824, 12353]));
        let packet = ah
            .execute(|s| {
                s.export_handoff(
                    &ap.export,
                    &ap.read,
                    &ap.open,
                    APP,
                    &to_b,
                    &digest(&one),
                    &at,
                )
            })
            .unwrap();
        assert_eq!(
            packet
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["app", "build", "inputs", "package_sha256", "sequence"]
        );
        let initial = bh.execute(|s| s.handoff_snapshot(&bp.read, APP)).unwrap();
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &packet,
                &ids(),
                initial.as_deref(),
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .unwrap()
        );
        let view = bh
            .execute(|s| {
                page::handle(
                    s,
                    &bp.read,
                    &bp.write,
                    &bp.calc,
                    APP,
                    "synthetic",
                    "verified source",
                    &ids(),
                    &input([1, 1, 1]),
                    false,
                )
            })
            .unwrap();
        assert_eq!(view["inputs"], changed);
        assert_eq!(view["amounts"], json!([8824, 8824, 12353]));
        let mut conflict = packet.clone();
        conflict["inputs"]["weights"] = json!([1, 1, 1]);
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &conflict,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        let repeated = ah
            .execute(|s| {
                s.export_handoff(
                    &ap.export,
                    &ap.read,
                    &ap.open,
                    APP,
                    &to_b,
                    &digest(&one),
                    &at,
                )
            })
            .unwrap();
        let same_snapshot = bh.execute(|s| s.handoff_snapshot(&bp.read, APP)).unwrap();
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &repeated,
                &ids(),
                same_snapshot.as_deref(),
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .unwrap()
        );
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &packet,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        let before_local = bh.execute(|s| s.handoff_snapshot(&bp.read, APP)).unwrap();
        let later = input([6, 5, 7]);
        ah.execute(|s| {
            page::handle(
                s,
                &ap.read,
                &ap.write,
                &ap.calc,
                APP,
                "synthetic",
                "verified source",
                &ids(),
                &later,
                true,
            )
        })
        .unwrap();
        let second = ah
            .execute(|s| {
                s.export_handoff(
                    &ap.export,
                    &ap.read,
                    &ap.open,
                    APP,
                    &to_b,
                    &digest(&one),
                    &at,
                )
            })
            .unwrap();
        let local = input([4, 5, 7]);
        bh.execute(|s| {
            page::handle(
                s,
                &bp.read,
                &bp.write,
                &bp.calc,
                APP,
                "synthetic",
                "verified source",
                &ids(),
                &local,
                true,
            )
        })
        .unwrap();
        assert!(
            !bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &repeated,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .unwrap()
        );
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &second,
                &ids(),
                before_local.as_deref(),
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        let wrong = Peer {
            user: "bob",
            device: "A",
        };
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &wrong,
                &packet,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        let mut extra = packet.clone();
        extra["authorization"] = json!("not accepted");
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &extra,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&one),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        ah.execute(|s| s.revoke(&sc("alice", "A", "draft.write")))
            .unwrap();
        assert!(
            bh.execute(|s| s.save_draft(&ap.write, APP, "wrong", "wrong", "{}"))
                .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        bh.execute(|s| {
            s.revoke(&Scope {
                user: "alice".into(),
                device: "B".into(),
                page: "test-page".into(),
                action: "handoff.import".into(),
                task: "test-task".into(),
                resource: APP.into(),
            })
        })
        .unwrap();
        let (old_denied, new_denied) = bh
            .execute(|s| {
                Ok((
                    s.import_handoff(
                        &bp.import,
                        &bp.read,
                        &bp.write,
                        &bp.calc,
                        &bp.open,
                        APP,
                        &from_a,
                        &packet,
                        &ids(),
                        None,
                        "synthetic",
                        "verified source",
                        &digest(&one),
                        &bt,
                    )
                    .is_err(),
                    s.authorize(sc("alice", "B", "handoff.import")).is_err(),
                ))
            })
            .unwrap();
        assert!(old_denied && new_denied);
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        assert_eq!(
            bh.execute(|s| s.open_draft(&bp.read, APP))
                .unwrap()
                .unwrap()
                .2,
            local.to_string()
        );
        bh.execute(|s| {
            s.save_draft(
                &bp.write,
                APP,
                "synthetic",
                "revision two",
                &local.to_string(),
            )
        })
        .unwrap();
        bh.execute(|s| s.enqueue(&bp.queue, APP, "upgrade").map(|_| ()))
            .unwrap();
        bh.execute(|s| s.preview_candidate(&bp.preview, APP, "upgrade", &two, &digest(&two), &bt))
            .unwrap();
        bh.execute(|s| s.prepare_recovery(&bp.enable, APP, "upgrade", &digest(&two), &bt))
            .unwrap();
        assert!(
            bh.execute(|s| s.resume_recovery(&bp.enable, APP, "upgrade", &digest(&two), &bt))
                .unwrap()
        );
        bp = permits(&mut bh, "B");
        let view = bh
            .execute(|s| {
                page::handle(
                    s,
                    &bp.read,
                    &bp.write,
                    &bp.calc,
                    APP,
                    "revised",
                    "revision two",
                    &ids(),
                    &input([2, 2, 1]),
                    false,
                )
            })
            .unwrap();
        assert_eq!(view["inputs"], local);
        let a_trust = open_store(&a.join("trust"), StoreAccess::Existing).unwrap();
        let b_trust = open_store(&b.join("trust"), StoreAccess::Existing).unwrap();
        assert_eq!(a_trust.accepted_build(APP), Some(1));
        assert_eq!(b_trust.accepted_build(APP), Some(2));
        assert!(
            bh.execute(|s| s.import_handoff(
                &bp.import,
                &bp.read,
                &bp.write,
                &bp.calc,
                &bp.open,
                APP,
                &from_a,
                &packet,
                &ids(),
                None,
                "synthetic",
                "verified source",
                &digest(&two),
                &bt
            ))
            .is_err()
        );
        bh.recover().unwrap();
        bp = permits(&mut bh, "B");
        assert_eq!(
            bh.execute(|s| s.open_draft(&bp.read, APP))
                .unwrap()
                .unwrap()
                .2,
            local.to_string()
        );
        bh.execute(|s| s.switch_identity("bob", "B")).unwrap();
        let bob = |h: &mut ExclusiveHost, action: &str| {
            let p = sc("bob", "B", action);
            h.execute(|s| {
                s.grant(p.clone())?;
                s.authorize(p)
            })
            .unwrap()
        };
        let br = bob(&mut bh, "draft.read");
        let bw = bob(&mut bh, "draft.write");
        let bc = bob(&mut bh, "split.calculate");
        assert!(bh.execute(|s| s.open_draft(&br, APP)).unwrap().is_none());
        let fresh = json!({"total":30000,"ids":["a","b","child"],"weights":[2,2,1]});
        let view = bh
            .execute(|s| {
                page::handle(
                    s,
                    &br,
                    &bw,
                    &bc,
                    APP,
                    "revised",
                    "revision two",
                    &ids(),
                    &fresh,
                    false,
                )
            })
            .unwrap();
        assert_eq!(view["amounts"], json!([12000, 12000, 6000]));
        bh.execute(|s| s.switch_identity("alice", "B")).unwrap();
        bp = permits(&mut bh, "B");
        assert_eq!(
            bh.execute(|s| s.open_draft(&bp.read, APP))
                .unwrap()
                .unwrap()
                .2,
            local.to_string()
        );
        drop(ah);
        drop(bh);
        let mut reopened = ExclusiveHost::acquire(&b, "alice", "B").unwrap();
        reopened.recover().unwrap();
        let rp = permits(&mut reopened, "B");
        assert_eq!(
            reopened
                .execute(|s| s.open_draft(&rp.read, APP))
                .unwrap()
                .unwrap()
                .2,
            local.to_string()
        );
        let reopened_view = reopened
            .execute(|s| {
                page::handle(
                    s,
                    &rp.read,
                    &rp.write,
                    &rp.calc,
                    APP,
                    "revised",
                    "revision two",
                    &ids(),
                    &input([2, 2, 1]),
                    false,
                )
            })
            .unwrap();
        assert_eq!(reopened_view["inputs"], local);
        assert_eq!(reopened_view["amounts"], json!([7500, 9375, 13126]));
        drop(reopened);
        fs::remove_dir_all(base).unwrap();
    }
}
