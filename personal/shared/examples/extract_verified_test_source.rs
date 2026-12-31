//! Test-only extraction; this does not authorize or configure an NSH view.
use nsh_package::{HostProfile, PublicKey, TrustStore};
use serde_json::json;
use std::{env, fs, io::{self, Write}};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 4 { return Err("expected package, public root, build".into()); }
    let bytes=fs::read(&args[1])?;
    let root=PublicKey::from_base64(fs::read_to_string(&args[2])?.trim())?;
    let mut trust=TrustStore::new();trust.add_root(root);
    let approved=Some(json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}));
    let package=pawko_personal_trust::verify(&trust,&bytes,"","com.example.pawko.planexperiment",&HostProfile::new("0.11.1"),&approved)?;
    if package.app.build!=args[3].parse::<u64>()? { return Err("unexpected build".into()); }
    io::stdout().write_all(package.source.as_bytes())?;
    Ok(())
}
