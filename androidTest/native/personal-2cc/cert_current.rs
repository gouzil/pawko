use nsh_package::{HostProfile,PublicKey,TrustStore};
use serde_json::json;
use std::{env,fs,path::Path};
#[test]
fn official_signature_and_current_time_are_distinct() {
    let root=env::var("PAWKO_CERT_OLD").unwrap();let d=Path::new(&root);
    let key=PublicKey::from_base64(fs::read_to_string(d.join("root.pub")).unwrap().trim()).unwrap();
    let bytes=fs::read(d.join("plan-1.nshpkg")).unwrap();let mut trust=TrustStore::new();trust.add_root(key);
    let approved=Some(json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}));
    let package=trust.verify(&bytes,"").expect("official signature must still verify");
    assert_eq!(package.app.id,"com.example.pawko.planexperiment");
    let profile=HostProfile::new("0.11.1");
    assert_eq!(pawko_personal_trust::verify(&trust,&bytes,"",&package.app.id,&profile,&approved).unwrap_err(),"certificate not currently valid");
    assert!(pawko_personal_trust::accept(&mut trust,&bytes,"",&package.app.id,&profile,&approved).is_err());
    assert_eq!(trust.accepted_build(&package.app.id),None);
    let root=env::var("PAWKO_CERT_CURRENT").unwrap();let d=Path::new(&root);
    let key=PublicKey::from_base64(fs::read_to_string(d.join("root.pub")).unwrap().trim()).unwrap();
    let mut trust=TrustStore::new();trust.add_root(key);
    for build in 1..=2 {
        let bytes=fs::read(d.join(format!("v{build}.nshpkg"))).unwrap();
        let package=pawko_personal_trust::verify(&trust,&bytes,"","com.example.chat-split",&profile,&approved).unwrap();
        assert_eq!(package.app.build,build);
        assert_eq!(package.source.as_bytes(),fs::read(d.join(format!("bundle-{build}.js"))).unwrap());
    }
    println!("EXPIRED_OFFICIAL_VALID_SHARED_DENIED_VALID_MODEL_ACCEPTED");
}
