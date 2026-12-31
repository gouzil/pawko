//! Synthetic baseline: can an old view mutate the new version after activation?
use nsh_package::{App, Contents, HostProfile, SecretKey, build, certify};
use pawko_personal_shared::{
    Service, Ticket, exclusive::ExclusiveHost, page, policy::Scope, recovery::TrustInput,
};
use pawko_personal_trust::{StoreAccess, accept, open_store};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
const APP: &str = "com.example.chat-split";
fn digest(v: &[u8]) -> String {
    format!("{:x}", Sha256::digest(v))
}
fn scope(action: &str) -> Scope {
    Scope {
        user: "alice".into(),
        device: "test-device".into(),
        page: "split".into(),
        action: action.into(),
        task: "view".into(),
        resource: APP.into(),
    }
}
fn issue(h: &mut ExclusiveHost, action: &str) -> Ticket {
    h.execute(|s| {
        let x = scope(action);
        s.grant(x.clone())?;
        s.authorize(x)
    })
    .unwrap()
}
fn activate(h: &mut ExclusiveHost, request: &str, bytes: &[u8], t: &TrustInput) {
    let q = issue(h, "draft.enqueue");
    h.execute(|s| s.enqueue(&q, APP, request).map(|_| ()))
        .unwrap();
    let p = issue(h, "version.preview");
    let hash = digest(bytes);
    h.execute(|s| s.preview_candidate(&p, APP, request, bytes, &hash, t))
        .unwrap();
    let e = issue(h, "version.enable");
    h.execute(|s| s.prepare_recovery(&e, APP, request, &hash, t))
        .unwrap();
    assert!(
        h.execute(|s| s.resume_recovery(&e, APP, request, &hash, t))
            .unwrap()
    );
}
#[test]
#[ignore = "requires isolated prebuilt synthetic bundles"]
fn old_view_after_upgrade() {
    let dir = env::var("PAWKO_FENCE_DIR").unwrap();
    let d = Path::new(&dir);
    fs::create_dir(d).unwrap();
    let source = env::var("PAWKO_FENCE_SOURCE").unwrap();
    let source = Path::new(&source);
    let root = SecretKey::generate().unwrap();
    let key = SecretKey::generate().unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let cert = certify(
        &root,
        &key.public(),
        &[APP.into(), "com.example.other".into()],
        now - 60,
        now + 3600,
    );
    let caps: Value =
        serde_json::from_slice(&fs::read(source.join("capabilities.json")).unwrap()).unwrap();
    let make = |n: u64| {
        build(
            &Contents::new(
                App {
                    id: APP.into(),
                    name: "Synthetic".into(),
                    version: "1".into(),
                    build: n,
                },
                fs::read_to_string(source.join(format!("bundle-{n}.js"))).unwrap(),
            )
            .capabilities(caps.clone()),
            &key,
            &cert,
        )
        .unwrap()
    };
    let one = make(1);
    let two = make(2);
    let seed = build(
        &Contents::new(
            App {
                id: "com.example.other".into(),
                name: "Seed".into(),
                version: "1".into(),
                build: 1,
            },
            "seed",
        ),
        &key,
        &cert,
    )
    .unwrap();
    let mut tr = open_store(&d.join("trust"), StoreAccess::AuthorizedFirstInitialization).unwrap();
    tr.add_root(root.public());
    accept(
        &mut tr,
        &seed,
        "",
        "com.example.other",
        &HostProfile::new("0.11.1"),
        &None,
    )
    .unwrap();
    drop(tr);
    fs::write(d.join("root.pub"), root.public().to_base64()).unwrap();
    fs::write(d.join("v1.nshpkg"), &one).unwrap();
    fs::write(d.join("v2.nshpkg"), &two).unwrap();
    drop(Service::initialize(&d.join("state.sqlite"), "alice", "test-device").unwrap());
    drop(
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(d.join("authority.lock"))
            .unwrap(),
    );
    let public = root.public();
    let allowed = Some(caps);
    let trust_dir = d.join("trust");
    let t = TrustInput {
        directory: &trust_dir,
        root: &public,
        approved: &allowed,
        runtime: "0.11.1",
    };
    let mut h = ExclusiveHost::acquire(d, "alice", "test-device").unwrap();
    h.recover().unwrap();
    let write = issue(&mut h, "draft.write");
    let ids = vec!["adult1".into(), "adult2".into(), "child".into()];
    let saved = json!({"total":30000,"ids":ids,"weights":[5,6,7]});
    h.execute(|s| s.save_draft(&write, APP, "test", "source", &saved.to_string()))
        .unwrap();
    activate(&mut h, "first", &one, &t);
    let mut added = allowed.as_ref().unwrap().clone();
    added["network"]["hosts"] = json!(["example.invalid"]);
    let forbidden = build(
        &Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic".into(),
                version: "1".into(),
                build: 2,
            },
            fs::read_to_string(source.join("bundle-2.js")).unwrap(),
        )
        .capabilities(added),
        &key,
        &cert,
    )
    .unwrap();
    let q = issue(&mut h, "draft.enqueue");
    h.execute(|s| s.enqueue(&q, APP, "forbidden").map(|_| ()))
        .unwrap();
    let p = issue(&mut h, "version.preview");
    let denial = h
        .execute(|s| {
            Ok(s.preview_candidate(&p, APP, "forbidden", &forbidden, &digest(&forbidden), &t))
        })
        .unwrap();
    assert_eq!(denial.unwrap_err(), "capability approval mismatch");
    let read = issue(&mut h, "draft.read");
    let write = issue(&mut h, "draft.write");
    let calc = issue(&mut h, "split.calculate");
    assert_eq!(
        h.execute(|s| s.open_draft(&read, APP)).unwrap().unwrap().2,
        saved.to_string()
    );
    let original = page::dispatch(
        &mut h,
        "pawko.split.open",
        &read,
        &write,
        &calc,
        APP,
        "old",
        "source",
        &ids,
        &saved,
    )
    .unwrap();
    assert_eq!(original["inputs"], saved);
    let queued = serde_json::to_vec(&json!({"total":30000,"ids":ids,"weights":[9,9,9]})).unwrap();
    activate(&mut h, "second", &two, &t);
    let new_read = issue(&mut h, "draft.read");
    let new_calc = issue(&mut h, "split.calculate");
    let old = json!({"total":30000,"ids":ids,"weights":[9,9,9]});
    let mixed = h
        .execute(|s| {
            Ok(page::handle(
                s, &new_read, &write, &new_calc, APP, "old", "source", &ids, &old, false,
            ))
        })
        .unwrap();
    assert_eq!(mixed.unwrap_err(), "view version changed");
    assert!(
        h.execute(|s| Ok(s.open_draft(&read, APP)))
            .unwrap()
            .is_err()
    );
    assert!(
        h.execute(|s| Ok(s.save_draft(&write, APP, "old", "source", &old.to_string())))
            .unwrap()
            .is_err()
    );
    assert!(
        h.execute(|s| Ok(s.calculate(&calc, APP, 30000, 0, &[9, 9, 9])))
            .unwrap()
            .is_err()
    );
    assert_eq!(
        h.execute(|s| s.open_draft(&new_read, APP))
            .unwrap()
            .unwrap()
            .2,
        saved.to_string()
    );
    assert!(
        page::dispatch_json(
            &mut h,
            "pawko.split.update",
            false,
            &read,
            &write,
            &calc,
            APP,
            "old",
            "source",
            &ids,
            &queued,
        )
        .is_err()
    );
    h.recover().unwrap();
    let new_read = issue(&mut h, "draft.read");
    let new_write = issue(&mut h, "draft.write");
    let new_calc = issue(&mut h, "split.calculate");
    assert_eq!(
        h.execute(|s| s.open_draft(&new_read, APP))
            .unwrap()
            .unwrap()
            .2,
        saved.to_string()
    );
    let reply = page::dispatch_json(
        &mut h,
        "pawko.split.update",
        false,
        &new_read,
        &new_write,
        &new_calc,
        APP,
        "new",
        "source",
        &ids,
        &serde_json::to_vec(&saved).unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&reply).unwrap()["inputs"],
        saved
    );
    let st = issue(&mut h, "version.start");
    let op = issue(&mut h, "version.open");
    let pending = h
        .execute(|s| s.begin_start(&st, &op, APP, &digest(&two), "new-view", &t))
        .unwrap();
    let stale = h
        .execute(|s| {
            Ok(page::handle(
                s, &new_read, &new_write, &new_calc, APP, "old", "source", &ids, &old, false,
            ))
        })
        .unwrap();
    assert_eq!(stale.unwrap_err(), "view version changed");
    let r = issue(&mut h, "draft.read");
    let w = issue(&mut h, "draft.write");
    let c = issue(&mut h, "split.calculate");
    assert_eq!(
        h.execute(|s| page::handle(s, &r, &w, &c, APP, "new", "source", &ids, &saved, false))
            .unwrap()["inputs"],
        saved
    );
    let before_health = h
        .execute(|s| {
            Ok(page::handle(
                s, &r, &w, &c, APP, "new", "source", &ids, &old, true,
            ))
        })
        .unwrap();
    assert_eq!(before_health.unwrap_err(), "startup unconfirmed");
    h.execute(|s| {
        s.finish_start(
            &st,
            &pending.lease,
            pawko_personal_shared::recovery::StartupOutcome::Healthy,
            &t,
        )
    })
    .unwrap();
    let updated = json!({"total":30000,"ids":ids,"weights":[5,7,7]});
    let current = page::dispatch(
        &mut h,
        "pawko.split.update",
        &r,
        &w,
        &c,
        APP,
        "new",
        "source",
        &ids,
        &updated,
    )
    .unwrap();
    assert_eq!(current["inputs"], updated);
    assert_eq!(
        h.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap().2,
        updated.to_string()
    );
    h.execute(|s| s.revoke(&scope("draft.write"))).unwrap();
    let rr = issue(&mut h, "draft.read");
    let ww = issue(&mut h, "draft.write");
    let cc = issue(&mut h, "split.calculate");
    assert!(
        h.execute(|s| Ok(page::handle(
            s, &rr, &w, &cc, APP, "old", "source", &ids, &old, false
        )))
        .unwrap()
        .is_err()
    );
    assert_eq!(
        page::dispatch(
            &mut h,
            "pawko.split.open",
            &rr,
            &ww,
            &cc,
            APP,
            "new",
            "source",
            &ids,
            &saved
        )
        .unwrap()["inputs"],
        updated
    );
    let e = issue(&mut h, "version.enable");
    assert!(
        !h.execute(|s| s.resume_recovery(&e, APP, "second", &digest(&two), &t))
            .unwrap()
    );
    println!(
        "VERSION_FENCE denied added network, old/mixed/direct tickets, pending write, stopped ticket; new view preserved input and duplicate activation=false"
    );
}
