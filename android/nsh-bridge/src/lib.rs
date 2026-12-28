use pawko_album::{authorize_write, decide, Decision, Intent, Snapshot};
use pawko_album::policy::{Policy, Scope};
use serde_json::Value;
#[path = "../../../build/shared-fb44f49/shared/task-ui/intent.rs"]
mod task_intent;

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
    if action == "export.write" {
        let (Some(name),Some(package_version),Some(version)) =
            (field(v,"exporter"),field(v,"exporter_package_version"),v.get("exporter_version").and_then(Value::as_u64).and_then(|n|u32::try_from(n).ok())) else { return 0 };
        if !pawko_album::services::album_exporter(name).is_some_and(|binding| binding.package==name && binding.package_version==package_version && binding.interface_version==version) { return 0; }
    }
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
    if data.is_null() || len > 1_000_000 { return 0; }
    let bytes = std::slice::from_raw_parts(data, len);
    let Ok(v):Result<Value,_> = serde_json::from_slice(bytes) else { return 0 };
    match op {
        5 => guarded_decision(&v),
        6 => i64::from(v.get("state").is_some_and(task_intent::valid)),
        7 | 8 => i64::from(v.get("request").zip(v.get("state")).is_some_and(|(request,state)| task_intent::valid(state) && task_intent::selected(request,state,op==8).is_some())),
        _ => 0,
    }
}
