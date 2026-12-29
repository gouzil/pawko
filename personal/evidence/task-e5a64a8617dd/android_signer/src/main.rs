use nsh_package::{App, Contents, HostProfile, SecretKey, TrustStore, build, certify};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("expected source directory and new output directory".into());
    }
    let src = Path::new(&args[0]);
    let out = Path::new(&args[1]);
    let expected = [
        "6e3143939d36bc4db6e895b3a6a092f035374989e04b049b98326f2d165c60a9",
        "4fa876df03de1dbad9339d0b8d89a4af953c54099270b6fecdb3f1f0c187c8cc",
    ];
    let caps_raw = fs::read(src.join("capabilities.json"))?;
    assert_eq!(
        hash(&caps_raw),
        "03b87662d9027ef59d25f6d8929e94f6b8d36d84989231b8e066d142553642cc"
    );
    let caps: Value = serde_json::from_slice(&caps_raw)?;
    let root = SecretKey::generate()?;
    let key = SecretKey::generate()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let cert = certify(
        &root,
        &key.public(),
        &["com.example.chat-split".into()],
        now - 60,
        now + 86400,
    );
    let mut trust = TrustStore::new();
    trust.add_root(root.public());
    let public = root.public().to_base64();
    let mut packages = Vec::new();
    for i in 1..=2 {
        let b = fs::read(src.join(format!("bundle-{i}.js")))?;
        assert_eq!(hash(&b), expected[i - 1]);
        let content = Contents::new(
            App {
                id: "com.example.chat-split".into(),
                name: "Synthetic split".into(),
                version: "1".into(),
                build: i as u64,
            },
            String::from_utf8(b.clone())?,
        )
        .capabilities(caps.clone());
        let p = build(&content, &key, &cert)?;
        let verified = trust.verify(&p, "")?;
        HostProfile::new("0.11.1").check(&verified.requirements)?;
        assert_eq!(verified.source.as_bytes(), b);
        assert_eq!(verified.capabilities, Some(caps.clone()));
        packages.push((p, b));
    }
    fs::create_dir(out)?;
    fs::write(out.join("root.pub"), &public)?;
    fs::write(out.join("capabilities.json"), caps_raw)?;
    for (i, (p, b)) in packages.iter().enumerate() {
        fs::write(out.join(format!("v{}.nshpkg", i + 1)), p)?;
        fs::write(out.join(format!("verified-{}.js", i + 1)), b)?;
    }
    let summary = json!({"app_id":"com.example.chat-split","not_before_unix":now-60,"not_after_unix":now+86400,"root_sha256":hash(public.as_bytes()),"package1_sha256":hash(&packages[0].0),"package2_sha256":hash(&packages[1].0),"source1_sha256":expected[0],"source2_sha256":expected[1],"fixture":"run3 model-produced structure translated to checked TSX; package has no personal draft; defaults 10/10/10 and 10/10/5","secret_keys":"ephemeral in signer process only"});
    fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(&summary)?,
    )?;
    for file in fs::read_dir(out)? {
        fs::set_permissions(file?.path(), fs::Permissions::from_mode(0o444))?;
    }
    fs::set_permissions(out, fs::Permissions::from_mode(0o555))?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
