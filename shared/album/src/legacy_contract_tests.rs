//! Synthetic-only native host exercises actual album bytes, not a platform acceptance test.
use base64::{engine::general_purpose::{STANDARD,URL_SAFE_NO_PAD},Engine as _};
use pawko_album::{execute_fenced_write, AlbumWriteHost, Snapshot, Status, WriteOutcome};
use pawko_album::handoff::Lease;
use pawko_album::policy::{Policy,Scope};
use pawko_album::render::render_album;
use pawko_album::services::album_exporter;
use pawko_album::task::{AlbumTask,AlbumTaskHost};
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
    fn readback(&mut self,operation:&str,_permit:pawko_album::task::ReadPermit<'_>)->Result<Option<String>,()> {
        if operation!="operation-1" {return Err(());}
        match std::fs::read(self.dir.join("album.html")) {Ok(bytes)=>Ok(Some(digest(&bytes))),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(())}
    }
}
fn digest(data:&[u8])->String {URL_SAFE_NO_PAD.encode(Sha256::digest(data))}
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

