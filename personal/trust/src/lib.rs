//! Verification boundary using NSH's official trust store. Hosts must keep the
//! store durable, protect it against deletion and serialize verify/accept/load.
use nsh_package::{HostProfile, TrustStore, VerifiedPackage};
use serde_json::Value;

/// Checks a candidate, including an exact match against host-approved capabilities.
/// Pass the same trusted host profile and approval used when the view is configured.
/// This does not load the code or establish OS or view permissions.
pub fn verify(
    trust: &TrustStore, bytes: &[u8], bytecode_version: &str, app_id: &str,
    host: &HostProfile, approved: &Option<Value>,
) -> Result<VerifiedPackage, String> {
    let package = trust.verify(bytes, bytecode_version).map_err(|e| e.to_string())?;
    if package.app.id != app_id || package.extension.is_some() {
        return Err("unexpected app or extension".into());
    }
    host.check(&package.requirements).map_err(|e| e.to_string())?;
    if &package.capabilities != approved { return Err("capability approval mismatch".into()); }
    Ok(package)
}

/// Reverify immediately before accepting a healthy version; old builds remain
/// rejected by the official store. The host must serialize this with revocation.
pub fn accept(
    trust: &mut TrustStore, bytes: &[u8], bytecode_version: &str, app_id: &str,
    host: &HostProfile, approved: &Option<Value>,
) -> Result<(), String> {
    let package = verify(trust, bytes, bytecode_version, app_id, host, approved)?;
    trust.accept(&package).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_package::{App, Contents, SecretKey, build, certify, revoke};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn verifies_and_preserves_monotonic_floor_and_revocation() {
        let root = SecretKey::generate().unwrap();
        let key = SecretKey::generate().unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let cert = certify(&root, &key.public(), &["com.example.test".into()], now - 60, now + 3600);
        let make = |number| build(&Contents::new(App { id:"com.example.test".into(), name:"Test".into(), version:"1.0.0".into(), build:number }, "fixed test"), &key, &cert).unwrap();
        let old = make(1);
        let new = make(2);
        let dir = std::env::temp_dir().join(format!("pawko-trust-test-{}-{}", std::process::id(), now));
        std::fs::create_dir(&dir).unwrap();
        let mut trust = TrustStore::open(&dir).unwrap();
        trust.add_root(root.public());
        let host = HostProfile::new("0.11.1");
        assert!(verify(&trust, &old, "", "com.example.test", &host, &None).is_ok());
        assert!(verify(&trust, &old, "", "wrong.id", &host, &None).is_err());
        assert!(verify(&trust, &old, "", "com.example.test", &HostProfile::new("0.10.0"), &None).is_err());
        assert!(verify(&trust, &old, "", "com.example.test", &host, &Some(serde_json::json!({}))).is_err());
        accept(&mut trust, &new, "", "com.example.test", &host, &None).unwrap();
        drop(trust);
        let mut trust = TrustStore::open(&dir).unwrap();
        trust.add_root(root.public());
        assert!(verify(&trust, &old, "", "com.example.test", &host, &None).is_err());
        let mut tampered = new.clone(); let last = tampered.len() - 1; tampered[last] ^= 1;
        assert!(verify(&trust, &tampered, "", "com.example.test", &host, &None).is_err());
        trust.update_revocations(revoke(&root, 1, &[key.public().id()], &[])).unwrap();
        drop(trust);
        let mut trust = TrustStore::open(&dir).unwrap();
        trust.add_root(root.public());
        assert!(verify(&trust, &new, "", "com.example.test", &host, &None).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
