use pawko_album::{decide, Decision, Intent, Snapshot};
use pawko_album::policy::{Policy, Scope};
use serde_json::Value;
use std::sync::Mutex;

struct Session { generation: u64, user: String, device: String, policy: Policy }
static SESSION: Mutex<(u64, Option<Session>)> = Mutex::new((0, None));

fn field<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.get(name)?.as_str().filter(|s| !s.is_empty() && !s.contains('\0'))
}
fn scope(v: &Value, session: &Session) -> Option<Scope> {
    Some(Scope { user: session.user.clone(), device: session.device.clone(), page: "album".into(),
        action: field(v, "action")?.into(), task: field(v, "task")?.into(), resource: field(v, "resource")?.into() })
}
fn invoke(op: i32, v: Value) -> i64 {
    let Ok(mut state) = SESSION.lock() else { return -1 };
    if op == 0 {
        let (Some(user), Some(device)) = (field(&v, "user"), field(&v, "device")) else { return -1 };
        let Some(generation) = state.0.checked_add(1).filter(|n| *n <= i64::MAX as u64) else { return -1 };
        state.0 = generation;
        state.1 = Some(Session { generation, user: user.into(), device: device.into(), policy: Policy::default() });
        return generation as i64;
    }
    let Some(session) = state.1.as_mut() else { return -1 };
    if v.get("generation").and_then(Value::as_u64) != Some(session.generation) { return -1; }
    if op == 1 { state.1 = None; return 1; }
    let Some(scope) = scope(&v, session) else { return -1 };
    match op {
        // These calls are only for the trusted native host, after consent and platform checks.
        2 if v.get("consent").and_then(Value::as_bool) == Some(true) && v.get("system").and_then(Value::as_bool) == Some(true) => session.policy.grant(scope) as i64,
        3 => { session.policy.revoke(&scope); 1 }
        4 => {
            let Some(snapshot) = v.get("snapshot").cloned().and_then(|x| serde_json::from_value::<Snapshot>(x).ok()) else { return -1 };
            let Some(intent) = v.get("intent").cloned().and_then(|x| serde_json::from_value::<Intent>(x).ok()) else { return -1 };
            match decide(&session.policy, &scope, &snapshot, &intent) {
                Ok(Decision::Apply(authorized)) if authorized.recheck(&session.policy, &snapshot).is_ok() => 1,
                Ok(Decision::AlreadyAccepted) => 2,
                Ok(Decision::AlreadyComplete(_)) => 3,
                _ => 0,
            }
        }
        _ => -1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn pawko_android_album_invoke(op: i32, data: *const u8, len: usize) -> i64 {
    if data.is_null() || len > 1_000_000 { return -1; }
    let bytes = std::slice::from_raw_parts(data, len);
    match serde_json::from_slice(bytes) { Ok(v) => invoke(op, v), Err(_) => -1 }
}
