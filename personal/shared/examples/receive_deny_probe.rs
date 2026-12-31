//! Local test-only subprocess. No pairing, authentication or network I/O.
use pawko_personal_shared::{Service,delivery::{self,Selection,Unavailable},exclusive::ExclusiveHost,handoff::Peer,policy::Scope,recovery::TrustInput};
use nsh_package::PublicKey;
use serde_json::json;
use std::{env,fs,io::{self,BufRead,Write},os::unix::fs::OpenOptionsExt,path::PathBuf};
fn scope(user:&str,device:&str,action:&str)->Scope {Scope{user:user.into(),device:device.into(),page:"test-page".into(),action:action.into(),task:"test-task".into(),resource:"com.example.test".into()}}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let args:Vec<_>=env::args().collect();if args.len()!=4{return Err("expected new-dir public-root user".into());}
    let dir=PathBuf::from(&args[1]);fs::create_dir(&dir)?;let user=&args[3];
    // Link device ID is supplied only as metadata by the test. No identity is inferred.
    let stdin=io::stdin();let mut reader=stdin.lock();let mut first=String::new();reader.read_line(&mut first)?;
    let parts:Vec<_>=first.trim_end().split('\t').collect();if parts.len()!=9||parts[0]!="CHECK"||parts[1]!=user{return Err("invalid test metadata".into());}
    let local=parts[2].to_owned();let remote=parts[3].to_owned();
    drop(Service::initialize(&dir.join("state.sqlite"),user,&local)?);
    drop(fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join("authority.lock"))?);
    let mut host=ExclusiveHost::acquire(&dir,user,&local)?;host.recover()?;
    let mut issue=|action:&str|{let sc=scope(user,&local,action);host.execute(|s|{s.grant(sc.clone())?;s.authorize(sc)}).unwrap()};
    let read=issue("draft.read");let write=issue("draft.write");let calc=issue("split.calculate");let import=issue("handoff.import");let open=issue("version.open");
    let input=json!({"total":30001,"ids":["a","b","child"],"weights":[5,5,7]});
    host.execute(|s|s.save_draft(&write,"com.example.test","original","test",&input.to_string()))?;
    let before=host.execute(|s|s.open_draft(&read,"com.example.test"))?;
    let audit=rusqlite::Connection::open_with_flags(dir.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let changes:i64=audit.query_row("PRAGMA data_version",[],|r|r.get(0))?;
    let root=PublicKey::from_base64(fs::read_to_string(&args[2])?.trim())?;let approved=None;
    let trust=TrustInput{directory:&dir.join("no-trust"),root:&root,approved:&approved,runtime:"0.11.1"};
    let selection=Selection{user:user.clone(),source_device:remote.clone(),target_device:local.clone(),session_generation:1,app:parts[4].into(),build:parts[5].parse()?,sequence:parts[6].parse()?,package_sha256:parts[7].into(),inputs_sha256:parts[8].into()};
    let packet=json!({"app":parts[4],"build":selection.build,"sequence":selection.sequence,"package_sha256":parts[7],"inputs":input});
    let ids=vec!["a".into(),"b".into(),"child".into()];let peer=Peer{user,device:&remote};let mut unavailable=Unavailable;
    let result=delivery::receive(&mut host,&mut unavailable,&selection,&packet,&peer,&import,&read,&write,&calc,&open,&ids,None,"bad","bad",&trust);
    if result.is_ok() || audit.query_row("PRAGMA data_version",[],|r|r.get::<_,i64>(0))?!=changes || host.execute(|s|s.open_draft(&read,"com.example.test"))?!=before {return Err("unexpected receiver effect".into());}
    // Only status, never input, is returned to the Java test controller.
    println!("DENIED writes=0");io::stdout().flush()?;
    Ok(())
}
