use std::io::Write;
use std::process::{Command, Stdio};
use serde_json::json;

fn check(exporter: Option<&str>, interface: Option<u32>, package: Option<&str>) -> String {
    let request = json!({
        "allowed": true,
        "scope": {"user":"u", "device":"d", "page":"album", "action":"export.write", "task":"t", "resource":"private-album"},
        "snapshot": {"task_id":"t", "owner_id":"u", "executing_device":"d", "term":1, "revision":1, "view_id":"v", "status":"running", "cover":1, "count":2, "confirmed":true, "receipt":null},
        "intent":null, "expected_term":1, "expected_revision":1, "expected_view":"v", "copy":null,
        "exporter":exporter, "exporter_version":interface, "exporter_package_version":package
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_pawko-album-gate"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    writeln!(child.stdin.take().unwrap(), "{}", request).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap().trim().into()
}
#[test]
fn binding_must_match_trusted_declaration() {
    assert_eq!(check(Some("画册"),Some(1),Some("1.0.0")),"apply");
    assert_eq!(check(Some("紧凑"),Some(1),Some("1.0.0")),"apply");
    for (name,interface,package) in [(None,Some(1),Some("1.0.0")),(Some("画册"),None,Some("1.0.0")),(Some("画册"),Some(2),Some("1.0.0")),(Some("画册"),Some(1),Some("2.0.0")),(Some("未知"),Some(1),Some("1.0.0"))] {
        assert_eq!(check(name,interface,package),"deny");
    }
}
