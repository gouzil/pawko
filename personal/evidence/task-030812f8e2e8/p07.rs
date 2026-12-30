//! Trusted test driver only. The signed page keeps its two existing split calls.
use super::*;
use crate::{
    auth_anchor::FileAnchor,
    mock_auth::{Grant, MockAuth, Refusal, Response},
    policy::{Policy, Scope},
};
use pawko_personal_shared::auth_replay::AnchorState;
use std::{io::Write, os::unix::fs::OpenOptionsExt};

include!("durable.inc");

const UPDATE: &str = "pawko.split.update";
const OPEN: &str = "pawko.split.open";

fn auth_scope(action: &str) -> pawko_personal_shared::policy::Scope {
    let mut s = super::super::scope("album-auth", action);
    s.resource = APP.into();
    s
}

fn issue_auth(host: &mut ExclusiveHost, action: &str) -> Ticket {
    let target = auth_scope(action);
    host.execute(|s| {
        s.grant(target.clone())?;
        s.authorize(target)
    })
    .unwrap()
}

fn snapshot(db: &Connection) -> (i64, String) {
    db.query_row(
        "SELECT (SELECT count(*) FROM write_audit),inputs FROM drafts WHERE user='alice' AND app=?1",
        [super::APP],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn gesture(
    page: &mut Headless,
    shared: &Arc<Mutex<ViewHost>>,
    db: &Connection,
    event: &str,
    allowed: bool,
) {
    let (count, old) = snapshot(db);
    let old_inputs: Value = serde_json::from_str(&old).unwrap();
    let shift = if old_inputs["weights"][0].as_i64().unwrap() >= 10 {
        -30.
    } else {
        30.
    };
    let before = shared.lock().unwrap().calls.len();
    let answers = page.host().calls_answered();
    let graph = "label:成人A graph";
    let width = format!("{:?}", page.screen().layout(graph).unwrap().unwrap().bounds);
    page.drag(
        "label:成人A weight",
        Point::new(Points(shift), Points(0.)),
        DragOptions::default(),
    )
    .unwrap();
    page.wait_for(if allowed { "Ready" } else { "Update denied" })
        .unwrap();
    page.wait(std::time::Duration::from_millis(250)).unwrap();
    let (now, saved) = snapshot(db);
    let view = shared.lock().unwrap();
    assert_eq!(view.calls.len(), before + 1);
    assert_eq!(page.host().calls_answered(), answers + 1);
    assert_eq!(page.host().calls_in_flight(), 0);
    let (name, result) = &view.calls[before];
    assert_eq!(name, UPDATE);
    if !allowed {
        assert_eq!(result["error"], "host recovery required");
        assert_eq!((now, saved), (count, old));
        println!("GLOBAL event={event} update=1 screen=denied draft_delta=0 unchanged=true");
        return;
    }
    assert_eq!(now, count + 1);
    assert_ne!(old, saved);
    let inputs: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(result["inputs"], inputs);
    assert_eq!(inputs["total"], 30000);
    let amounts = result["amounts"].as_array().unwrap();
    assert_eq!(amounts.len(), 3);
    assert_eq!(
        amounts.iter().map(|x| x.as_u64().unwrap()).sum::<u64>(),
        30000
    );
    let texts = page.screen().texts();
    for (label, amount) in ["成人A", "成人B", "儿童"].into_iter().zip(amounts) {
        let cents = amount.as_u64().unwrap();
        assert!(texts.contains(&format!("{label} {}.{:02}", cents / 100, cents % 100).as_str()));
    }
    assert_ne!(
        width,
        format!("{:?}", page.screen().layout(graph).unwrap().unwrap().bounds)
    );
    println!(
        "DRAG event={event} dx={shift} ticket_owner=same method={name} callback_delta=1 draft_delta=1 audit={count}->{now} sqlite={saved} amounts={} rendered={texts:?}",
        result["amounts"]
    );
}

pub(super) fn run(
    d: &Path,
    phase: &str,
    page: &mut Headless,
    shared: &Arc<Mutex<ViewHost>>,
    saved: &str,
) {
    let db = Connection::open_with_flags(
        d.join("state.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let dir = d.join("restricted");
    let mut anchor = FileAnchor::new(&d.join("protected/anchor.json"));
    let mut directory = scope();
    let actor = auth_scope("auth.claim");
    directory.user = actor.user;
    directory.device = actor.device;
    let mut policy = Policy::default();
    let mut auth = MockAuth::default();
    let old_count = usize::from(phase == "verify");
    if phase == "reopen" {
        fs::create_dir(&dir).unwrap();
        fs::create_dir(d.join("protected")).unwrap();
        anchor.seed(&AnchorState::Legacy(vec![]));
        let mut view = shared.lock().unwrap();
        let t = issue_auth(&mut view.h, "auth.migrate");
        view.h
            .execute(|s| s.migrate_auth_replay(&t, APP, &mut anchor))
            .unwrap();
    }
    let ticket = issue_auth(&mut shared.lock().unwrap().h, "auth.claim");
    let rows = || {
        db.query_row(
            "SELECT count(*) FROM auth_requests WHERE user='alice' AND app=?1",
            [APP],
            |r| r.get::<_, usize>(0),
        )
        .unwrap()
    };
    page.wait(std::time::Duration::from_millis(250)).unwrap();
    assert_eq!(shared.lock().unwrap().calls.len(), 1);
    assert_eq!(shared.lock().unwrap().calls[0].0, OPEN);
    assert_eq!(page.host().calls_answered(), 1);
    assert_eq!(files(d), old_count);
    assert_eq!(snapshot(&db).1, saved);
    let baseline = snapshot(&db);
    assert_eq!(
        rows(),
        if phase == "reopen" {
            0
        } else {
            OLD.len() + old_count
        }
    );
    println!(
        "OPEN phase={phase} pid={} install={} host={:p} version=3 open=1 update=0 writes={} restricted={} reserved={} inputs={saved}",
        std::process::id(),
        d.display(),
        Arc::as_ptr(shared),
        baseline.0,
        files(d),
        rows()
    );

    assert!(policy.grant(directory.clone()));
    let reserve = |id: &str,
                   response: Response,
                   auth: &mut MockAuth,
                   policy: &Policy,
                   anchor: &mut FileAnchor| {
        challenge(
            &mut shared.lock().unwrap().h,
            &ticket,
            anchor,
            auth,
            policy,
            &directory,
            id,
            response,
        )
    };
    let save = |g: &Grant, p: &Policy, id: &str| write(g, p, &directory, id, &dir);
    if phase == "reopen" {
        for (id, answer, reason) in [
            ("missing", Response::Missing, Refusal::Missing),
            ("timeout", Response::Timeout, Refusal::Timeout),
            ("denied", Response::Denied, Refusal::Denied),
        ] {
            let result = reserve(id, answer, &mut auth, &policy, &mut anchor);
            assert_eq!(result.err(), Some(reason));
            assert_eq!(files(d), 0);
            println!(
                "AUTH id={id} response={answer:?} reserved={} restricted=0",
                rows()
            );
            gesture(page, shared, &db, id, true);
        }
        policy.revoke(&directory);
        let refused = reserve(
            "directory-revoked",
            Response::Approved,
            &mut auth,
            &policy,
            &mut anchor,
        );
        assert_eq!(refused.err(), Some(Refusal::Directory));
        assert_eq!(files(d), 0);
        println!("AUTH id=directory-revoked revoked_before=true result=Directory restricted=0");
        gesture(page, shared, &db, "revoked-before", true);
        assert!(policy.grant(directory.clone()));
        let old = reserve(
            "old-approved",
            Response::Approved,
            &mut auth,
            &policy,
            &mut anchor,
        )
        .unwrap();
        assert!(old.current(&policy, &directory, "old-approved"));
        policy.revoke(&directory);
        assert_eq!(save(&old, &policy, "old-approved"), Err(Refusal::Directory));
        assert_eq!(files(d), 0);
        println!("AUTH id=old-approved revoked_after=true commit=Directory restricted=0");
        gesture(page, shared, &db, "revoked-after", true);
        assert!(policy.grant(directory.clone()));
        assert_eq!(save(&old, &policy, "old-approved"), Err(Refusal::Directory));
        assert_eq!(files(d), 0);
        println!("AUTH event=regrant late_approval=stale restricted=0");
        gesture(page, shared, &db, "regrant", true);
        // Same reservation point as the old uncertain-exit case. No challenge or output.
        assert!(claim(
            &mut shared.lock().unwrap().h,
            &ticket,
            "uncertain",
            &mut anchor
        ));
        println!("AUTH id=uncertain reserved_only=true restricted=0");
    }
    for id in OLD
        .iter()
        .copied()
        .chain((phase == "verify").then_some("fresh"))
    {
        assert_eq!(
            reserve(id, Response::Approved, &mut auth, &policy, &mut anchor).err(),
            Some(Refusal::Replay)
        );
        assert_eq!(files(d), old_count);
        println!(
            "DUP phase={phase} id={id} approved_retry=blocked_before_challenge restricted_delta=0"
        );
    }
    assert_eq!(rows(), OLD.len() + old_count);
    if phase == "fresh" {
        assert_eq!(snapshot(&db), baseline);
        assert_eq!(files(d), 0);
        println!("CONFIRM phase=fresh request=fresh explicit_synthetic=true before=0");
        let fresh = reserve("fresh", Response::Approved, &mut auth, &policy, &mut anchor).unwrap();
        save(&fresh, &policy, "fresh").unwrap();
        assert_eq!(files(d), 1);
        assert_eq!(
            reserve("fresh", Response::Approved, &mut auth, &policy, &mut anchor).err(),
            Some(Refusal::Replay)
        );
        println!("AUTH id=fresh response=Approved restricted_delta=1 duplicate=denied");
    }
    assert_eq!(files(d), usize::from(phase != "reopen"));
    if files(d) == 1 {
        assert_eq!(
            fs::read(dir.join("synthetic-output")).unwrap(),
            b"synthetic"
        );
    }
    if phase != "reopen" {
        assert_eq!(snapshot(&db), baseline);
        gesture(page, shared, &db, phase, true);
    }
    let (count, inputs) = snapshot(&db);
    let delta = if phase == "reopen" { 6 } else { 1 };
    assert_eq!(count, baseline.0 + delta);
    assert_eq!(shared.lock().unwrap().calls.len() as i64, delta + 1);
    fs::write(
        d.join("p07-checkpoint.json"),
        json!({"inputs":inputs, "audit":count}).to_string(),
    )
    .unwrap();
    if phase == "verify" {
        let mut view = shared.lock().unwrap();
        let h = &mut view.h;
        let claim_scope = auth_scope("auth.claim");
        h.execute(|s| s.revoke(&claim_scope)).unwrap();
        let error = h
            .execute(|s| s.claim_auth_request(&ticket, APP, "global-stale", &mut anchor))
            .unwrap_err();
        assert_eq!(error, "stale or denied");
        assert_eq!(h.execute(|_| Ok(())).unwrap_err(), "host recovery required");
        drop(view);
        gesture(page, shared, &db, "stale-claim", false);
        assert_eq!(files(d), 1);
        assert_eq!(rows(), 7);
    }
    println!(
        "P07_OK phase={phase} pid={} approved_claims={} restricted={} page_delta={delta} draft_updates={count}",
        std::process::id(),
        rows(),
        files(d)
    );
}
