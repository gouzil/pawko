//! Fresh independent signing round for the fixed, public N08 Equal-weight sources.
//! Ephemeral test root and release key stay in this process; no old root is reused.
use nsh_package::{App, Contents, HostProfile, SecretKey, TrustStore, build, certify};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("expected source directory and new output directory".into());
    }
    let src = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let source_hashes = [
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
        "f09fdc26a6e41733080bf7f767354f0e7ecfb4a7f92ae54aefed7d46a81100f5",
    ];
    let caps_raw = fs::read(src.join("capabilities.json"))?;
    assert_eq!(
        hash(&caps_raw),
        "03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc"
    );
    let caps: serde_json::Value = serde_json::from_slice(&caps_raw)?;
    let root = SecretKey::generate()?;
    let key = SecretKey::generate()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let identities: [(&str, &str); 2] = [
        ("Synthetic N08", "1"),
        ("Synthetic N08 model revision", "2"),
    ];
    let cert1 = certify(
        &root,
        &key.public(),
        &[
            "com.example.n07.healthy".into(),
            "com.example.n08.bootstrap".into(),
        ],
        now - 60,
        now + 86400,
    );
    let cert2 = certify(
        &root,
        &key.public(),
        &["com.example.n07.healthy".into()],
        now - 60,
        now + 86400,
    );
    let mut trust = TrustStore::new();
    trust.add_root(root.public());
    let mut packages = Vec::new();
    for i in 1..=2 {
        let source = fs::read(src.join(format!("bundle-{i}.js")))?;
        assert_eq!(hash(&source), source_hashes[i - 1]);
        let (name, version) = identities[i - 1];
        let content = Contents::new(
            App {
                id: "com.example.n07.healthy".into(),
                name: name.into(),
                version: version.into(),
                build: i as u64,
            },
            String::from_utf8(source.clone())?,
        )
        .capabilities(caps.clone());
        let cert = if i == 1 { &cert1 } else { &cert2 };
        let package = build(&content, &key, cert)?;
        let verified = trust.verify(&package, "")?;
        HostProfile::new("0.11.1").check(&verified.requirements)?;
        assert_eq!(verified.source.as_bytes(), source.as_slice());
        assert_eq!(verified.capabilities, Some(caps.clone()));
        packages.push((package, source, cert));
    }
    fs::create_dir(out)?;
    fs::write(out.join("root.pub"), root.public().to_base64())?;
    fs::write(out.join("capabilities.json"), &caps_raw)?;
    for (index, (package, source, _)) in packages.iter().enumerate() {
        fs::write(out.join(format!("v{}.nshpkg", index + 1)), package)?;
        fs::write(out.join(format!("verified-{}.js", index + 1)), source)?;
    }
    let summary = json!({
        "app_id": "com.example.n07.healthy",
        "not_before_unix": now - 60,
        "not_after_unix": now + 86400,
        "root_sha256": hash(root.public().to_base64().as_bytes()),
        "package1_sha256": hash(&packages[0].0),
        "package2_sha256": hash(&packages[1].0),
        "source1_sha256": source_hashes[0],
        "source2_sha256": source_hashes[1],
        "round": "fresh independent Equal-weight signing round; fixed public sources; ephemeral root and key; old expired root not reused",
        "secret_keys": "ephemeral in signer process only",
    });
    fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    for entry in fs::read_dir(out)? {
        fs::set_permissions(entry?.path(), fs::Permissions::from_mode(0o444))?;
    }
    fs::set_permissions(out, fs::Permissions::from_mode(0o555))?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
