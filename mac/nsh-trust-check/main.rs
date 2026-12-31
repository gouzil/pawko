use std::{env,fs,path::PathBuf};
use nsh_package::{HostProfile,PublicKey};
use pawko_personal_trust::{open_store,StoreAccess,verify,accept};
fn main()->Result<(),Box<dyn std::error::Error>> {
    let mut args=env::args_os().skip(1);let source=PathBuf::from(args.next().ok_or("missing source")?);let store=PathBuf::from(args.next().ok_or("missing store")?);
    let (first,second,id)=match env::var("PAWKO_TRUST_TEST_KIND").as_deref(){
        Ok("plan")|Ok("host-plan")=>("plan-1.nshpkg","plan-2.nshpkg","com.example.pawko.planexperiment"),
        Ok("split")|Err(_)=>("1.nshpkg","2.nshpkg","com.example.pawko.splitfixture"),
        _=>return Err("unknown isolated fixture".into()),
    };
    let root=PublicKey::from_base64(fs::read_to_string(source.join("root.pub"))?.trim())?;
    let one=fs::read(source.join(first))?;let two=fs::read(source.join(second))?;
    fs::create_dir(&store)?;let mut trust=open_store(&store,StoreAccess::AuthorizedFirstInitialization)?;trust.add_root(root.clone());
    let inspected=trust.verify(&one,"")?;println!("signed capabilities: {}",serde_json::to_string(&inspected.capabilities)?);
    let host=HostProfile::new("0.11.1");let mut approved=Some(serde_json::json!({"clipboard":false,"fs":{"read":[],"write":[]},"network":{"hosts":[],"http":[]},"openUrl":false,"picker":false,"process":{"env":[],"execute":[],"exit":false},"statusBar":false}));
    if env::var("PAWKO_TRUST_TEST_KIND").as_deref()==Ok("host-plan") {
        approved.as_mut().unwrap().as_object_mut().unwrap().insert("host".into(),serde_json::json!(["pawko.split.open","pawko.split.update"]));
    }
    let checked_one=verify(&trust,&one,"",id,&host,&approved)?;
    if checked_one.app.version!="1.0.0"||checked_one.app.build!=1{return Err("unexpected first version".into());}
    assert!(verify(&trust,&one,"","wrong.id",&host,&approved).is_err());
    assert!(verify(&trust,&one,"",id,&host,&None).is_err());
    let mut altered=one.clone();let last=altered.len()-1;altered[last]^=1;
    assert!(verify(&trust,&altered,"",id,&host,&approved).is_err());
    let checked_two=verify(&trust,&two,"",id,&host,&approved)?;
    if checked_two.app.version!="1.0.0"||checked_two.app.build!=2{return Err("unexpected second version".into());}
    accept(&mut trust,&one,"",id,&host,&approved)?;
    if env::var("PAWKO_TEST_FLOOR").as_deref()==Ok("1") {println!("test floor one prepared");return Ok(());}
    accept(&mut trust,&two,"",id,&host,&approved)?;
    drop(trust);let mut reopened=open_store(&store,StoreAccess::Existing)?;reopened.add_root(root);
    assert!(verify(&reopened,&two,"",id,&host,&approved).is_ok());
    assert!(verify(&reopened,&one,"",id,&host,&approved).is_err());drop(reopened);
    if env::var_os("PAWKO_TEST_KEEP_STORE").is_none() {
        fs::remove_file(store.join("nsh-trust.json"))?;assert!(open_store(&store,StoreAccess::Existing).is_err());
    }
    println!("shared trust: fixed raw packages verified, upgrade floor and missing record rejected");Ok(())
}
