use pawko_personal_shared::{exclusive::ExclusiveHost, page::dispatch_json, policy::Scope, Service};
use serde_json::{json, Value};

#[test]
fn bounded_dispatch_and_revocation() {
    let dir = std::env::temp_dir().join(format!("pawko-dispatch-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("authority.lock"), b"").unwrap();
    drop(Service::initialize(&dir.join("state.sqlite"), "test-user", "test-device").unwrap());
    let mut host = ExclusiveHost::acquire(&dir, "test-user", "test-device").unwrap();
    host.recover().unwrap();
    let scope = |action: &str| Scope { user: "test-user".into(), device: "test-device".into(), page: "test-view".into(), action: action.into(), task: "test-task".into(), resource: "test-app".into() };
    let mut issue = |action| host.execute(|s| { let p = scope(action); s.grant(p.clone())?; s.authorize(p) }).unwrap();
    let read = issue("draft.read"); let write = issue("draft.write"); let calc = issue("split.calculate");
    let ids = vec!["alice".into(), "bob".into(), "charlie".into()];
    let input = json!({"total":30000,"ids":ids,"weights":[5,10,10]}).to_string();
    let mut call = |method, post, data: &[u8]| dispatch_json(&mut host, method, post, &read, &write, &calc, "test-app", "test", "synthetic", &ids, data);
    let output: Value = serde_json::from_slice(&call("pawko.split.update", false, input.as_bytes()).unwrap()).unwrap();
    assert_eq!(output["amounts"], json!([6000,12000,12000]));
    assert_eq!(serde_json::from_slice::<Value>(&call("pawko.split.open", false, input.as_bytes()).unwrap()).unwrap()["inputs"], serde_json::from_str::<Value>(&input).unwrap());
    assert!(call("pawko.split.update", true, input.as_bytes()).is_err());
    assert!(call("other", false, input.as_bytes()).is_err());
    assert!(call("pawko.split.update", false, &vec![b' ';4097]).is_err());
    assert!(call("pawko.split.update", false, b"{").is_err());
    drop(call);
    host.execute(|s| s.revoke(&scope("draft.write"))).unwrap();
    let changed = json!({"total":30000,"ids":ids,"weights":[1,1,1]}).to_string();
    assert!(dispatch_json(&mut host, "pawko.split.update", false, &read, &write, &calc, "test-app", "test", "synthetic", &ids, changed.as_bytes()).is_err());
    host.recover().unwrap();
    let mut issue = |action| host.execute(|s| { let p = scope(action); s.grant(p.clone())?; s.authorize(p) }).unwrap();
    let read2 = issue("draft.read"); let write2 = issue("draft.write"); let calc2 = issue("split.calculate");
    let saved = dispatch_json(&mut host, "pawko.split.open", false, &read2, &write2, &calc2, "test-app", "test", "synthetic", &ids, input.as_bytes()).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&saved).unwrap()["inputs"], serde_json::from_str::<Value>(&input).unwrap());
    drop(host);
    std::fs::remove_dir_all(dir).unwrap();
}
