//! Isolated test-only process for probing persisted official trust state.
use nsh_package::{HostProfile, PublicKey};
use pawko_personal_trust::{accept,open_store,verify,StoreAccess};
use std::{env,fs,path::Path};
fn run()->Result<(),String>{
    let a:Vec<_>=env::args().collect();
    if a.len()!=7 {return Err("mode trust-dir root package app-id capabilities-json".into());}
    let access=if a[1]=="init" {StoreAccess::AuthorizedFirstInitialization} else {StoreAccess::Existing};
    let mut store=open_store(Path::new(&a[2]),access)?;
    store.add_root(PublicKey::from_base64(fs::read_to_string(&a[3]).map_err(|e|e.to_string())?.trim()).map_err(|e|e.to_string())?);
    let bytes=fs::read(&a[4]).map_err(|e|e.to_string())?;
    let approved=serde_json::from_str(&a[6]).map_err(|e|format!("{e}"))?;
    let profile=HostProfile::new("0.11.1");
    let package=verify(&store,&bytes,"",&a[5],&profile,&approved)?;
    println!("{} {}",package.app.build,package.sha256);
    if a[1]=="init" || a[1]=="accept" {accept(&mut store,&bytes,"",&a[5],&profile,&approved)?;} else if a[1]!="verify" {return Err("invalid mode".into());}
    Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1)}}
