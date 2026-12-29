//! Synthetic-only native host exercises actual album bytes, not a platform acceptance test.
use base64::{engine::general_purpose::{STANDARD,URL_SAFE_NO_PAD},Engine as _};
use pawko_album::{execute_fenced_write, AlbumWriteHost, Snapshot, Status, WriteOutcome};
use pawko_album::handoff::Lease;
use pawko_album::policy::{Policy,Scope};
use pawko_album::render::render_album;
use pawko_album::services::album_exporter;
use pawko_album::task::{AlbumTask,AlbumTaskHost,TaskError};
use sha2::{Digest,Sha256};
use std::io::Write;
use std::path::PathBuf;

struct Host { dir:PathBuf, bytes:Vec<u8>, writes:u32, fail_before_save:bool, fail_checkpoint_after_save:bool, fail_after_write:bool }
impl Host {
    fn save(&mut self,data:Vec<u8>)->Result<(),()> {
        if self.fail_before_save {return Err(());}
        let temp=self.dir.join("state.tmp"); let dest=self.dir.join("state.json");
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|_|())?;
        file.write_all(&data).map_err(|_|())?;file.sync_all().map_err(|_|())?;
        std::fs::rename(temp,dest).map_err(|_|())?;
        std::fs::File::open(&self.dir).and_then(|f|f.sync_all()).map_err(|_|())?;
        if self.fail_checkpoint_after_save { self.fail_checkpoint_after_save=false; return Err(()); }
        Ok(())
    }
}
impl AlbumWriteHost for Host {
    fn checkpoint(&mut self, lease:&Lease)->Result<(),()> {self.save(serde_json::to_vec(lease).map_err(|_|())?)}
    fn recheck(&mut self)->bool {true}
    fn write_and_readback(&mut self,operation:&str,_permit:pawko_album::WritePermit<'_>)->Result<String,()> {
        if operation!="operation-1" {return Err(());}
        let path=self.dir.join("album.html");
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_|())?;
        file.write_all(&self.bytes).map_err(|_|())?;file.sync_all().map_err(|_|())?;self.writes+=1;
        if self.fail_after_write {return Err(());}
        Ok(digest(&std::fs::read(path).map_err(|_|())?))
    }
}
impl AlbumTaskHost for Host {
    fn checkpoint(&mut self,task:&AlbumTask)->Result<(),()> {self.save(serde_json::to_vec(task).map_err(|_|())?)}
    fn recheck(&mut self)->bool {true}
    fn write_and_readback(&mut self,operation:&str,permit:pawko_album::WritePermit<'_>)->Result<String,()> {AlbumWriteHost::write_and_readback(self,operation,permit)}
    fn readback(&mut self,operation:&str)->Result<Option<String>,()> {
        if operation!="operation-1" {return Err(());}
        match std::fs::read(self.dir.join("album.html")) {Ok(bytes)=>Ok(Some(digest(&bytes))),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(())}
    }
}
fn digest(data:&[u8])->String {URL_SAFE_NO_PAD.encode(Sha256::digest(data))}
struct Context { runtime:pawko_album::services::AlbumRuntime, ticket:pawko_album::services::AlbumTicket }
impl Context {
    fn new(policy:&mut Policy,scope:&Scope,package:&str)->Self {let mut read=scope.clone();read.action="album.read".into();policy.grant(read.clone());let mut runtime=pawko_album::services::AlbumRuntime::new().unwrap();let ticket=runtime.activate(package,policy,&read).unwrap();Self{runtime,ticket}}
    fn access(&self)->pawko_album::services::RuntimeAccess<'_> {pawko_album::services::RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket}}
}
fn fixture(name:&str)->(Host,Policy,Scope,Snapshot,Lease) {
    static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
    let dir=std::env::temp_dir().join(format!("pawko-native-album-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
    std::fs::create_dir(&dir).unwrap();
    let red=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
    let blue=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
    std::fs::write(dir.join("source-red.png"),&red).unwrap();std::fs::write(dir.join("source-blue.png"),&blue).unwrap();
    let source_red=std::fs::read(dir.join("source-red.png")).unwrap();let source_blue=std::fs::read(dir.join("source-blue.png")).unwrap();
    let bytes=render_album(&[&source_red,&source_blue],2,&album_exporter(name).unwrap()).unwrap();
    let host=Host{dir,bytes,writes:0,fail_before_save:false,fail_checkpoint_after_save:false,fail_after_write:false};
    let scope=Scope{user:"test-user".into(),device:"test-device".into(),page:"album".into(),action:"export.write".into(),task:"task".into(),resource:"private-album".into()};
    let mut policy=Policy::default();assert!(policy.grant(scope.clone()));
    let snapshot=Snapshot{task_id:"task".into(),owner_id:"test-user".into(),executing_device:"test-device".into(),term:1,revision:1,view_id:"test-view".into(),status:Status::Running,cover:2,count:2,confirmed:true,receipt:None};
    let lease=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();
    (host,policy,scope,snapshot,lease)
}
#[test]
fn actual_album_output_is_unique_for_both_layouts() {
    for name in ["画册","紧凑"] {
        let (mut host,policy,scope,state,mut lease)=fixture(name);let token=lease.token();let expected=digest(&host.bytes);
        assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut lease,&token,"operation-1",&expected,&mut host),WriteOutcome::Written);
        let data=std::fs::read(host.dir.join("album.html")).unwrap();assert_eq!(digest(&data),expected);
        let html=String::from_utf8(data).unwrap();assert!(html.contains("封面 · 第 2 张"));
        assert!(html.contains(if name=="画册" {"<figcaption>旅行 · 2</figcaption>"} else {"<small>#2</small>"}));
        let mut reopened:Lease=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();let token=reopened.token();
        assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut reopened,&token,"operation-1",&expected,&mut host),WriteOutcome::Unknown);
        assert_eq!(host.writes,1);
        assert_eq!(std::fs::read(host.dir.join("source-red.png")).unwrap(),STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap());
        assert_eq!(std::fs::read(host.dir.join("source-blue.png")).unwrap(),STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap());
        assert_eq!(std::fs::read_dir(&host.dir).unwrap().filter_map(Result::ok).filter(|entry|entry.file_name()=="album.html").count(),1);
        std::fs::remove_dir_all(host.dir).unwrap();
    }
}
#[test]
fn saved_but_failed_checkpoint_and_write_without_receipt_do_not_redispatch() {
    for mode in 0..3 {
        let (mut host,policy,scope,state,mut lease)=fixture("紧凑");let token=lease.token();let expected=digest(&host.bytes);
        host.fail_before_save=mode==0;host.fail_checkpoint_after_save=mode==1;host.fail_after_write=mode==2;
        assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut lease,&token,"operation-1",&expected,&mut host),WriteOutcome::Unknown);
        if mode==0 {
            assert!(!host.dir.join("state.json").exists());assert!(!host.dir.join("album.html").exists());assert_eq!(host.writes,0);
        } else {
            let mut reopened:Lease=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();let current=reopened.token();
            assert_eq!(execute_fenced_write(&policy,&scope,&state,&mut reopened,&current,"operation-1",&expected,&mut host),WriteOutcome::Unknown);
            if mode==2 {
                assert_eq!(digest(&std::fs::read(host.dir.join("album.html")).unwrap()),expected);
                reopened.verified(&current,"operation-1",expected).unwrap();
                AlbumWriteHost::checkpoint(&mut host,&reopened).unwrap();
                let recovered:Lease=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();
                assert!(matches!(recovered.write(),pawko_album::handoff::Write::Verified {..}));
                assert_eq!(host.writes,1);
            } else {assert!(!host.dir.join("album.html").exists());assert_eq!(host.writes,0);}
        }
        std::fs::remove_dir_all(host.dir).unwrap();
    }
}

#[test]
fn reviewed_task_handoff_and_album_file_share_one_durable_state() {
    let (mut host,mut policy,write_scope,mut snapshot,lease)=fixture("紧凑");
    snapshot.status=Status::Review;snapshot.confirmed=false;
    let mut confirm_scope=write_scope.clone();confirm_scope.action="export.confirm".into();policy.grant(confirm_scope.clone());
    let mut task=AlbumTask::new(&policy,&confirm_scope,snapshot,lease,2,"unsent draft".into()).unwrap();let ctx=Context::new(&mut policy,&write_scope,"紧凑");
    let old=task.lease().token();
    let current=task.switch_agent(&policy,&confirm_scope,1,1,"date-first".into(),1,|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    assert_eq!(task.confirm(&policy,&confirm_scope,1,2,&old,&ctx.access(),|_|Ok(())),Err(TaskError::Stale));
    assert_eq!(task.snapshot().cover,2);assert_eq!(task.progress(),2);assert_eq!(task.draft(),"unsent draft");
    task.confirm(&policy,&confirm_scope,1,2,&current,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    let expected=digest(&host.bytes);
    assert_eq!(task.execute(&policy,&write_scope,1,3,&current,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Written);
    assert_eq!(task.snapshot().status,Status::Done);assert_eq!(task.snapshot().receipt.as_ref().unwrap().digest,expected);
    assert_eq!(digest(&std::fs::read(host.dir.join("album.html")).unwrap()),expected);assert_eq!(host.writes,1);
    let mut reopened:AlbumTask=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();let token=reopened.lease().token();
    let revision=reopened.snapshot().revision;
    assert_ne!(reopened.execute(&policy,&write_scope,1,revision,&token,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Written);
    assert_eq!(host.writes,1);std::fs::remove_dir_all(host.dir).unwrap();
}

#[test]
fn task_reconciles_uncertain_file_after_scheduler_change_without_new_write() {
    for file_written in [false,true] {
        let (mut host,mut policy,write_scope,mut snapshot,lease)=fixture("画册");
        snapshot.status=Status::Review;snapshot.confirmed=false;
        let mut confirm_scope=write_scope.clone();confirm_scope.action="export.confirm".into();policy.grant(confirm_scope.clone());
        let mut task=AlbumTask::new(&policy,&confirm_scope,snapshot,lease,2,"draft".into()).unwrap();let ctx=Context::new(&mut policy,&write_scope,"画册");
        let old=task.lease().token();task.confirm(&policy,&confirm_scope,1,1,&old,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
        let expected=digest(&host.bytes);host.fail_after_write=file_written;host.fail_checkpoint_after_save=!file_written;
        assert_eq!(task.execute(&policy,&write_scope,1,2,&old,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Unknown);
        let mut recovered:AlbumTask=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();
        let mut session=write_scope.clone();session.action="session.rebind".into();policy.grant(session.clone());
        let _fresh=recovered.rebind_view(&policy,&session,1,2,"view-reopened".into(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
        let current=recovered.switch_scheduler(&policy,&write_scope,1,3,"priority".into(),1,|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
        use pawko_album::scheduler::{built_in,Candidate};
        assert_eq!(built_in("priority",1).unwrap().choose(&[Candidate{task:&recovered,priority:1}]),None);
        assert_eq!(recovered.reconcile(&policy,&write_scope,1,4,&old,&mut host),WriteOutcome::Denied);
        let result=recovered.reconcile(&policy,&write_scope,1,4,&current,&mut host);
        if file_written {
            assert_eq!(result,WriteOutcome::Written);assert_eq!(recovered.snapshot().status,Status::Done);assert_eq!(host.writes,1);
            assert_eq!(recovered.snapshot().receipt.as_ref().unwrap().digest,expected);
        } else {assert_eq!(result,WriteOutcome::Unknown);assert_eq!(host.writes,0);assert_eq!(recovered.snapshot().status,Status::Running);}
        std::fs::remove_dir_all(host.dir).unwrap();
    }
}

#[test]
fn revoked_permission_rejects_task_execution_without_a_write() {
    let (mut host,mut policy,write_scope,mut snapshot,lease)=fixture("画册");
    snapshot.status=Status::Review;snapshot.confirmed=false;
    let mut confirm_scope=write_scope.clone();confirm_scope.action="export.confirm".into();policy.grant(confirm_scope.clone());
    let mut task=AlbumTask::new(&policy,&confirm_scope,snapshot,lease,2,"draft".into()).unwrap();let ctx=Context::new(&mut policy,&write_scope,"画册");let token=task.lease().token();
    task.confirm(&policy,&confirm_scope,1,1,&token,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    policy.revoke(&write_scope);let expected=digest(&host.bytes);
    assert_eq!(task.execute(&policy,&write_scope,1,2,&token,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Denied);
    assert_eq!(host.writes,0);assert!(!host.dir.join("album.html").exists());
    std::fs::remove_dir_all(host.dir).unwrap();
}

#[test]
fn recovery_rejects_missing_mismatched_or_revoked_output() {
    for mode in 0..3 {
        let (mut host,mut policy,write_scope,mut snapshot,lease)=fixture("画册");
        snapshot.status=Status::Review;snapshot.confirmed=false;
        let mut confirm_scope=write_scope.clone();confirm_scope.action="export.confirm".into();policy.grant(confirm_scope.clone());
        let mut task=AlbumTask::new(&policy,&confirm_scope,snapshot,lease,2,"draft".into()).unwrap();let ctx=Context::new(&mut policy,&write_scope,"画册");
        let token=task.lease().token();task.confirm(&policy,&confirm_scope,1,1,&token,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
        let expected=digest(&host.bytes);host.fail_after_write=true;
        assert_eq!(task.execute(&policy,&write_scope,1,2,&token,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Unknown);
        let mut restored:AlbumTask=serde_json::from_slice(&std::fs::read(host.dir.join("state.json")).unwrap()).unwrap();
        let mut session=write_scope.clone();session.action="session.rebind".into();policy.grant(session.clone());
        let current=restored.rebind_view(&policy,&session,1,2,"view-reopened".into(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
        match mode {
            0=>std::fs::remove_file(host.dir.join("album.html")).unwrap(),
            1=>std::fs::write(host.dir.join("album.html"),b"different output").unwrap(),
            _=>policy.revoke(&write_scope),
        }
        let result=restored.reconcile(&policy,&write_scope,1,3,&current,&mut host);
        assert_eq!(result,if mode==2 {WriteOutcome::Denied} else {WriteOutcome::Unknown});
        assert_eq!(host.writes,1);assert_eq!(restored.snapshot().status,Status::Running);
        assert!(restored.snapshot().receipt.is_none());
        std::fs::remove_dir_all(host.dir).unwrap();
    }
}

#[test]
fn two_schedulers_dispatch_actual_album_tasks_in_different_orders() {
    use pawko_album::scheduler::{built_in,Candidate};
    assert!(built_in("priority",2).is_none());assert!(built_in("missing",1).is_none());
    for priority_first in [false,true] {
        let (mut host_a,mut policy_a,mut write_a,mut snapshot_a,_)=fixture("画册");
        let (mut host_b,mut policy_b,mut write_b,mut snapshot_b,_)=fixture("紧凑");
        snapshot_a.task_id="task-a".into();snapshot_b.task_id="task-b".into();write_a.task="task-a".into();write_b.task="task-b".into();
        policy_a.grant(write_a.clone());policy_b.grant(write_b.clone());
        snapshot_a.status=Status::Review;snapshot_a.confirmed=false;snapshot_b.status=Status::Review;snapshot_b.confirmed=false;
        let mut confirm_a=write_a.clone();confirm_a.action="export.confirm".into();policy_a.grant(confirm_a.clone());
        let mut confirm_b=write_b.clone();confirm_b.action="export.confirm".into();policy_b.grant(confirm_b.clone());
        let mut task_a=AlbumTask::new(&policy_a,&confirm_a,snapshot_a,Lease::new("task-a".into(),"original-first".into(),if priority_first {"priority".into()} else {"round-robin".into()}).unwrap(),2,"a".into()).unwrap();
        let mut task_b=AlbumTask::new(&policy_b,&confirm_b,snapshot_b,Lease::new("task-b".into(),"original-first".into(),if priority_first {"priority".into()} else {"round-robin".into()}).unwrap(),2,"b".into()).unwrap();
        let ctx_a=Context::new(&mut policy_a,&write_a,"画册");let ctx_b=Context::new(&mut policy_b,&write_b,"紧凑");
        let token_a=task_a.lease().token();let token_b=task_b.lease().token();
        task_a.confirm(&policy_a,&confirm_a,1,1,&token_a,&ctx_a.access(),|next|AlbumTaskHost::checkpoint(&mut host_a,next)).unwrap();
        task_b.confirm(&policy_b,&confirm_b,1,1,&token_b,&ctx_b.access(),|next|AlbumTaskHost::checkpoint(&mut host_b,next)).unwrap();
        let mut scheduler=built_in(if priority_first {"priority"} else {"round-robin"},1).unwrap();
        let mut wrong=built_in(if priority_first {"round-robin"} else {"priority"},1).unwrap();
        assert_eq!(wrong.choose(&[Candidate{task:&task_a,priority:1},Candidate{task:&task_b,priority:9}]),None);
        for step in 0..2 {
            let index=scheduler.choose(&[Candidate{task:&task_a,priority:1},Candidate{task:&task_b,priority:9}]).unwrap();
            assert_eq!(index,if priority_first {1-step}else{step});
            if index==0 {let expected=digest(&host_a.bytes);assert_eq!(task_a.execute(&policy_a,&write_a,1,2,&token_a,"operation-1",&expected,&ctx_a.access(),&mut host_a),WriteOutcome::Written);}
            else {let expected=digest(&host_b.bytes);assert_eq!(task_b.execute(&policy_b,&write_b,1,2,&token_b,"operation-1",&expected,&ctx_b.access(),&mut host_b),WriteOutcome::Written);}
        }
        assert_eq!(host_a.writes,1);assert_eq!(host_b.writes,1);
        assert_eq!(scheduler.choose(&[Candidate{task:&task_a,priority:1},Candidate{task:&task_b,priority:9}]),None);
        std::fs::remove_dir_all(host_a.dir).unwrap();std::fs::remove_dir_all(host_b.dir).unwrap();
    }
}

#[test]
fn distinct_agents_plan_real_album_and_handoff_preserves_existing_plan() {
    use pawko_album::agent::{built_in,Photo,Sort};
    let (mut host,mut policy,write_scope,mut snapshot,_)=fixture("画册");
    let red=std::fs::read(host.dir.join("source-red.png")).unwrap();let blue=std::fs::read(host.dir.join("source-blue.png")).unwrap();
    let green=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNg+M8AAAICAQB7CYF4AAAAAElFTkSuQmCC").unwrap();
    std::fs::write(host.dir.join("source-green.png"),&green).unwrap();
    let photos=[Photo{data:&red,captured_at:300},Photo{data:&blue,captured_at:200},Photo{data:&green,captured_at:100}];
    let mut read_scope=write_scope.clone();read_scope.action="album.read".into();read_scope.resource="approved-source".into();policy.grant(read_scope.clone());
    let original=built_in("original-first",1).unwrap();let date=built_in("date-first",1).unwrap();
    assert!(built_in("date-first",2).is_none());assert!(built_in("missing",1).is_none());
    let original_plan=original.prepare(&photos,Sort::AgentDefault,&policy,&read_scope).unwrap();let date_plan=date.prepare(&photos,Sort::AgentDefault,&policy,&read_scope).unwrap();
    assert_eq!(original_plan.order(),&[0,1,2]);assert_eq!(date_plan.order(),&[2,1,0]);
    assert_eq!(original.prepare(&photos,Sort::Date,&policy,&read_scope).unwrap().order(),date_plan.order());
    assert_eq!(date.prepare(&photos,Sort::Original,&policy,&read_scope).unwrap().order(),original_plan.order());
    snapshot.status=Status::Review;snapshot.confirmed=false;snapshot.count=3;snapshot.cover=2;
    let mut confirm_scope=write_scope.clone();confirm_scope.action="export.confirm".into();policy.grant(confirm_scope.clone());
    let lease=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();
    let mut task=AlbumTask::new_planned(&policy,&confirm_scope,snapshot,lease,3,"draft".into(),original_plan).unwrap();
    let mut ctx=Context::new(&mut policy,&read_scope,"画册");let binding=album_exporter("画册").unwrap();let old=task.lease().token();
    assert_eq!(task.confirm(&policy,&confirm_scope,1,1,&old,&ctx.access(),|_|Ok(())),Err(TaskError::Denied));
    let expected_preview=original.resume(&task,&photos,&binding,&policy,&read_scope,&old,&ctx.access()).unwrap();
    let preview=task.preview(&policy,&confirm_scope,&read_scope,1,1,&old,&photos,&binding,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();assert_eq!(preview,expected_preview);
    let preview_text=std::str::from_utf8(&preview).unwrap();
    assert!(preview_text.contains("封面 · 第 2 张"));
    assert!(preview_text.find(&STANDARD.encode(&blue)).unwrap()<preview_text.find(&STANDARD.encode(&red)).unwrap());
    assert!(preview_text.find(&STANDARD.encode(&red)).unwrap()<preview_text.find(&STANDARD.encode(&green)).unwrap());
    assert_eq!(task.switch_agent(&policy,&confirm_scope,1,2,"date-first".into(),2,|_|Ok(())),Err(TaskError::Denied));
    let current=task.switch_agent(&policy,&confirm_scope,1,2,"date-first".into(),1,|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    assert!(original.resume(&task,&photos,&binding,&policy,&read_scope,&old,&ctx.access()).is_err());assert_eq!(date.resume(&task,&photos,&binding,&policy,&read_scope,&current,&ctx.access()).unwrap(),preview);
    assert!(date.resume(&task,&photos,&binding,&policy,&read_scope,&old,&ctx.access()).is_err());
    let changed=[photos[0],photos[1],Photo{data:&red,captured_at:100}];
    assert!(date.resume(&task,&changed,&binding,&policy,&read_scope,&current,&ctx.access()).is_err());
    let mut wrong=read_scope.clone();wrong.resource="other-source".into();
    assert!(date.resume(&task,&photos,&binding,&policy,&wrong,&current,&ctx.access()).is_err());
    policy.revoke(&read_scope);assert!(date.resume(&task,&photos,&binding,&policy,&read_scope,&current,&ctx.access()).is_err());policy.grant(read_scope.clone());
    assert_eq!(task.plan().unwrap().order(),&[0,1,2]);assert_eq!(task.draft(),"draft");assert_eq!(task.snapshot().status,Status::Review);
    assert_eq!(task.confirm(&policy,&confirm_scope,1,3,&current,&ctx.access(),|_|Ok(())),Err(TaskError::Denied));assert_eq!(host.writes,0);
    ctx.ticket=ctx.runtime.activate("画册",&policy,&read_scope).unwrap();
    assert_eq!(task.preview(&policy,&confirm_scope,&read_scope,1,3,&current,&photos,&binding,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap(),preview);
    assert_eq!(task.confirm(&policy,&confirm_scope,1,4,&old,&ctx.access(),|_|Ok(())),Err(TaskError::Stale));
    task.confirm(&policy,&confirm_scope,1,4,&current,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    host.bytes=preview;let expected=digest(&host.bytes);
    policy.revoke(&read_scope);
    assert_eq!(task.execute(&policy,&write_scope,1,5,&current,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Denied);
    assert_eq!(host.writes,0);policy.grant(read_scope.clone());
    assert_eq!(task.execute(&policy,&write_scope,1,5,&current,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Denied);
    assert_eq!(host.writes,0);
    ctx.ticket=ctx.runtime.activate("画册",&policy,&read_scope).unwrap();
    task.reopen_review(&policy,&confirm_scope,1,5,&current,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    assert_eq!(task.preview(&policy,&confirm_scope,&read_scope,1,6,&current,&photos,&binding,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap(),host.bytes);
    task.confirm(&policy,&confirm_scope,1,7,&current,&ctx.access(),|next|AlbumTaskHost::checkpoint(&mut host,next)).unwrap();
    assert_eq!(task.execute(&policy,&write_scope,1,8,&current,"operation-1",&"a".repeat(43),&ctx.access(),&mut host),WriteOutcome::Denied);
    assert_eq!(host.writes,0);
    assert_eq!(task.execute(&policy,&write_scope,1,8,&current,"operation-1",&expected,&ctx.access(),&mut host),WriteOutcome::Written);
    assert_eq!(std::fs::read(host.dir.join("album.html")).unwrap(),host.bytes);assert_eq!(host.writes,1);
    assert_eq!(std::fs::read(host.dir.join("source-red.png")).unwrap(),red);
    assert_eq!(std::fs::read(host.dir.join("source-blue.png")).unwrap(),blue);
    assert_eq!(std::fs::read(host.dir.join("source-green.png")).unwrap(),green);
    std::fs::remove_dir_all(host.dir).unwrap();
}
