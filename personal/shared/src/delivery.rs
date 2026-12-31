//! Interface only: there is no adapter for the existing paired Link.
//! Real authentication, explicit consent and serialized revocation belong to
//! a trusted platform adapter; no page or network payload may provide proof.
use crate::{Ticket, exclusive::ExclusiveHost, page, recovery::TrustInput};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub user: String,
    pub source_device: String,
    pub target_device: String,
    pub session_generation: u64,
    pub app: String,
    pub build: i64,
    pub sequence: i64,
    pub package_sha256: String,
    pub inputs_sha256: String,
}
#[derive(Clone, Debug)]
pub struct TrustedState {
    pub authenticated: bool,
    pub paired: bool,
    pub user: String,
    pub source_device: String,
    pub target_device: String,
    pub session_generation: u64,
    pub sender_approval: Option<Selection>,
    pub receiver_approval: Option<Selection>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum SendOutcome {
    /// A trusted adapter received a matching authenticated durable-import receipt.
    Confirmed,
    /// A byte may have left, or a receiver result cannot be confirmed.
    Unknown,
}

/// Implemented only by the trusted host, not a page. `state` must be a local
/// no-I/O snapshot. `send_if_current` must atomically recheck live session,
/// identity and both exact approvals under the host's revocation serialization
/// boundary immediately before sending. If any byte may have been sent, return
/// `Unknown` unless a verified receiver acknowledgment confirms it.
pub trait TrustedPairedTransport {
    fn state(&mut self) -> Result<TrustedState, String>;
    fn send_if_current(
        &mut self,
        selection: &Selection,
        frame: &[u8],
    ) -> Result<SendOutcome, String>;
}
/// No authenticated personal-data adapter is currently available.
pub struct Unavailable;
impl TrustedPairedTransport for Unavailable {
    fn state(&mut self) -> Result<TrustedState, String> {
        Err("personal-data transport unavailable".into())
    }
    fn send_if_current(&mut self, _: &Selection, _: &[u8]) -> Result<SendOutcome, String> {
        Err("personal-data transport unavailable".into())
    }
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn check_selection(s: &Selection) -> Result<(), String> {
    if s.user.is_empty()
        || s.source_device.is_empty()
        || s.target_device.is_empty()
        || s.source_device == s.target_device
        || s.app.is_empty()
        || s.build < 1
        || s.sequence < 1
        || s.session_generation == 0
        || s.user.len() > 256
        || s.source_device.len() > 128
        || s.target_device.len() > 128
        || s.app.len() > 255
        || s.package_sha256.len() != 64
        || s.inputs_sha256.len() != 64
        || ![&s.package_sha256, &s.inputs_sha256].iter().all(|x| {
            x.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
    {
        return Err("invalid selection".into());
    }
    Ok(())
}
fn check_state(s: &Selection, state: &TrustedState) -> Result<(), String> {
    if !state.authenticated
        || !state.paired
        || state.user != s.user
        || state.source_device != s.source_device
        || state.target_device != s.target_device
        || state.session_generation != s.session_generation
        || state.sender_approval.as_ref() != Some(s)
        || state.receiver_approval.as_ref() != Some(s)
    {
        return Err("paired session or explicit approval missing or changed".into());
    }
    Ok(())
}
fn validate_packet(s: &Selection, p: &Value) -> Result<Vec<u8>, String> {
    let obj = p.as_object().ok_or("invalid packet")?;
    if obj.len() != 5
        || obj.get("app").and_then(Value::as_str) != Some(s.app.as_str())
        || obj.get("build").and_then(Value::as_i64) != Some(s.build)
        || obj.get("package_sha256").and_then(Value::as_str) != Some(s.package_sha256.as_str())
        || obj.get("sequence").and_then(Value::as_i64) != Some(s.sequence)
    {
        return Err("packet selection mismatch".into());
    }
    let input = obj.get("inputs").ok_or("inputs missing")?;
    page::inputs(input)?;
    if hash(input.to_string().as_bytes()) != s.inputs_sha256 {
        return Err("selected inputs changed".into());
    }
    let wire = p.to_string().into_bytes();
    if wire.len() > 8192 {
        return Err("packet too large".into());
    }
    Ok(wire)
}
/// No bytes are handed to the transport before exact two-sided approval and
/// local Policy, current input and independently verified package checks.
/// The actual Link adapter must supply the atomic final check described above.
pub fn dispatch<T: TrustedPairedTransport>(
    host: &mut ExclusiveHost,
    transport: &mut T,
    selection: &Selection,
    packet: &Value,
    export: &Ticket,
    read: &Ticket,
    open: &Ticket,
    trust: &TrustInput<'_>,
) -> Result<SendOutcome, String> {
    check_selection(selection)?;
    check_state(selection, &transport.state()?)?;
    let frame = validate_packet(selection, packet)?;
    host.execute(|s| {
        if s.user != selection.user || s.device != selection.source_device {
            return Err("local identity changed".into());
        }
        s.check(export, "handoff.export", &selection.app)?;
        let snapshot = s.handoff_snapshot(read, &selection.app)?;
        if snapshot.as_deref() != Some(selection.inputs_sha256.as_str()) {
            return Err("local input changed".into());
        }
        let package = s
            .reopen_version(open, &selection.app, &selection.package_sha256, trust)?
            .ok_or("no current package")?;
        if hash(&package) != selection.package_sha256 {
            return Err("package changed".into());
        }
        let build: i64 =
            s.db.query_row(
                "SELECT build FROM current_versions WHERE user=?1 AND app=?2",
                rusqlite::params![s.user, selection.app],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if build != selection.build {
            return Err("build changed".into());
        }
        check_state(selection, &transport.state()?)?;
        transport.send_if_current(selection, &frame)
    })
}

/// A trusted receiver adapter must hold its existing authenticated-session and
/// explicit-consent serialization boundary through `apply`; it must not call
/// `apply` after any session, identity or approval change.
pub trait TrustedPairedReceiver {
    fn state(&mut self) -> Result<TrustedState, String>;
    fn apply_if_current<F: FnOnce() -> Result<bool, String>>(
        &mut self,
        selection: &Selection,
        apply: F,
    ) -> Result<bool, String>;
}
impl TrustedPairedReceiver for Unavailable {
    fn state(&mut self) -> Result<TrustedState, String> {
        Err("personal-data transport unavailable".into())
    }
    fn apply_if_current<F: FnOnce() -> Result<bool, String>>(
        &mut self,
        _: &Selection,
        _: F,
    ) -> Result<bool, String> {
        Err("personal-data transport unavailable".into())
    }
}
/// `peer` and all local capabilities are supplied by the trusted receiving host.
/// No transport adapter exists yet; calling the default implementation rejects.
pub fn receive<T: TrustedPairedReceiver>(
    host: &mut ExclusiveHost,
    transport: &mut T,
    selection: &Selection,
    packet: &Value,
    peer: &crate::handoff::Peer<'_>,
    import: &Ticket,
    read: &Ticket,
    write: &Ticket,
    calc: &Ticket,
    open: &Ticket,
    expected_ids: &[String],
    expected_input: Option<&str>,
    title: &str,
    source: &str,
    trust: &TrustInput<'_>,
) -> Result<bool, String> {
    check_selection(selection)?;
    check_state(selection, &transport.state()?)?;
    validate_packet(selection, packet)?;
    if peer.user != selection.user || peer.device != selection.source_device {
        return Err("peer mismatch".into());
    }
    transport.apply_if_current(selection, || {
        host.execute(|s| {
            if s.user != selection.user || s.device != selection.target_device {
                return Err("local identity changed".into());
            }
            s.import_handoff(
                import,
                read,
                write,
                calc,
                open,
                &selection.app,
                peer,
                packet,
                expected_ids,
                expected_input,
                title,
                source,
                &selection.package_sha256,
                trust,
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Service, policy::Scope};
    use nsh_package::SecretKey;
    use serde_json::json;
    use std::{fs, os::unix::fs::OpenOptionsExt};
    fn scope(device: &str, action: &str) -> Scope {
        Scope {
            user: "alice".into(),
            device: device.into(),
            page: "test-page".into(),
            action: action.into(),
            task: "test-task".into(),
            resource: "test-app".into(),
        }
    }
    fn issue(h: &mut ExclusiveHost, d: &str, a: &str) -> Ticket {
        let p = scope(d, a);
        h.execute(|s| {
            s.grant(p.clone())?;
            s.authorize(p)
        })
        .unwrap()
    }
    struct Spy {
        state: TrustedState,
        bytes: usize,
        apply: usize,
    }
    impl TrustedPairedTransport for Spy {
        fn state(&mut self) -> Result<TrustedState, String> {
            Ok(self.state.clone())
        }
        fn send_if_current(&mut self, _: &Selection, frame: &[u8]) -> Result<SendOutcome, String> {
            self.bytes += frame.len();
            Ok(SendOutcome::Unknown)
        }
    }
    impl TrustedPairedReceiver for Spy {
        fn state(&mut self) -> Result<TrustedState, String> {
            Ok(self.state.clone())
        }
        fn apply_if_current<F: FnOnce() -> Result<bool, String>>(
            &mut self,
            _: &Selection,
            apply: F,
        ) -> Result<bool, String> {
            self.apply += 1;
            apply()
        }
    }
    #[test]
    fn paired_without_explicit_selection_sends_zero_and_writes_zero() {
        let base = std::env::temp_dir().join(format!("pawko-delivery-deny-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let mut hosts = Vec::new();
        for device in ["A", "B"] {
            let dir = base.join(device);
            fs::create_dir(&dir).unwrap();
            drop(Service::initialize(&dir.join("state.sqlite"), "alice", device).unwrap());
            drop(
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(dir.join("authority.lock"))
                    .unwrap(),
            );
            let mut host = ExclusiveHost::acquire(&dir, "alice", device).unwrap();
            host.recover().unwrap();
            hosts.push(host);
        }
        let (left, right) = hosts.split_at_mut(1);
        let a = &mut left[0];
        let b = &mut right[0];
        let aw = issue(a, "A", "draft.write");
        let ar = issue(a, "A", "draft.read");
        let ae = issue(a, "A", "handoff.export");
        let ao = issue(a, "A", "version.open");
        let bw = issue(b, "B", "draft.write");
        let br = issue(b, "B", "draft.read");
        let bc = issue(b, "B", "split.calculate");
        let bi = issue(b, "B", "handoff.import");
        let bo = issue(b, "B", "version.open");
        let input = json!({"total":30001,"ids":["a","b","child"],"weights":[5,5,7]});
        a.execute(|s| s.save_draft(&aw, "test-app", "A", "synthetic", &input.to_string()))
            .unwrap();
        b.execute(|s| s.save_draft(&bw, "test-app", "B", "synthetic", &input.to_string()))
            .unwrap();
        let before_a = a.execute(|s| s.open_draft(&ar, "test-app")).unwrap();
        let before_b = b.execute(|s| s.open_draft(&br, "test-app")).unwrap();
        let root = SecretKey::generate().unwrap().public();
        let approved = None;
        let trust = TrustInput {
            directory: &base.join("missing-trust"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let selection = Selection {
            user: "alice".into(),
            source_device: "A".into(),
            target_device: "B".into(),
            session_generation: 7,
            app: "test-app".into(),
            build: 1,
            sequence: 1,
            package_sha256: "a".repeat(64),
            inputs_sha256: hash(input.to_string().as_bytes()),
        };
        let packet = json!({"app":"test-app","build":1,"package_sha256":"a".repeat(64),"sequence":1,"inputs":input});
        let state = TrustedState {
            authenticated: true,
            paired: true,
            user: "alice".into(),
            source_device: "A".into(),
            target_device: "B".into(),
            session_generation: 7,
            sender_approval: None,
            receiver_approval: None,
        };
        let mut spy = Spy {
            state,
            bytes: 0,
            apply: 0,
        };
        assert!(dispatch(a, &mut spy, &selection, &packet, &ae, &ar, &ao, &trust).is_err());
        let peer = crate::handoff::Peer {
            user: "alice",
            device: "A",
        };
        let ids = vec!["a".into(), "b".into(), "child".into()];
        assert!(
            receive(
                b,
                &mut spy,
                &selection,
                &packet,
                &peer,
                &bi,
                &br,
                &bw,
                &bc,
                &bo,
                &ids,
                None,
                "B",
                "synthetic",
                &trust
            )
            .is_err()
        );
        spy.state.sender_approval = Some(selection.clone());
        spy.state.receiver_approval = Some(selection.clone());
        spy.state.paired = false;
        assert!(dispatch(a, &mut spy, &selection, &packet, &ae, &ar, &ao, &trust).is_err());
        spy.state.paired = true;
        spy.state.user = "bob".into();
        assert!(dispatch(a, &mut spy, &selection, &packet, &ae, &ar, &ao, &trust).is_err());
        spy.state.user = "alice".into();
        spy.state.session_generation += 1;
        assert!(dispatch(a, &mut spy, &selection, &packet, &ae, &ar, &ao, &trust).is_err());
        spy.state.session_generation = selection.session_generation;
        let mut changed = packet.clone();
        changed["inputs"]["total"] = json!(1);
        assert!(dispatch(a, &mut spy, &selection, &changed, &ae, &ar, &ao, &trust).is_err());
        assert!(
            receive(
                b,
                &mut spy,
                &selection,
                &changed,
                &peer,
                &bi,
                &br,
                &bw,
                &bc,
                &bo,
                &ids,
                None,
                "B",
                "synthetic",
                &trust
            )
            .is_err()
        );
        assert_eq!((spy.bytes, spy.apply), (0, 0));
        assert_eq!(
            a.execute(|s| s.open_draft(&ar, "test-app")).unwrap(),
            before_a
        );
        assert_eq!(
            b.execute(|s| s.open_draft(&br, "test-app")).unwrap(),
            before_b
        );
        let mut unavailable = Unavailable;
        assert!(
            dispatch(
                a,
                &mut unavailable,
                &selection,
                &packet,
                &ae,
                &ar,
                &ao,
                &trust
            )
            .is_err()
        );
        assert!(
            receive(
                b,
                &mut unavailable,
                &selection,
                &packet,
                &peer,
                &bi,
                &br,
                &bw,
                &bc,
                &bo,
                &ids,
                None,
                "B",
                "synthetic",
                &trust
            )
            .is_err()
        );
        drop(hosts);
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn scope_revocation_identity_and_selection_fail_closed() {
        let selection = Selection {
            user: "alice".into(),
            source_device: "A".into(),
            target_device: "B".into(),
            session_generation: 7,
            app: "app".into(),
            build: 1,
            sequence: 1,
            package_sha256: "a".repeat(64),
            inputs_sha256: "b".repeat(64),
        };
        let mut state = TrustedState {
            authenticated: true,
            paired: true,
            user: "alice".into(),
            source_device: "A".into(),
            target_device: "B".into(),
            session_generation: 7,
            sender_approval: Some(selection.clone()),
            receiver_approval: Some(selection.clone()),
        };
        assert!(check_state(&selection, &state).is_ok());
        state.paired = false;
        assert!(check_state(&selection, &state).is_err());
        state.paired = true;
        state.user = "bob".into();
        assert!(check_state(&selection, &state).is_err());
        state.user = "alice".into();
        state.session_generation = 8;
        assert!(check_state(&selection, &state).is_err());
        state.session_generation = 7;
        state.receiver_approval.as_mut().unwrap().build = 2;
        assert!(check_state(&selection, &state).is_err());
    }
    #[test]
    fn separate_installation_processes_reject_without_a_real_link() {
        use std::{
            env,
            process::{Command, Stdio},
        };
        let child = env::var("PAWKO_DELIVERY_CHILD").ok();
        let base = child
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("pawko-delivery-process-{}", std::process::id()))
            });
        if child.is_none() {
            fs::create_dir(&base).unwrap();
        }
        let device = if child.is_some() { "B" } else { "A" };
        let dir = base.join(device);
        fs::create_dir(&dir).unwrap();
        drop(Service::initialize(&dir.join("state.sqlite"), "alice", device).unwrap());
        drop(
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(dir.join("authority.lock"))
                .unwrap(),
        );
        let mut h = ExclusiveHost::acquire(&dir, "alice", device).unwrap();
        h.recover().unwrap();
        let w = issue(&mut h, device, "draft.write");
        let r = issue(&mut h, device, "draft.read");
        let o = issue(&mut h, device, "version.open");
        let e = issue(&mut h, device, "handoff.export");
        let i = issue(&mut h, device, "handoff.import");
        let c = issue(&mut h, device, "split.calculate");
        let input = json!({"total":30001,"ids":["a","b","child"],"weights":[5,5,7]});
        h.execute(|s| s.save_draft(&w, "test-app", "initial", "synthetic", &input.to_string()))
            .unwrap();
        let before = h.execute(|s| Ok(s.db.total_changes())).unwrap();
        let root = SecretKey::generate().unwrap().public();
        let approved = None;
        let trust = TrustInput {
            directory: &dir.join("missing"),
            root: &root,
            approved: &approved,
            runtime: "0.11.1",
        };
        let selection = Selection {
            user: "alice".into(),
            source_device: "A".into(),
            target_device: "B".into(),
            session_generation: 7,
            app: "test-app".into(),
            build: 1,
            sequence: 1,
            package_sha256: "a".repeat(64),
            inputs_sha256: hash(input.to_string().as_bytes()),
        };
        let packet = json!({"app":"test-app","build":1,"package_sha256":"a".repeat(64),"sequence":1,"inputs":input});
        let mut unavailable = Unavailable;
        if child.is_some() {
            let peer = crate::handoff::Peer {
                user: "alice",
                device: "A",
            };
            let ids = vec!["a".into(), "b".into(), "child".into()];
            assert!(
                receive(
                    &mut h,
                    &mut unavailable,
                    &selection,
                    &packet,
                    &peer,
                    &i,
                    &r,
                    &w,
                    &c,
                    &o,
                    &ids,
                    None,
                    "bad",
                    "bad",
                    &trust
                )
                .is_err()
            );
        } else {
            assert!(
                dispatch(
                    &mut h,
                    &mut unavailable,
                    &selection,
                    &packet,
                    &e,
                    &r,
                    &o,
                    &trust
                )
                .is_err()
            );
        }
        assert_eq!(h.execute(|s| Ok(s.db.total_changes())).unwrap(), before);
        assert_eq!(
            h.execute(|s| s.open_draft(&r, "test-app"))
                .unwrap()
                .unwrap()
                .0,
            "initial"
        );
        drop(h);
        if child.is_none() {
            let status = Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "delivery::tests::separate_installation_processes_reject_without_a_real_link",
                ])
                .env("PAWKO_DELIVERY_CHILD", &base)
                .stdout(Stdio::null())
                .status()
                .unwrap();
            assert!(status.success());
            let db = rusqlite::Connection::open_with_flags(
                base.join("B/state.sqlite"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )
            .unwrap();
            assert_eq!(
                db.query_row(
                    "SELECT title FROM drafts WHERE user='alice' AND app='test-app'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                "initial"
            );
            drop(db);
            fs::remove_dir_all(base).unwrap();
        }
    }
}
