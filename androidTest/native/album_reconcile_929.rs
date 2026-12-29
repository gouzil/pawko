//! Synthetic test host for the shared Rust contract; not a platform persistence protocol.
use base64::{engine::general_purpose::{STANDARD,URL_SAFE_NO_PAD},Engine as _};
use pawko_album::{Snapshot,Status,WriteOutcome};
use pawko_album::handoff::{Lease,Write};
use pawko_album::policy::{Policy,Scope};
use pawko_album::render::render_album;
use pawko_album::services::album_exporter;
use pawko_album::task::{AlbumTask,AlbumTaskHost,TaskError};
use sha2::{Digest,Sha256};
use std::{fs,io::Write as _,path::{Path,PathBuf},process::Command};

fn digest(bytes:&[u8])->String {URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))}
fn scope(action:&str)->Scope {Scope{user:"synthetic-user".into(),device:"synthetic-device".into(),page:"album".into(),action:action.into(),task:"synthetic-task".into(),resource:"private-album".into()}}
fn policy()->Policy {let mut p=Policy::default();assert!(p.grant(scope("export.confirm")));assert!(p.grant(scope("export.write")));assert!(p.grant(scope("session.rebind")));p}
struct TestHost {dir:PathBuf,bytes:Vec<u8>,writes:u32,lose_reply:bool}
impl AlbumTaskHost for TestHost {
    fn checkpoint(&mut self,task:&AlbumTask)->Result<(),()> {
        let temp=self.dir.join("state.tmp");let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|_|())?;
        file.write_all(&serde_json::to_vec(task).map_err(|_|())?).map_err(|_|())?;file.sync_all().map_err(|_|())?;
        fs::rename(temp,self.dir.join("state.json")).map_err(|_|())?;fs::File::open(&self.dir).and_then(|f|f.sync_all()).map_err(|_|())
    }
    fn recheck(&mut self)->bool {true}
    fn write_and_readback(&mut self,operation:&str,permit:pawko_album::WritePermit<'_>)->Result<String,()> {
        if !permit.matches("synthetic-task",operation,&digest(&self.bytes)) {return Err(());}
        if operation!="operation-1" {return Err(());}
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(self.dir.join("album.html")).map_err(|_|())?;
        file.write_all(&self.bytes).map_err(|_|())?;file.sync_all().map_err(|_|())?;
        fs::OpenOptions::new().write(true).create_new(true).open(self.dir.join("one-write")).map_err(|_|())?.sync_all().map_err(|_|())?;
        self.writes+=1;if self.lose_reply{return Err(());}Ok(digest(&fs::read(self.dir.join("album.html")).map_err(|_|())?))
    }
    fn readback(&mut self,operation:&str)->Result<Option<String>,()> {
        if operation!="operation-1" {return Err(());}
        match fs::read(self.dir.join("album.html")){Ok(bytes)=>Ok(Some(digest(&bytes))),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(())}
    }
}
fn render()->Vec<u8> {
    let a=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
    let b=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
    let html=render_album(&[&a,&b],2,&album_exporter("紧凑").unwrap()).unwrap();let text=std::str::from_utf8(&html).unwrap();
    assert!(text.find(&STANDARD.encode(&b)).unwrap()<text.find(&STANDARD.encode(&a)).unwrap());html
}
fn prepare(dir:&Path) {
    let p=policy();let mut host=TestHost{dir:dir.into(),bytes:render(),writes:0,lose_reply:true};
    let snapshot=Snapshot{task_id:"synthetic-task".into(),owner_id:"synthetic-user".into(),executing_device:"synthetic-device".into(),term:1,revision:1,view_id:"synthetic-view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
    let lease=Lease::new("synthetic-task".into(),"original-first".into(),"round-robin".into()).unwrap();
    let mut task=AlbumTask::new(&p,&scope("export.confirm"),snapshot,lease,2,"synthetic draft".into()).unwrap();
    let old=task.lease().token();let token=task.switch_agent(&p,&scope("export.confirm"),1,1,"date-first".into(),1,|t|host.checkpoint(t)).unwrap();
    assert_eq!(task.confirm(&p,&scope("export.confirm"),1,2,&old,|_|Ok(())),Err(TaskError::Stale));
    assert_eq!(task.snapshot().cover,2);assert_eq!(task.draft(),"synthetic draft");
    task.confirm(&p,&scope("export.confirm"),1,2,&token,|t|host.checkpoint(t)).unwrap();
    let expected=digest(&host.bytes);
    assert_eq!(task.execute(&p,&scope("export.write"),1,3,&token,"operation-1",&expected,&mut host),WriteOutcome::Unknown);
    assert_eq!(host.writes,1);assert_eq!(digest(&fs::read(dir.join("album.html")).unwrap()),expected);
    assert!(matches!(serde_json::from_slice::<AlbumTask>(&fs::read(dir.join("state.json")).unwrap()).unwrap().lease().write(),Write::Submitted{..}));
    println!("PREPARE_UNKNOWN_WRITE_ONCE");
}
fn reopen(dir:&Path,case:&str) {
    let p=policy();let mut host=TestHost{dir:dir.into(),bytes:render(),writes:0,lose_reply:false};
    let mut task:AlbumTask=serde_json::from_slice(&fs::read(dir.join("state.json")).unwrap()).unwrap();
    let old=task.lease().token();
    assert_eq!(task.switch_scheduler(&p,&scope("export.write"),1,3,"priority".into(),1,|_|Ok(())),Err(TaskError::Blocked));
    task.rebind_view(&p,&scope("session.rebind"),1,3,"synthetic-rebound".into(),|t|host.checkpoint(t)).unwrap();
    let current=task.switch_scheduler(&p,&scope("export.write"),1,4,"priority".into(),1,|t|host.checkpoint(t)).unwrap();
    assert_eq!(task.reconcile(&p,&scope("export.write"),1,5,&old,&mut host),WriteOutcome::Denied);
    let result=task.reconcile(&p,&scope("export.write"),1,5,&current,&mut host);
    match case {
        "match"=>{assert_eq!(result,WriteOutcome::Written);assert_eq!(task.snapshot().status,Status::Done);assert_eq!(task.snapshot().receipt.as_ref().unwrap().digest,digest(&host.bytes));},
        "missing"|"mismatch"=>{assert_eq!(result,WriteOutcome::Unknown);assert_eq!(task.snapshot().status,Status::Running);},
        _=>panic!("unknown test case"),
    }
    let revision=task.snapshot().revision;let token=task.lease().token();let expected=digest(&host.bytes);
    assert_ne!(task.execute(&p,&scope("export.write"),1,revision,&token,"operation-1",&expected,&mut host),WriteOutcome::Written);
    assert_eq!(host.writes,0);assert!(dir.join("one-write").is_file());
    println!("REOPEN_{}_NO_REWRITE",case.to_uppercase());
}
#[test]
fn android_cross_process_reconcile() {
    if let Ok(phase)=std::env::var("PAWKO_SYNTHETIC_PHASE") {
        let dir=PathBuf::from(std::env::var_os("PAWKO_SYNTHETIC_DIR").unwrap());
        if phase=="prepare" {prepare(&dir);} else {reopen(&dir,&phase);}return;
    }
    let root=std::env::temp_dir().join(format!("pawko-reconcile-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();
    for case in ["match","missing","mismatch"] {
        let dir=root.join(case);fs::create_dir(&dir).unwrap();
        let child=|phase:&str|Command::new(std::env::current_exe().unwrap()).args(["--exact","android_cross_process_reconcile","--nocapture"]).env("PAWKO_SYNTHETIC_PHASE",phase).env("PAWKO_SYNTHETIC_DIR",&dir).status().unwrap();
        assert!(child("prepare").success());
        if case=="missing" {fs::remove_file(dir.join("album.html")).unwrap();}
        if case=="mismatch" {fs::write(dir.join("album.html"),b"synthetic mismatch").unwrap();}
        let before=fs::read(dir.join("album.html")).ok();assert!(child(case).success());
        assert_eq!(fs::read(dir.join("album.html")).ok(),before);assert!(dir.join("one-write").is_file());
    }
    fs::remove_dir_all(root).unwrap();println!("CROSS_PROCESS_RECONCILE_PASS");
}
