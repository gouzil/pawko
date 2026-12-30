//! Re-sign verified travel source for the N06-only Android installation.
use nsh_package::{
    App, Contents, HostProfile, PublicKey, SecretKey, TrustStore, build, certify, revoke,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const APP: &str = "com.example.chat-split";
const RUNTIME: &str = "0.11.1";

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [source, target] = args.as_slice() else {
        return Err("expected verified input and new output directories".into());
    };
    let (source, target) = (Path::new(source), Path::new(target));
    let mut original = TrustStore::new();
    original.add_root(PublicKey::from_base64(
        fs::read_to_string(source.join("root.pub"))?.trim(),
    )?);
    let approved = serde_json::from_slice(&fs::read(source.join("capabilities.json"))?)?;
    let root = SecretKey::generate()?;
    let key = SecretKey::generate()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let cert = certify(&root, &key.public(), &[APP.into()], now - 60, now + 3600);
    let public = root.public();
    let root_text = public.to_base64();
    assert_ne!(
        root_text.trim(),
        fs::read_to_string(source.join("root.pub"))?.trim()
    );
    let mut verification = TrustStore::new();
    verification.add_root(public);
    fs::create_dir(target)?;
    fs::write(target.join("root.pub"), &root_text)?;
    let mut ids = Vec::new();
    for (name, version, min_runtime) in [
        ("v1", 1, "0.11.0"),
        ("v2", 2, RUNTIME),
        ("expanded", 2, RUNTIME),
    ] {
        let verified =
            original.verify(&fs::read(source.join(format!("v{version}.nshpkg")))?, "")?;
        assert_eq!(
            (verified.app.id.as_str(), verified.app.build),
            (APP, version)
        );
        assert_eq!(verified.capabilities.as_ref(), Some(&approved));
        let js = digest(verified.source.as_bytes());
        assert_eq!(
            js,
            fs::read_to_string(source.join(format!("source-{version}.sha256")))?.trim()
        );
        let mut caps = approved.clone();
        if name == "expanded" {
            caps["network"]["hosts"] = json!(["example.invalid"]);
        }
        let contents = Contents::new(
            App {
                id: APP.into(),
                name: "Synthetic N06".into(),
                version: version.to_string(),
                build: version,
            },
            verified.source,
        )
        .capabilities(caps.clone());
        if name == "v2" {
            let future = build(&contents.clone().min_runtime("0.11.2"), &key, &cert).unwrap_err();
            let why = future.to_string();
            assert!(why.contains("minimum runtime 0.11.2 is newer"), "{why}");
            println!("N06_OFFLINE_BUILD_DENIED error={why:?} candidate_exported=0");
        }
        let bytes = build(&contents.min_runtime(min_runtime), &key, &cert)?;
        let pkg = verification.verify(&bytes, "")?;
        HostProfile::new(RUNTIME).check(&pkg.requirements)?;
        assert_eq!(
            (pkg.app.build, pkg.capabilities),
            (version, Some(caps.clone()))
        );
        assert_eq!(digest(pkg.source.as_bytes()), js);
        assert_eq!(pkg.requirements.min_runtime.as_deref(), Some(min_runtime));
        println!(
            "N06_SIGNED name={name} build={version} source={js} file={} package_id={} min_runtime={min_runtime} caps={} root={} not_before={} not_after={}",
            digest(&bytes),
            pkg.sha256,
            digest(caps.to_string().as_bytes()),
            digest(root_text.as_bytes()),
            now - 60,
            now + 3600
        );
        ids.push(pkg.sha256);
        fs::write(target.join(format!("{name}.nshpkg")), bytes)?;
    }
    for (name, sequence, packages) in [
        ("next", 2, &ids[1..2]),
        ("current", 2, &ids[..1]),
        ("both", 3, &ids[..2]),
    ] {
        let list = revoke(&root, sequence, &[], packages).to_json();
        fs::write(target.join(format!("revoke-{name}.json")), &list)?;
        println!(
            "N06_SIGNED_REVOCATIONS case={name} sequence={sequence} ids={packages:?} sha256={}",
            digest(list.as_bytes())
        );
    }
    Ok(())
}
