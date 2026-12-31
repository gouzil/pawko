//! Retained-data removal of the selected split app inside the isolated APK.
use super::*;
use nsh_engine::{HostCall, HostChannel};
use nsh_package::PublicKey;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{cell::RefCell, fs, os::unix::fs::MetadataExt, path::Path};

#[path = "retained_adapter.rs"]
mod adapter;
use adapter::{ReinstallSelection, SelectedApp, perform};

const USER: &str = "synthetic";
const DEVICE: &str = "device";
const PROTECTED: bool = cfg!(feature = "retained-protected");
const BUILD: u64 = if PROTECTED { 2 } else { 1 };
const REPLY_LOSS: &str = env!("NSH_P09_REPLY_LOSS");
const PACKAGE_HASH: &str = if PROTECTED {
    offline::TWO_HASH
} else {
    EXPECTED_PACKAGE
};

#[derive(Default)]
pub(super) struct Pending {
    pub(super) armed: bool,
    call: Option<HostCall>,
}

pub(super) struct Controller {
    context: ComponentContext,
    preview: Mutex<Option<Ticket>>,
    cold: Option<ExclusiveHost>,
    parked: RefCell<Option<ParkedReply>>,
}

struct ParkedReply {
    action: String,
    caption: String,
    status_checked: bool,
}

impl Controller {
    pub(super) fn new(context: &ComponentContext) -> Self {
        Self {
            context: context.clone(),
            preview: Mutex::new(None),
            cold: None,
            parked: RefCell::new(None),
        }
    }
}

fn database(base: &Path) -> Connection {
    Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .unwrap()
}

fn data_version(sql: &Connection) -> i64 {
    sql.query_row("PRAGMA data_version", [], |r| r.get(0))
        .unwrap()
}

fn late_reply(ctl: &Controller, base: &Path) {
    let Some(reply) = ctl.parked.borrow_mut().take() else {
        return;
    };
    let sql = database(base);
    let version = data_version(&sql);
    let forwarded = REPLY_LOSS == "baseline" || !reply.status_checked;
    if forwarded {
        ctl.context.emit("caption", json!(reply.caption));
    }
    assert_eq!(data_version(&sql), version);
    log::warn!(
        "P09_REPLY_LATE action={} status_checked={} forwarded={} db_delta=0 run={RUN_ID}",
        reply.action,
        reply.status_checked,
        u8::from(forwarded)
    );
    record(base, "ret-late-reply");
}

fn table(sql: &Connection, name: &str) -> bool {
    sql.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |r| r.get(0),
    )
    .unwrap()
}

pub(super) fn has_receipt(base: &Path) -> bool {
    if !base.exists() {
        return false;
    }
    let sql = database(base);
    table(&sql, "app_removals")
        && sql
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM app_removals WHERE user=?1 AND app=?2)",
                [USER, APP],
                |r| r.get(0),
            )
            .unwrap()
}

fn registration_audit(base: &Path) {
    let sql =
        Connection::open_with_flags(base.join("state.sqlite"), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .unwrap();
    sql.execute_batch(
        "CREATE TABLE IF NOT EXISTS fixture_registration_ops(op TEXT NOT NULL);
        CREATE TRIGGER IF NOT EXISTS fixture_register AFTER INSERT ON current_versions
        WHEN NEW.user='synthetic' AND NEW.app='com.example.chat-split'
        BEGIN INSERT INTO fixture_registration_ops VALUES('insert'); END;
        CREATE TRIGGER IF NOT EXISTS fixture_unregister AFTER DELETE ON current_versions
        WHEN OLD.user='synthetic' AND OLD.app='com.example.chat-split'
        BEGIN INSERT INTO fixture_registration_ops VALUES('delete'); END;",
    )
    .unwrap();
}

fn snapshot(base: &Path) -> Value {
    let sql = database(base);
    let installed: Option<(u64, String, Vec<u8>)> = sql
        .query_row(
            "SELECT build,request,package FROM current_versions WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .unwrap();
    let registration = installed.map(|(build, request, bytes)| {
        assert_eq!(build, BUILD);
        assert_eq!(digest(&bytes), PACKAGE_HASH);
        json!({"build":build,"request":request,"package":PACKAGE_HASH})
    });
    let (title, source, inputs): (String, String, String) = sql
        .query_row(
            "SELECT title,source,inputs FROM drafts WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    let inputs: Value = serde_json::from_str(&inputs).unwrap();
    let count = |query: &str| -> i64 { sql.query_row(query, [], |r| r.get(0)).unwrap() };
    let mut accepted = sql.prepare(
        "SELECT build,request,identity FROM activations WHERE user=?1 AND app=?2 ORDER BY build",
    ).unwrap();
    let activations: Vec<(i64, String, String)> = accepted
        .query_map([USER, APP], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(activations.len() as u64, BUILD);
    let receipts = if table(&sql, "app_removals") {
        let mut rows = sql
            .prepare(
                "SELECT generation,build,request,identity,digest,restored FROM app_removals
            WHERE user=?1 AND app=?2 ORDER BY generation",
            )
            .unwrap();
        rows.query_map([USER, APP], |r| {
            Ok(json!({
                "id":r.get::<_, i64>(0)?, "build":r.get::<_, i64>(1)?,
                "request":r.get::<_, String>(2)?, "identity":r.get::<_, String>(3)?,
                "package":r.get::<_, String>(4)?, "restored":r.get::<_, bool>(5)?,
            }))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
    } else {
        Vec::new()
    };
    let protected_receipt: Option<String> = if table(&sql, "protected_app_removals") {
        sql.query_row(
            "SELECT head_digest FROM protected_app_removals WHERE user=?1 AND app=?2",
            [USER, APP],
            |r| r.get(0),
        )
        .optional()
        .unwrap()
    } else {
        None
    };
    let trust = open_store(&base.join("trust"), StoreAccess::Existing).unwrap();
    assert_eq!(trust.accepted_build(APP), Some(BUILD));
    #[cfg(feature = "retained-protected")]
    let head = first::retained_anchor(base, &PublicKey::from_base64(ROOT.trim()).unwrap());
    #[cfg(not(feature = "retained-protected"))]
    let head = Value::Null;
    json!({
        "registration": registration, "receipts": receipts, "activations": activations,
        "db_inode": fs::metadata(base.join("state.sqlite")).unwrap().ino(),
        "floor": BUILD, "head": head, "protected_receipt": protected_receipt,
        "starts": count("SELECT count(*) FROM startup_attempts"),
        "writes": count("SELECT count(*) FROM fixture_draft_writes"),
        "inserts": count("SELECT count(*) FROM fixture_registration_ops WHERE op='insert'"),
        "deletes": count("SELECT count(*) FROM fixture_registration_ops WHERE op='delete'"),
        "business_grants": count("SELECT count(*) FROM authority_grants WHERE action NOT LIKE 'app.%'"),
        "reinstall_grants": count("SELECT count(*) FROM authority_grants WHERE action='app.reinstall'"),
        "title": title, "source": source, "inputs": inputs,
    })
}

fn record(base: &Path, stage: &str) {
    log::warn!(
        "P09_RETAINED stage={stage} pid={} snapshot={} run={RUN_ID}",
        std::process::id(),
        snapshot(base)
    );
}

fn scope_for(action: &str) -> Scope {
    #[allow(unused_mut)]
    let mut scope = scope(action);
    #[cfg(feature = "retained-protected")]
    {
        scope.page = first::PAGE.into();
        scope.task = first::REQ.into();
    }
    scope
}

fn approval() -> Scope {
    #[allow(unused_mut)]
    let mut scope = scope_for("app.reinstall");
    #[cfg(not(feature = "retained-protected"))]
    {
        scope.task = "independent-reinstall".into();
    }
    scope
}

fn grant(host: &mut ExclusiveHost, scope: Scope) {
    host.execute(|s| s.grant(scope).map(|_| ())).unwrap();
}

fn management(
    ctl: &Controller,
    host: &mut ExclusiveHost,
    base: &Path,
    action: &str,
    channel: Option<HostChannel>,
) {
    if ctl
        .parked
        .borrow()
        .as_ref()
        .is_some_and(|reply| reply.action == action)
    {
        log::warn!("P09_REPLY_REPEAT action={action} dispatched=0 run={RUN_ID}");
        return;
    }
    if action == "ret-approve" {
        grant(host, approval());
        ctl.context.emit("caption", json!("本机已模拟批准原包重装"));
        record(base, action);
        return;
    }
    let method = match action {
        "ret-preview" => "pawko.app.uninstall.preview",
        "ret-cancel" => "pawko.app.uninstall.cancel",
        "ret-remove" => "pawko.app.uninstall",
        "ret-disable" => "pawko.app.disable",
        "ret-reinstall" | "ret-wrong" => "pawko.app.reinstall",
        "ret-status" => "pawko.app.status",
        _ => return,
    };
    grant(host, scope_for("app.status"));
    if action == "ret-preview" {
        grant(host, scope_for("app.uninstall"));
    } else if action == "ret-disable" {
        grant(host, scope_for("app.disable"));
    }
    let root = PublicKey::from_base64(ROOT.trim()).unwrap();
    let head = {
        #[cfg(feature = "retained-protected")]
        {
            Some(first::retained_head(base, &root))
        }
        #[cfg(not(feature = "retained-protected"))]
        {
            None
        }
    };
    let package = if PROTECTED || action == "ret-wrong" {
        offline::TWO
    } else {
        PACKAGE
    };
    let selection = SelectedApp {
        scope: scope_for("app.status"),
        package_digest: PACKAGE_HASH.into(),
        trust_dir: base.join("trust"),
        root,
        approved: approved(),
        runtime: "0.11.1".into(),
        head,
        reinstall: Some(ReinstallSelection {
            approval: approval(),
            signed_package: package.to_vec(),
        }),
        split_views: channel.map(|host| (APP.into(), host)).into_iter().collect(),
    };
    #[cfg(feature = "retained-preview")]
    if action == "ret-preview" {
        let pending: usize = selection
            .split_views
            .iter()
            .map(|(_, host)| host.calls_in_flight())
            .sum();
        log::warn!("P09_STOP_PREVIEW_CHANNEL pending={pending} run={RUN_ID}");
    }
    let read = (REPLY_LOSS != "off" && action == "ret-status").then(|| database(base));
    let version = read.as_ref().map(data_version);
    let result = perform(host, &selection, method, &ctl.preview);
    if let Some(sql) = &read {
        assert_eq!(Some(data_version(sql)), version);
        let receipt = result.as_ref().unwrap();
        if let Some(held) = ctl.parked.borrow_mut().as_mut() {
            held.status_checked = true;
        }
        log::warn!(
            "P09_REPLY_READ receipt={receipt} db_version={} writes=0 run={RUN_ID}",
            data_version(sql)
        );
    }
    let caption = match result {
        Ok(receipt) => {
            assert_eq!(receipt["build"], BUILD);
            assert_eq!(receipt["draft_retained"], true);
            assert_eq!(receipt["startup_failed"], false);
            assert_eq!(receipt["startup_unconfirmed"], false);
            let title = match action {
                "ret-preview" => "已核对卸载影响",
                "ret-cancel" => "已取消卸载",
                "ret-reinstall" => "已重新安装，打开须重新授权",
                _ if receipt["installed"] == false => "应用已卸载",
                _ if receipt["disabled"] == true => "应用已停用",
                _ => "应用已安装",
            };
            let registration = if receipt["installed"] == false {
                format!(
                    "已移除当前安装 · 卸载回执 {}",
                    receipt["uninstall_receipt"].as_str().unwrap()
                )
            } else {
                format!("保留已安装版本 {BUILD}")
            };
            let count = receipt["in_flight"].as_u64().unwrap();
            let pending = if action == "ret-preview"
                && option_env!("NSH_P09_STOP_PREVIEW") == Some("fixed")
            {
                if count > 0 {
                    format!(" · 受影响的在途分账操作 {count} 项，结果待核对")
                } else {
                    " · 当前没有待核对的在途分账操作".into()
                }
            } else if count > 0 {
                " · 在途结果待核对".into()
            } else {
                String::new()
            };
            let caption = format!("{title} · {registration} · 草稿和本地标题已保留{pending}");
            if REPLY_LOSS != "off" && matches!(action, "ret-remove" | "ret-reinstall") {
                assert!(
                    ctl.parked
                        .borrow_mut()
                        .replace(ParkedReply {
                            action: action.into(),
                            caption,
                            status_checked: false,
                        })
                        .is_none()
                );
                log::warn!(
                    "P09_REPLY_PARKED action={action} receipt={receipt} delivered=0 run={RUN_ID}"
                );
                record(base, action);
                return;
            }
            log::warn!("P09_RETAINED_RECEIPT action={action} receipt={receipt} run={RUN_ID}");
            caption
        }
        Err(error) => {
            log::warn!("P09_RETAINED_DENIED action={action} reason={error:?} run={RUN_ID}");
            "操作结果未确认，请核对应用状态".into()
        }
    };
    ctl.context.emit("caption", json!(caption));
    record(base, action);
}

pub(super) fn hold(state: &mut State, call: HostCall) {
    assert!(!call.is_post() && state.removal.call.is_none());
    state.removal.armed = false;
    state.removal.call = Some(call);
    log::warn!("P09_RETAINED_HELD dispatched=0 run={RUN_ID}");
}

fn deliver(state: &mut State, base: &Path) {
    let call = state.removal.call.take().unwrap();
    assert!(call.sender().is_closed());
    let data = serde_json::to_vec(call.data()).unwrap();
    let before = snapshot(base);
    let State {
        h,
        read,
        write,
        calc,
        ..
    } = state;
    let mut dispatch = || {
        page::dispatch_json(
            h,
            "pawko.split.update",
            false,
            read,
            write,
            calc,
            APP,
            "Synthetic",
            "test-only",
            &["adult1".into(), "adult2".into(), "child".into()],
            &data,
        )
        .map(|bytes| serde_json::from_slice::<Value>(&bytes).unwrap())
    };
    let reply = dispatch();
    let expected = "application disabled or permission retired";
    assert_eq!(reply.as_ref().unwrap_err(), expected);
    call.reply(reply);
    assert_eq!(snapshot(base), before);
    log::warn!("P09_RETAINED_INFLIGHT rejected=1 sender_closed=1 writes_delta=0 run={RUN_ID}");
    assert_eq!(dispatch().unwrap_err(), expected);
    assert_eq!(snapshot(base), before);
    log::warn!("P09_RETAINED_LATE rejected=1 writes_delta=0 run={RUN_ID}");
    state.outer.emit("caption", json!("在途和迟到回调均已拒绝"));
    record(base, "ret-deliver");
}

fn authorized(page: &mut MiniApp, base: &Path, mut host: ExclusiveHost) {
    let before = snapshot(base);
    assert_eq!(before["registration"]["build"], BUILD);
    assert_eq!(before["receipts"][0]["restored"], true);
    assert_eq!(before["business_grants"], 0);
    for action in [
        "version.open",
        "version.start",
        "version.status",
        "draft.read",
        "draft.write",
        "split.calculate",
    ] {
        grant(&mut host, scope_for(action));
    }
    record(base, "ret-authorize");
    let context = &page.retained.context;
    #[cfg(feature = "retained-protected")]
    let (bundle, state) = first::prepare_open(context, base, BUILD, host);
    #[cfg(not(feature = "retained-protected"))]
    let (bundle, state) = {
        let root = PublicKey::from_base64(ROOT.trim()).unwrap();
        let trust_dir = base.join("trust");
        let trust = TrustInput {
            directory: &trust_dir,
            root: &root,
            approved: &approved(),
            runtime: "0.11.1",
        };
        let start = host
            .execute(|s| s.authorize(scope_for("version.start")))
            .unwrap();
        let open = host
            .execute(|s| s.authorize(scope_for("version.open")))
            .unwrap();
        let attempt = format!("android-retained-{}", before["starts"]);
        let prepared = host
            .execute(|s| s.begin_start(&start, &open, APP, PACKAGE_HASH, &attempt, &trust))
            .unwrap();
        assert_eq!(prepared.package, PACKAGE);
        offline::prepare_mount(context, host, start, prepared, trust_dir, BUILD, "retained")
    };
    MiniApp::bind_split(&page.app.host(), &state);
    page._health = MiniApp::load_split(context, &page.app, bundle, &state);
    page.state = Some(state);
    #[cfg(feature = "protected-first")]
    {
        page.first_context = None;
    }
}

pub(super) fn control(page: &mut MiniApp, action: &str) -> bool {
    let base = storage_dir(&page.retained.context);
    if !action.starts_with("ret-") {
        return page.state.is_none() && has_receipt(&base);
    }
    if REPLY_LOSS != "off" && action == "ret-late-reply" {
        late_reply(&page.retained, &base);
        return true;
    }
    if let Some(state) = &page.state {
        let mut state = state.lock().unwrap();
        if state.build != BUILD || !state.healthy {
            return true;
        }
        registration_audit(&base);
        match action {
            "ret-arm" => {
                assert!(state.active && state.removal.call.is_none());
                state.removal.armed = true;
                state.outer.emit("caption", json!("等待在途更新"));
            }
            "ret-deliver" => deliver(&mut state, &base),
            "ret-remove" | "ret-disable" => {
                let was_active = state.active;
                let host = page.app.host();
                management(
                    &page.retained,
                    &mut state.h,
                    &base,
                    action,
                    Some(host.clone()),
                );
                let disabled = action == "ret-disable";
                if disabled {
                    let stopped: bool = database(&base)
                        .query_row(
                            "SELECT disabled FROM app_lifecycle WHERE user=?1 AND app=?2",
                            [USER, APP],
                            |r| r.get(0),
                        )
                        .unwrap();
                    assert!(stopped && !snapshot(&base)["registration"].is_null());
                }
                if disabled || snapshot(&base)["registration"].is_null() {
                    assert!(format!("{host:?}").contains("handlers: []"));
                    state.active = false;
                    drop(state);
                    if was_active {
                        page.app.load(Bundle::source(
                            r#"import { mount } from 'nsh'; import { element, insert, setup } from 'nsh:rt';
                             setup(null,null,null,null,'{"id":"com.example.retired-view","name":"Retired view","version":"1","build":1,"development":true}');
                             mount(() => { const text=element('text'); insert(text,'分账页已结束'); return text; });"#.to_owned(),
                        ));
                    }
                }
            }
            "ret-preview" => management(
                &page.retained,
                &mut state.h,
                &base,
                action,
                Some(page.app.host()),
            ),
            _ => management(&page.retained, &mut state.h, &base, action, None),
        }
    } else if has_receipt(&base) {
        let mut host = page.retained.cold.take().unwrap_or_else(|| {
            let mut host = ExclusiveHost::acquire(&base, USER, DEVICE).unwrap();
            host.recover().unwrap();
            record(&base, "cold");
            host
        });
        if action == "ret-authorize" && !snapshot(&base)["registration"].is_null() {
            authorized(page, &base, host);
        } else {
            management(&page.retained, &mut host, &base, action, None);
            page.retained.cold = Some(host);
        }
    }
    true
}
