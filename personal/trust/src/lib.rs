//! Verification boundary using NSH's official trust store. Hosts must keep the
//! store durable, protect it against deletion and serialize verify/accept/load.
use nsh_package::{HostProfile, TrustStore, VerifiedPackage};
use serde_json::Value;

/// The host must derive this from a protected, durable installation record,
/// not from the presence of files in the directory being checked.
pub enum StoreAccess { AuthorizedFirstInitialization, Existing }

/// Open a store without silently replacing a missing or inconsistent record.
/// An existing store is usable only when both official state copies agree;
/// missing data requires a separately authenticated recovery procedure.
/// The host must protect the installation record and serialize all store use.
pub fn open_store(path: &std::path::Path, access: StoreAccess) -> Result<TrustStore, String> {
    match access {
        StoreAccess::AuthorizedFirstInitialization => {
            if path.exists() && std::fs::read_dir(path).map_err(|e| e.to_string())?.next().is_some() {
                return Err("initialization requires an empty directory".into());
            }
        }
        StoreAccess::Existing => {
            let state = std::fs::read(path.join("nsh-trust.json")).map_err(|_| "trust state missing")?;
            let backup = std::fs::read(path.join("nsh-trust.json.bak")).map_err(|_| "trust backup missing")?;
            if state != backup { return Err("trust copies disagree".into()); }
        }
    }
    TrustStore::open(path).map_err(|e| e.to_string())
}

/// Checks a candidate, including an exact match against host-approved capabilities.
/// Pass the same trusted host profile and approval used when the view is configured.
/// This does not load the code or establish OS or view permissions.
pub fn verify(
    trust: &TrustStore,
    bytes: &[u8],
    bytecode_version: &str,
    app_id: &str,
    host: &HostProfile,
    approved: &Option<Value>,
) -> Result<VerifiedPackage, String> {
    let package = trust
        .verify(bytes, bytecode_version)
        .map_err(|e| e.to_string())?;
    // NSH verifies the signing time; this host also requires a currently valid certificate.
    use base64::Engine;
    let header_len = u32::from_le_bytes(
        bytes
            .get(8..12)
            .ok_or("package header missing")?
            .try_into()
            .map_err(|_| "package header missing")?,
    ) as usize;
    let end = 12usize
        .checked_add(header_len)
        .ok_or("package header overflow")?;
    let header: Value = serde_json::from_slice(bytes.get(12..end).ok_or("package header missing")?)
        .map_err(|_| "invalid package header")?;
    let body = header["certificate"]["body"]
        .as_str()
        .ok_or("certificate body missing")?;
    let body = base64::engine::general_purpose::STANDARD
        .decode(body)
        .map_err(|_| "invalid certificate body")?;
    let body: Value = serde_json::from_slice(&body).map_err(|_| "invalid certificate body")?;
    let not_before = body["notBefore"]
        .as_u64()
        .ok_or("certificate start missing")?;
    let not_after = body["notAfter"]
        .as_u64()
        .ok_or("certificate expiry missing")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock unavailable")?
        .as_secs();
    if now < not_before || now > not_after {
        return Err("certificate not currently valid".into());
    }
    if package.app.id != app_id || package.extension.is_some() {
        return Err("unexpected app or extension".into());
    }
    host.check(&package.requirements)
        .map_err(|e| e.to_string())?;
    if &package.capabilities != approved {
        return Err("capability approval mismatch".into());
    }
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
    fn rejects_expired_certificate_even_when_official_signature_verifies() {
        let root = SecretKey::generate().unwrap();
        let key = SecretKey::generate().unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let end = now + 2;
        let cert = certify(
            &root,
            &key.public(),
            &["com.example.expiry".into()],
            now - 60,
            end,
        );
        let bytes = build(
            &Contents::new(
                App {
                    id: "com.example.expiry".into(),
                    name: "Test".into(),
                    version: "1".into(),
                    build: 1,
                },
                "fixed",
            ),
            &key,
            &cert,
        )
        .unwrap();
        let mut trust = TrustStore::new();
        trust.add_root(root.public());
        let host = HostProfile::new("0.11.1");
        assert!(verify(&trust, &bytes, "", "com.example.expiry", &host, &None).is_ok());
        while SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
            <= end
        {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(trust.verify(&bytes, "").is_ok());
        assert_eq!(
            verify(&trust, &bytes, "", "com.example.expiry", &host, &None).unwrap_err(),
            "certificate not currently valid"
        );
        assert_eq!(
            accept(&mut trust, &bytes, "", "com.example.expiry", &host, &None).unwrap_err(),
            "certificate not currently valid"
        );
        assert_eq!(trust.accepted_build("com.example.expiry"), None);
    }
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
        let mut trust = open_store(&dir, StoreAccess::AuthorizedFirstInitialization).unwrap();
        trust.add_root(root.public());
        let host = HostProfile::new("0.11.1");
        assert!(verify(&trust, &old, "", "com.example.test", &host, &None).is_ok());
        assert!(verify(&trust, &old, "", "wrong.id", &host, &None).is_err());
        assert!(verify(&trust, &old, "", "com.example.test", &HostProfile::new("0.10.0"), &None).is_err());
        assert!(verify(&trust, &old, "", "com.example.test", &host, &Some(serde_json::json!({}))).is_err());
        accept(&mut trust, &new, "", "com.example.test", &host, &None).unwrap();
        drop(trust);
        let mut trust = open_store(&dir, StoreAccess::Existing).unwrap();
        trust.add_root(root.public());
        assert!(verify(&trust, &old, "", "com.example.test", &host, &None).is_err());
        let mut tampered = new.clone(); let last = tampered.len() - 1; tampered[last] ^= 1;
        assert!(verify(&trust, &tampered, "", "com.example.test", &host, &None).is_err());
        trust.update_revocations(revoke(&root, 1, &[key.public().id()], &[])).unwrap();
        drop(trust);
        let mut trust = open_store(&dir, StoreAccess::Existing).unwrap();
        trust.add_root(root.public());
        assert!(verify(&trust, &new, "", "com.example.test", &host, &None).is_err());
        std::fs::remove_file(dir.join("nsh-trust.json")).unwrap();
        assert!(open_store(&dir, StoreAccess::Existing).is_err());
        assert!(open_store(&dir, StoreAccess::AuthorizedFirstInitialization).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(open_store(&dir, StoreAccess::Existing).is_err());
    }
}
