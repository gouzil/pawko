use pawko_album::{authorize_write, decide, Decision, Intent, Snapshot};
use pawko_album::policy::{Policy, Scope};
use serde_json::Value;

fn field<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.get(name)?.as_str().filter(|s| !s.is_empty() && !s.contains('\0'))
}
// Engine retains its lock through this check and the following side effect.
fn guarded_decision(v: &Value) -> i64 {
    let (Some(user), Some(device), Some(view), Some(expected_view), Some(task), Some(action)) =
        (field(v, "user"), field(v, "device"), field(v, "view"), field(v, "expected_view"), field(v, "task"), field(v, "action")) else { return 0 };
    let (Some(term), Some(job_term), Some(revision), Some(job_revision)) =
        (v.get("term").and_then(Value::as_u64), v.get("job_term").and_then(Value::as_u64),
         v.get("revision").and_then(Value::as_u64), v.get("job_revision").and_then(Value::as_u64)) else { return 0 };
    if v.get("allowed").and_then(Value::as_bool) != Some(true) || view != expected_view || term == 0 || term != job_term || revision != job_revision { return 0; }
    let Some(snapshot) = v.get("snapshot").cloned().and_then(|x| serde_json::from_value::<Snapshot>(x).ok()) else { return 0 };
    if snapshot.owner_id != user || snapshot.executing_device != device || snapshot.task_id != task || snapshot.term != term || snapshot.revision != revision || snapshot.view_id != view { return 0; }
    let resource = match action {
        "export.copy" => return 0, // Await the shared picker-session and resource fix.
        "cover.select" | "export.confirm" | "export.write" => "private-album",
        _ => return 0,
    };
    let scope = Scope { user: user.into(), device: device.into(), page: "album".into(), action: action.into(), task: task.into(), resource: resource.into() };
    let mut policy = Policy::default();
    if !policy.grant(scope.clone()) { return 0; }
    match action {
        "export.write" | "export.copy" => match authorize_write(&policy, &scope, &snapshot).and_then(|a| a.recheck(&policy, &snapshot)) { Ok(()) => 1, Err(_) => 0 },
        _ => {
            let intent = match action {
                "cover.select" => match v.get("cover").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()) {
                    Some(cover) => Intent::SelectCover { task_id: task.into(), expected_term: term, expected_revision: revision, view_id: expected_view.into(), cover },
                    None => return 0,
                },
                "export.confirm" => Intent::ConfirmExport { task_id: task.into(), expected_term: term, expected_revision: revision, view_id: expected_view.into() },
                _ => return 0,
            };
            match decide(&policy, &scope, &snapshot, &intent) {
                Ok(Decision::Apply(authorized)) if authorized.recheck(&policy, &snapshot).is_ok() => 1,
                Ok(Decision::AlreadyAccepted | Decision::AlreadyComplete(_)) => 2,
                _ => 0,
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn pawko_android_album_invoke(op: i32, data: *const u8, len: usize) -> i64 {
    if op != 5 || data.is_null() || len > 1_000_000 { return 0; }
    let bytes = std::slice::from_raw_parts(data, len);
    match serde_json::from_slice(bytes) { Ok(v) => guarded_decision(&v), Err(_) => 0 }
}
