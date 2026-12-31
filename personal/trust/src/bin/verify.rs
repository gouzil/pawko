//! Private host helper: input is JSON on stdin, never command-line secrets.
use std::io::Read;
use base64::{Engine, engine::general_purpose::STANDARD};
use nsh_package::{HostProfile, PublicKey, Revocations, TrustStore};
use serde_json::{Value, json};

fn run() -> Result<Value, String> {
    let mut input = String::new();
    std::io::stdin().take(32 * 1024 * 1024).read_to_string(&mut input).map_err(|e| e.to_string())?;
    let input: Value = serde_json::from_str(&input).map_err(|e| e.to_string())?;
    let field = |name: &str| input.get(name).and_then(Value::as_str).ok_or_else(|| format!("missing {name}"));
    let bytes = STANDARD.decode(field("package")?).map_err(|e| e.to_string())?;
    let mut trust = TrustStore::new();
    trust.add_root(PublicKey::from_base64(field("root")?).map_err(|e| e.to_string())?);
    if let Some(list) = input.get("revocations").and_then(Value::as_str) {
        trust.update_revocations(Revocations::from_json(list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    let approved = input.get("approved").cloned().filter(|v| !v.is_null());
    let package = pawko_personal_trust::verify(&trust, &bytes, "", field("app_id")?, &HostProfile::new(field("runtime")?), &approved)?;
    Ok(json!({"build":package.app.build,"identity":package.sha256}))
}
fn main() {
    match run() {
        Ok(result) => println!("{result}"),
        Err(err) => { eprintln!("{err}"); std::process::exit(1); }
    }
}
