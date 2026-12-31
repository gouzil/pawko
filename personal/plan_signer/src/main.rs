//! Synthetic test signer. Keys remain in process memory.
use nsh_package::{App, Contents, HostProfile, SecretKey, TrustStore, build, certify};
use std::{env, fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() < 2 || args.len() > 3 { return Err("expected: build-dir [second-build-dir] new-output-dir".into()); }
    let output = args.last().unwrap();
    let root = SecretKey::generate()?;
    let release = SecretKey::generate()?;
    let id = "com.example.pawko.planexperiment";
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let cert = certify(&root, &release.public(), &[id.into()], now-60, now+3600);
    let mut trust = TrustStore::new(); trust.add_root(root.public());
    let mut results = Vec::new();
    for (index, input) in args[..args.len()-1].iter().enumerate() {
        let app: serde_json::Value = serde_json::from_slice(&fs::read(input.join("app.json"))?)?;
        if app["id"].as_str() != Some(id) { return Err("unexpected app identity".into()); }
        let source = fs::read_to_string(input.join("bundle.js"))?;
        let caps = serde_json::from_slice(&fs::read(input.join("capabilities.json"))?)?;
        let contents = Contents::new(App { id:id.into(), name:"Synthetic plan test".into(), version:"1.0.0".into(), build:index as u64+1 }, source.clone()).capabilities(caps);
        let bytes = build(&contents, &release, &cert)?;
        let verified = trust.verify(&bytes, "")?;
        HostProfile::new("0.11.1").check(&verified.requirements)?;
        if verified.source != source { return Err("source mismatch".into()); }
        println!("build {} verified package identity={}", index+1, verified.sha256);
        results.push((bytes, verified.source));
    }
    fs::create_dir(output)?;
    fs::write(output.join("root.pub"), root.public().to_base64())?;
    for (index,(bytes,source)) in results.iter().enumerate() {
        fs::write(output.join(format!("plan-{}.nshpkg",index+1)), bytes)?;
        fs::write(output.join(format!("verified-{}.js",index+1)),source)?;
    }
    Ok(())
}
