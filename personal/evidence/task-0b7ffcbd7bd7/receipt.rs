use super::*;
use pawko_personal_shared::experimental_activation::{
    ActivationHead, ApprovalInspection, ApprovalLease, ApprovalPublication, confirm_handoff_experimental,
    inspect_upgrade_readonly,
};

type Prior = (u64, [u8; 32]);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

// Host-owned synthetic decision, provisioned before CAS. No later re-approval.
pub(super) fn grant(head: &HeadFiles, decision: &Value) {
    let raw = serde_json::to_vec(&decision["record"]).unwrap();
    let grant = json!({"prior":decision["prior"], "digest":hash(&raw),
        "expires":now()+3600, "active":true});
    fs::write(head.dir.join("live-grant.json"), grant.to_string()).unwrap();
}

fn read_value(file: &Path) -> Result<Value, String> {
    let data = fs::read(file).map_err(|_| "receipt material missing")?;
    serde_json::from_slice(&data).map_err(|_| "bad receipt material".into())
}

pub(crate) fn publication(
    head: &HeadFiles,
    prior: Prior,
    proposed: &[u8],
) -> Result<ApprovalPublication, String> {
    let (version, pointer) = head.pointer()?;
    let next = prior.0.checked_add(1).ok_or("invalid version")?;
    let log = fs::read_to_string(head.dir.join("accepted.log")).map_err(|_| "history unavailable")?;
    for (index, line) in log.lines().enumerate() {
        let entry: Value = serde_json::from_str(line).map_err(|_| "history corrupt")?;
        if entry["version"] != index + 1 {
            return Err("history discontinuity".into());
        }
        let bytes = head.read_record(
            USER,
            DEVICE,
            &head.install,
            entry["digest"].as_str().ok_or("missing digest")?,
        )?;
        let record: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid history record")?;
        for key in ["operation", "phase", "version"] {
            if record[key] != entry[key] {
                return Err("history binding mismatch".into());
            }
        }
    }
    if log.lines().count() as u64 != version
        || head.accepted_at(USER, DEVICE, &head.install, prior.0)?.0 != prior.1
    {
        return Err("history does not settle pointer".into());
    }
    if (version, pointer) == prior {
        // Absence alone cannot resolve an in-flight or lost publication.
        if read_value(&head.dir.join("settled.json"))? != json!({"prior":prior,"proposed":hash(proposed)}) {
            return Err("missing final negative receipt".into());
        }
        return Ok(ApprovalPublication::NotAccepted);
    }
    if version != next
        || digest_bytes(proposed) != pointer
        || head.accepted_at(USER, DEVICE, &head.install, next)?.1 != proposed
    {
        return Err("conflicting approval history".into());
    }
    Ok(ApprovalPublication::Accepted)
}

struct Lease<'a> {
    head: &'a HeadFiles,
    prior: Prior,
    raw: Vec<u8>,
    checks: std::cell::Cell<u8>,
    _lock: CasLock,
}

impl ApprovalLease for Lease<'_> {
    fn check(&self) -> Result<(), String> {
        self.checks.set(self.checks.get() + 1);
        if self.checks.get() == 2 && self.head.dir.join("revoke-during-confirm").exists() {
            return Err("grant withdrawn before commit".into());
        }
        let current = read_value(&self.head.dir.join("live-grant.json"))?;
        let decision = read_value(&self.head.dir.join("decision.json"))?;
        if current["expires"].as_u64().is_none_or(|end| end <= now()) {
            return Err("upgrade approval expired".into());
        }
        if current["active"] != true
            || current["prior"] != json!(self.prior)
            || current["digest"] != hash(&self.raw)
            || decision["prior"] != json!(self.prior)
            || decision["approved"] != true
            || serde_json::to_vec(&decision["record"]).map_err(|_| "decision malformed")? != self.raw
            || publication(self.head, self.prior, &self.raw)? != ApprovalPublication::Accepted
        {
            return Err("upgrade grant denied".into());
        }
        Ok(())
    }
}

pub(super) fn hold<'a>(
    head: &'a HeadFiles,
    prior: Prior,
    approved: &[u8],
) -> Result<Box<dyn ApprovalLease + 'a>, String> {
    let lock = CasLock::acquire(&head.dir).map_err(|_| "receipt busy")?;
    Ok(Box::new(Lease {
        head,
        prior,
        raw: approved.to_vec(),
        checks: std::cell::Cell::new(0),
        _lock: lock,
    }))
}

fn confirm(
    h: &mut ExclusiveHost,
    case: &str,
    receipt: &ApprovalInspection,
    t: &TrustInput<'_>,
    head: &HeadFiles,
) -> Result<(), String> {
    let page = if matches!(case, "wrong_page" | "wrong_scope") { "unrelated" } else { PAGE };
    let task = if case == "wrong_task" { REQ } else { NEXT };
    let action = if case == "wrong_action" { "version.enable" } else { "version.confirm_upgrade" };
    let confirm = issue(h, action, page, task);
    let queue = issue(h, "conversation.queue", PAGE, NEXT);
    let generate = issue(h, "conversation.generate", PAGE, NEXT);
    let open = issue(h, "version.open", PAGE, REQ);
    let preview = issue(h, "version.preview", PAGE, NEXT);
    let enable = issue(h, "version.enable", PAGE, NEXT);
    if case == "revoked" {
        h.execute(|s| s.revoke(&scope("version.enable", PAGE, NEXT))).unwrap();
    }
    confirm_handoff_experimental(
        h, &confirm, &queue, &generate, &open, &preview, &enable, APP, NEXT, receipt, t, head,
    )
}

fn status(sc: &Scenario) -> String {
    open_read_only(&sc.install.join("state.sqlite"))
        .query_row(
            "SELECT status FROM requests WHERE user=?1 AND app=?2 AND request=?3",
            params![USER, APP, NEXT],
            |row| row.get(0),
        )
        .unwrap()
}

pub(super) fn reopen_case(
    case: &str,
    sc: &Scenario,
    arts: &Artifacts,
    head: &HeadFiles,
    t: &TrustInput<'_>,
    draft: &(String, String, String),
    package: &[u8],
) {
    let db_path = sc.install.join("state.sqlite");
    let prior_log = publishes(&sc.head);
    assert_eq!(prior_log.len(), 4);
    let package_hash = hash(package);
    assert_eq!(status(sc), "chat_handoff");
    let accepted_log = sc.head.join("accepted.log");
    let decision = read_value(&sc.head.join("decision.json")).unwrap();
    let record = &decision["record"];
    let prior: Prior = serde_json::from_value(decision["prior"].clone()).unwrap();
    let raw = serde_json::to_vec(record).unwrap();
    let expected = ApprovalInspection {
        publication: if case == "absent" {
            ApprovalPublication::NotAccepted
        } else {
            ApprovalPublication::Accepted
        },
        version: 4,
        digest: hash(&raw),
        build: 3,
        package_digest: package_hash.clone(),
        operation: record["operation"].as_str().unwrap().into(),
    };
    let grant_path = sc.head.join("live-grant.json");
    match case {
        "mid_revoke" => fs::write(sc.head.join("revoke-during-confirm"), "synthetic").unwrap(),
        "old_token" => {
            let mut v = read_value(&grant_path).unwrap();
            v["digest"] = json!(hash(b"prior grant"));
            fs::write(&grant_path, v.to_string()).unwrap();
        }
        "corrupt_status" => {
            Connection::open(&db_path)
                .unwrap()
                .execute("UPDATE requests SET status='chat_claimed' WHERE request=?1", [NEXT])
                .unwrap();
        }
        "missing" => fs::remove_file(&accepted_log).unwrap(),
        "legacy" => {
            Connection::open(&db_path).unwrap().execute_batch("DROP TABLE experimental_handoffs").unwrap();
        }
        "candidate" => {
            Connection::open(&db_path)
                .unwrap()
                .execute("UPDATE candidates SET package=zeroblob(length(package)) WHERE request=?1", [NEXT])
                .unwrap();
        }
        "other_operation" => {
            let mut changed = record.clone();
            changed["operation"] = json!(hash(b"other operation"));
            Connection::open(&db_path)
                .unwrap()
                .execute(
                    "UPDATE experimental_handoffs SET approved=?1 WHERE request=?2",
                    params![serde_json::to_vec(&changed).unwrap(), NEXT],
                )
                .unwrap();
        }
        "unsettled" => fs::remove_file(sc.head.join("settled.json")).unwrap(),
        "conflict" => {
            let last = fs::read_to_string(&accepted_log).unwrap().lines().last().unwrap().to_owned();
            writeln!(fs::OpenOptions::new().append(true).open(&accepted_log).unwrap(), "{last}").unwrap();
        }
        "moved" => {
            fs::write(sc.head.join("head.json"), json!({"version":3,"digest":prior.1}).to_string()).unwrap()
        }
        "tampered" => {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute(
                "UPDATE experimental_handoffs SET prior_digest=zeroblob(32) WHERE request=?1",
                [NEXT],
            )
            .unwrap();
        }
        "expired" | "denied" => {
            let mut grant = read_value(&grant_path).unwrap();
            if case == "expired" {
                grant["expires"] = json!(1);
            } else {
                grant["active"] = json!(false);
            }
            fs::write(&grant_path, grant.to_string()).unwrap();
        }
        "deadline_missing" => {
            let mut current = read_value(&grant_path).unwrap();
            current.as_object_mut().unwrap().remove("expires");
            fs::write(&grant_path, current.to_string()).unwrap();
        }
        "missing_grant" => fs::remove_file(&grant_path).unwrap(),
        "rollback" => {
            Connection::open(&db_path).unwrap().execute_batch(
                "CREATE TRIGGER interrupt_receipt AFTER UPDATE OF status ON requests WHEN OLD.status='chat_handoff' BEGIN SELECT RAISE(ABORT,'interrupted receipt'); END;"
            ).unwrap();
        }
        _ => {}
    }
    let page = if case == "wrong_scope" { "wrong" } else { PAGE };
    let digest = if case == "bad_package" { &arts.hash2 } else { &package_hash };
    let before = (tree_hashes(&sc.install), tree_hashes(&sc.head));
    let accepted_before = fs::read(&accepted_log).ok();
    let pointer_before = head.pointer().unwrap();
    let modes = make_tree_readonly(&[sc.install.clone(), sc.head.clone()]);
    let inspect = || inspect_upgrade_readonly(&db_path, USER, DEVICE, page, APP, NEXT, digest, t, head);
    let first = inspect();
    assert_eq!(first, inspect());
    restore_tree_modes(&modes);
    assert_eq!(before, (tree_hashes(&sc.install), tree_hashes(&sc.head)));
    assert_eq!(publishes(&sc.head), prior_log);
    let unknown = matches!(
        case,
        "missing"
            | "conflict"
            | "moved"
            | "bad_package"
            | "wrong_scope"
            | "tampered"
            | "unsettled"
            | "legacy"
            | "other_operation"
            | "candidate"
            | "corrupt_status"
    );
    if unknown {
        assert!(first.is_err(), "{case}: {first:?}");
    } else {
        assert_eq!(first, Ok(expected.clone()), "{case}");
    }
    let mut host = open_host(&sc.install);
    assert!(inspect().is_err(), "inspection overtook writer");
    let mut review = expected.clone();
    if case == "bad_package" {
        review.package_digest = arts.hash2.clone();
    }
    if case == "stale_review" {
        review.operation = hash(b"other");
    }
    let result = if case == "crash" {
        drop(host);
        let out = run_child("receipt_interrupt", &sc.envs());
        assert_eq!(out.status.code(), Some(86), "{}", output_text(&out));
        assert_eq!(status(sc), "chat_claimed");
        host = open_host(&sc.install);
        println!("RECEIPT_CHILD interrupted_after_commit=true code=86");
        Ok(())
    } else {
        confirm(&mut host, case, &review, t, head)
    };
    let successful = matches!(case, "accepted" | "late" | "crash" | "publish_exit");
    if !successful {
        let reason = result.unwrap_err();
        let cause = match case {
            "absent" | "stale_review" => "accepted upgrade receipt required",
            "unsettled" | "missing_grant" => "receipt material missing",
            "missing" => "missing history",
            "conflict" => "history discontinuity",
            "moved" => "history does not settle pointer",
            "bad_package" => "invalid staged approval",
            "wrong_scope" | "wrong_page" => "view scope mismatch",
            "tampered" => "receipt mismatch",
            "expired" | "deadline_missing" => "approval expired",
            "denied" | "old_token" => "grant denied",
            "revoked" | "wrong_action" => "stale or denied",
            "wrong_task" => "request scope mismatch",
            "rollback" => "interrupted receipt",
            "candidate" => "bad magic",
            "other_operation" => "operation mismatch",
            "legacy" => "activation evidence unavailable",
            "mid_revoke" => "withdrawn before commit",
            "corrupt_status" => "request mismatch",
            other => panic!("unclassified negative {other}"),
        };
        assert!(reason.contains(cause), "{case}: {reason}");
        assert_eq!(status(sc), if case == "corrupt_status" { "chat_claimed" } else { "chat_handoff" });
        assert_eq!(publishes(&sc.head), prior_log);
        assert_eq!(fs::read(&accepted_log).ok(), accepted_before);
        assert_eq!(head.pointer().unwrap(), pointer_before);
        assert_eq!(snapshot(&sc.install).current_package, arts.v2);
        assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
        drop(host);
        let mut fresh = open_host(&sc.install);
        if case != "legacy" {
            let ack: i64 = open_read_only(&db_path)
                .query_row("SELECT acknowledged FROM experimental_handoffs WHERE request=?1", [NEXT], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(ack, 0);
        }
        if case == "corrupt_status" {
            let e = issue(&mut fresh, "version.enable", PAGE, NEXT);
            assert!(
                fresh
                    .prepare_experimental(&e, APP, NEXT, &package_hash, t, head)
                    .unwrap_err()
                    .contains("receipt mismatch")
            );
            fresh.recover().unwrap();
        }
        let r = issue(&mut fresh, "draft.read", PAGE, REQ);
        assert_eq!(fresh.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap(), *draft);
        let phase = match first {
            Ok(v) => format!("{:?}", v.publication),
            Err(e) => format!("unknown({e})"),
        };
        println!("RECEIPT_BLOCK {case} readonly={phase} blocked={reason} old=2 draft=preserved");
        return;
    }
    result.unwrap();
    assert_eq!(status(sc), "chat_claimed");
    assert_eq!(head.pointer().unwrap(), pointer_before);
    assert_eq!(fs::read(&accepted_log).ok(), accepted_before);
    assert_eq!(publishes(&sc.head), prior_log);
    assert_eq!(snapshot(&sc.install).current_package, arts.v2);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(2));
    drop(host);
    assert!(inspect().is_err());
    let mut host = open_host(&sc.install);
    assert!(confirm(&mut host, "duplicate", &expected, t, head).is_err());
    assert_eq!(publishes(&sc.head), prior_log);
    drop(host);
    let mut host = open_host(&sc.install);
    let old = issue(&mut host, "draft.write", PAGE, REQ);
    assert_eq!(status(sc), "chat_claimed");
    let ack: i64 = open_read_only(&db_path)
        .query_row("SELECT acknowledged FROM experimental_handoffs WHERE request=?1", [NEXT], |r| r.get(0))
        .unwrap();
    assert_eq!(ack, 1);
    let pv = issue(&mut host, "version.preview", PAGE, NEXT);
    let e = issue(&mut host, "version.enable", PAGE, NEXT);
    host.preview_experimental(&pv, APP, NEXT, package, &package_hash, t, head).unwrap();
    host.prepare_experimental(&e, APP, NEXT, &package_hash, t, head).unwrap();
    assert!(host.activate_experimental(&e, APP, NEXT, &package_hash, t, head).unwrap());
    assert!(!host.activate_experimental(&e, APP, NEXT, &package_hash, t, head).unwrap());
    assert!(host.execute(|s| s.rename_draft(&old, APP, "late callback")).is_err());
    drop(host);
    let mut fresh = open_host(&sc.install);
    if case == "late" {
        let old_pointer = head.pointer().unwrap();
        let call_log = publishes(&sc.head);
        assert!(confirm(&mut fresh, "late", &expected, t, head).is_err());
        assert_eq!(head.pointer().unwrap(), old_pointer);
        assert_eq!(publishes(&sc.head), call_log);
        fresh.recover().unwrap();
        println!("RECEIPT_LATE_DENIED after_activation=true");
    }
    let opened = issue(&mut fresh, "version.open", PAGE, NEXT);
    assert_eq!(fresh.reopen_experimental(&opened, APP, &package_hash, t, head).unwrap().unwrap(), package);
    let r = issue(&mut fresh, "draft.read", PAGE, NEXT);
    assert_eq!(fresh.execute(|s| s.open_draft(&r, APP)).unwrap().unwrap(), *draft);
    let published = publishes(&sc.head);
    assert_eq!(published.len(), 6);
    assert!(published.starts_with(&prior_log));
    assert_eq!(published[4]["phase"], "activation_pending");
    assert_eq!(published[5]["phase"], "confirmed");
    let db = open_read_only(&db_path);
    let count: i64 = db
        .query_row("SELECT count(*) FROM experimental_activations WHERE request=?1", [NEXT], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(trust_floor(&sc.install, &arts.root), Some(3));
    println!(
        "RECEIPT_OK {case} approved={} confirmation=1 activations=1 no_republish=true old_write=denied draft=preserved",
        expected.digest
    );
}

pub(crate) fn interrupt_after_ack() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let candidate = fs::read(ctx.job.join("public/v3.nshpkg")).unwrap();
    let inspection = inspect_upgrade_readonly(
        &ctx.install.join("state.sqlite"),
        USER,
        DEVICE,
        PAGE,
        APP,
        NEXT,
        &hash(&candidate),
        &t,
        &ctx.head,
    )
    .unwrap();
    let mut host = open_host(&ctx.install);
    confirm(&mut host, "crash", &inspection, &t, &ctx.head).unwrap();
    std::process::exit(86);
}

pub(crate) fn exit_after_cas() {
    let ctx = child_ctx();
    let td = ctx.install.join("trust");
    let t = ctx_trust(&ctx, &td);
    let bytes = fs::read(ctx.job.join("public/v3.nshpkg")).unwrap();
    let mut host = open_host(&ctx.install);
    let q = issue(&mut host, "conversation.queue", PAGE, NEXT);
    let g = issue(&mut host, "conversation.generate", PAGE, NEXT);
    let o = issue(&mut host, "version.open", PAGE, REQ);
    let p = issue(&mut host, "version.preview", PAGE, NEXT);
    let e = issue(&mut host, "version.enable", PAGE, NEXT);
    let result = handoff_experimental(
        &mut host,
        &q,
        &g,
        &o,
        &p,
        &e,
        APP,
        NEXT,
        &successor(&ctx.arts),
        &bytes,
        &hash(&bytes),
        &t,
        &ctx.head,
    );
    assert!(result.unwrap_err().contains("unknown"));
    std::process::exit(85);
}
