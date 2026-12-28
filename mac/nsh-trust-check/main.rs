use std::{env,fs,path::PathBuf};
use nsh_package::{HostProfile,PublicKey};
use pawko_personal_trust::{open_store,StoreAccess,verify,accept};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=env::args_os().skip(1);let source=PathBuf::from(args.next().ok_or("missing source")?);let store=PathBuf::from(args.next().ok_or("missing store")?);
    let root=PublicKey::from_base64(fs::read_to_string(source.join("root.pub"))?.trim())?;
    let one=fs::read(source.join("1.nshpkg"))?;let two=fs::read(source.join("2.nshpkg"))?;
    fs::create_dir(&store)?;let mut trust=open_store(&store,StoreAccess::AuthorizedFirstInitialization)?;trust.add_root(root.clone());
    let inspected=trust.verify(&one,"")?;println!("signed capabilities: {}",serde_json::to_string(&inspected.capabilities)?);
    let host=HostProfile::new("0.11.1");let approved=Some(serde_json::json!({"clipboard":false,"fs":{"read":[],"write":[]},"network":{"hosts":[],"http":[]},"openUrl":false,"picker":false,"process":{"env":[],"execute":[],"exit":false},"statusBar":false}));
    verify(&trust,&one,"","com.example.pawko.splitfixture",&host,&approved)?;
    assert!(verify(&trust,&one,"","wrong.id",&host,&approved).is_err());
    assert!(verify(&trust,&one,"","com.example.pawko.splitfixture",&host,&None).is_err());
    let mut altered=one.clone();let last=altered.len()-1;altered[last]^=1;
    assert!(verify(&trust,&altered,"","com.example.pawko.splitfixture",&host,&approved).is_err());
    accept(&mut trust,&one,"","com.example.pawko.splitfixture",&host,&approved)?;
    accept(&mut trust,&two,"","com.example.pawko.splitfixture",&host,&approved)?;
    drop(trust);let mut reopened=open_store(&store,StoreAccess::Existing)?;reopened.add_root(root);
    assert!(verify(&reopened,&two,"","com.example.pawko.splitfixture",&host,&approved).is_ok());
    assert!(verify(&reopened,&one,"","com.example.pawko.splitfixture",&host,&approved).is_err());drop(reopened);
    if env::var_os("PAWKO_TEST_KEEP_STORE").is_none() {
        fs::remove_file(store.join("nsh-trust.json"))?;assert!(open_store(&store,StoreAccess::Existing).is_err());
    }
    println!("shared trust: fixed raw packages verified, upgrade floor and missing record rejected");Ok(())
}
