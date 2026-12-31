//! Encrypted native storage primitive. Opening a directory is not user authorization.
use aes_gcm::{Aes256Gcm, aead::{Aead, KeyInit, Payload, Nonce}};
use std::{ffi::CString, fs::File, io::{self, Read, Write}, os::{fd::{AsRawFd,FromRawFd}, unix::fs::MetadataExt}};
use zeroize::Zeroizing;
use crate::task::AlbumTask;
use crate::Status;

pub mod task_index;
pub mod conversation;
#[cfg(any(test, all(debug_assertions, feature = "experimental-p08-fixture")))]
pub(crate) mod p08;
#[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
pub use p08::isolated::serve as serve_p08_fixture;

const MAX:usize=24*1024*1024;
const MAGIC:&[u8;4]=b"PV01";

/// The trusted native host supplies a private, approved directory descriptor and a random secret key.
/// This type does not authenticate a user or create a grant.
pub struct NativeVault { dir:File, key:Zeroizing<[u8;32]>, owner:String, device:String, index:Option<Box<task_index::Writer>>, #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))] isolated_run:Option<String> }
fn invalid()->io::Error {io::Error::new(io::ErrorKind::InvalidData,"native vault rejected data")}
fn task_name(prefix:&str,id:&str)->io::Result<String> {
    if id.len()!=36 || !id.bytes().enumerate().all(|(i,c)| if [8,13,18,23].contains(&i) {c==b'-'} else {c.is_ascii_digit() || (b'a'..=b'f').contains(&c)}) {return Err(invalid());}
    Ok(format!("{prefix}_{id}"))
}
impl NativeVault {
    pub fn open(dir:File,key:[u8;32],owner:String,device:String)->io::Result<Self> {
        let m=dir.metadata()?;
        if !m.is_dir() || m.uid()!=unsafe{libc::geteuid()} || m.mode()&0o077!=0 || m.mode()&0o700!=0o700 || owner.is_empty() || device.is_empty() || owner.len()>256 || device.len()>256 || owner.contains('\0') || device.contains('\0') {return Err(invalid());}
        if unsafe{libc::flock(dir.as_raw_fd(),libc::LOCK_EX|libc::LOCK_NB)}!=0 {return Err(io::Error::last_os_error());}
        Ok(Self{dir,key:Zeroizing::new(key),owner,device,index:None,#[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))] isolated_run:None})
    }
    /// Bind one explicit debug fixture installation for independent anchor/journal paths.
    #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
    pub(crate) fn with_isolated_run(mut self, run: String) -> io::Result<Self> {
        if run.len()!=32 || !run.bytes().all(|b|b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {return Err(invalid());}
        self.isolated_run=Some(run);Ok(self)
    }
    fn current(&self)->bool {
        self.dir.metadata().is_ok_and(|m|m.is_dir() && m.uid()==unsafe{libc::geteuid()} && m.mode()&0o077==0 && m.mode()&0o700==0o700)
    }
    fn aad(&self,name:&str)->Vec<u8> {Self::associated_data(&self.owner,&self.device,name)}
    fn associated_data(owner:&str,device:&str,name:&str)->Vec<u8> {
        format!("pawko-native-v1\0{owner}\0{device}\0{name}").into_bytes()
    }
    fn seal(&self,name:&str,data:&[u8])->io::Result<Vec<u8>> {
        if data.len()>MAX {return Err(invalid());}
        let mut bytes=[0u8;12];getrandom::fill(&mut bytes).map_err(|_|invalid())?;
        let nonce:Nonce<Aes256Gcm>=bytes.into();
        let cipher=Aes256Gcm::new_from_slice(self.key.as_ref()).map_err(|_|invalid())?;
        let encrypted=cipher.encrypt(&nonce,Payload{msg:data,aad:&self.aad(name)}).map_err(|_|invalid())?;
        let mut result=Vec::with_capacity(16+encrypted.len());result.extend_from_slice(MAGIC);result.extend_from_slice(&bytes);result.extend_from_slice(&encrypted);Ok(result)
    }
    fn unseal(&self,name:&str,data:&[u8])->io::Result<Vec<u8>> {
        Self::decrypt(self.key.as_ref(), &self.aad(name), data)
    }
    fn decrypt(key:&[u8],aad:&[u8],data:&[u8])->io::Result<Vec<u8>> {
        if data.len()<32 || data.len()>MAX+32 || &data[..4]!=MAGIC {return Err(invalid());}
        let mut bytes=[0u8;12];bytes.copy_from_slice(&data[4..16]);let nonce:Nonce<Aes256Gcm>=bytes.into();
        let cipher=Aes256Gcm::new_from_slice(key).map_err(|_|invalid())?;
        cipher.decrypt(&nonce,Payload{msg:&data[16..],aad}).map_err(|_|invalid())
    }
    fn create(&self,name:&str)->io::Result<File> {
        let name=CString::new(name).map_err(|_|invalid())?;
        let fd=unsafe{libc::openat(self.dir.as_raw_fd(),name.as_ptr(),libc::O_RDWR|libc::O_CREAT|libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC,0o600)};
        if fd<0 {return Err(io::Error::last_os_error());}Ok(unsafe{File::from_raw_fd(fd)})
    }
    fn read(&self,name:&str)->io::Result<Vec<u8>> {
        let name=CString::new(name).map_err(|_|invalid())?;
        let fd=unsafe{libc::openat(self.dir.as_raw_fd(),name.as_ptr(),libc::O_RDONLY|libc::O_NOFOLLOW|libc::O_CLOEXEC)};
        if fd<0 {return Err(io::Error::last_os_error());}
        let file=unsafe{File::from_raw_fd(fd)};let m=file.metadata()?;
        if !m.is_file() || m.uid()!=unsafe{libc::geteuid()} || m.mode()&0o077!=0 || m.nlink()!=1 || m.len()>MAX as u64+32 {return Err(invalid());}
        let mut data=Vec::new();file.take(MAX as u64+33).read_to_end(&mut data)?;Ok(data)
    }
    fn forward(old:&AlbumTask,next:&AlbumTask)->bool {
        use crate::handoff::Write;
        let a=old.snapshot();let b=next.snapshot();
        if a.task_id!=b.task_id || a.owner_id!=b.owner_id || a.executing_device!=b.executing_device || a.term!=b.term || b.revision<a.revision {return false;}
        let transition=match (old.lease().write(),next.lease().write()) {
            (Write::Ready,Write::Ready)=>true,
            (Write::Ready,Write::Submitted{..})=>b.confirmed&&matches!(b.status,Status::Running|Status::Verifying),
            (Write::Submitted{..},Write::Submitted{..})=>old.lease().write()==next.lease().write(),
            (Write::Submitted{operation:old_op,digest:x,..},Write::Verified{operation:new_op,digest:y})=>old_op==new_op&&x==y&&b.status==Status::Done&&b.receipt.as_ref().is_some_and(|r|r.digest==*y),
            (Write::Verified{..},Write::Verified{..})=>serde_json::to_vec(old).ok()==serde_json::to_vec(next).ok() || old.completed_rebind_matches(next),
            _=>false,
        };
        if !transition {return false;}
        if b.revision==a.revision {
            return a==b && old.progress()==next.progress() && old.draft()==next.draft() && old.resource()==next.resource() && old.plan()==next.plan() && old.preview_binding()==next.preview_binding() &&
                old.lease().agent()==next.lease().agent() && old.lease().scheduler()==next.lease().scheduler() && old.agent_version()==next.agent_version() && old.scheduler_version()==next.scheduler_version() &&
                (old.lease().write()==next.lease().write() || matches!((old.lease().write(),next.lease().write()),(Write::Ready,Write::Submitted{..})));
        }
        true
    }
    /// A checkpoint error can occur after rename; callers must stop and reload before continuing.
    pub fn checkpoint(&self,task:&AlbumTask)->io::Result<()> {
        let s=task.snapshot();
        if s.owner_id!=self.owner || s.executing_device!=self.device {return Err(invalid());}
        let name=task_name("task",&s.task_id)?;
        let previous=match self.restore(&s.task_id) {
            Ok(old) if !Self::forward(&old,task)=>return Err(invalid()),
            Ok(old)=>Some(old),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>None,
            Err(e)=>return Err(e),
        };
        #[cfg(not(all(debug_assertions, feature = "experimental-p08-fixture")))]
        let _ = &previous;
        #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
        p08::isolated::handoff::before_checkpoint(self, previous.as_ref(), task)?;
        let plain=Zeroizing::new(serde_json::to_vec(task).map_err(|_|invalid())?);
        let data=self.seal(&name,&plain)?;
        if let Some(index)=&self.index {
            index.commit(self, task, &data, ||self.replace(&name,&data))?;
            #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
            p08::isolated::handoff::after_checkpoint(self, previous.as_ref(), task)?;
            return Ok(());
        }
        self.replace(&name,&data)?;
        #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
        p08::isolated::handoff::after_checkpoint(self, previous.as_ref(), task)?;
        Ok(())
    }
    fn replace(&self,name:&str,data:&[u8])->io::Result<()> {
        let mut random=[0u8;16];getrandom::fill(&mut random).map_err(|_|invalid())?;
        let temporary=format!("tmp_{}",random.iter().map(|b|format!("{b:02x}")).collect::<String>());
        let mut file=self.create(&temporary)?;file.write_all(&data)?;file.sync_all()?;
        let from=CString::new(temporary).map_err(|_|invalid())?;let to=CString::new(name).map_err(|_|invalid())?;
        if unsafe{libc::renameat(self.dir.as_raw_fd(),from.as_ptr(),self.dir.as_raw_fd(),to.as_ptr())}!=0 {return Err(io::Error::last_os_error());}
        self.dir.sync_all()
    }
    pub fn restore(&self,id:&str)->io::Result<AlbumTask> {
        let name=task_name("task",id)?;let plain=Zeroizing::new(self.unseal(&name,&self.read(&name)?)?);
        let task:AlbumTask=serde_json::from_slice(&plain).map_err(|_|invalid())?;let s=task.snapshot();
        if s.task_id!=id || s.owner_id!=self.owner || s.executing_device!=self.device || task.lease().task()!=id {return Err(invalid());}
        Ok(task)
    }
    /// Internal output is immutable. A failed write may have created a partial file: do not retry blindly.
    fn write_output(&self,id:&str,operation:&str,digest:&str,data:&[u8],permit:crate::WritePermit<'_>)->io::Result<()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        if !permit.matches(id,operation,digest) || URL_SAFE_NO_PAD.encode(Sha256::digest(data))!=digest {return Err(invalid());}
        #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
        p08::isolated::handoff::record_export(self)?;
        let name=task_name("out",id)?;let sealed=self.seal(&name,data)?;let mut file=self.create(&name)?;
        file.write_all(&sealed)?;file.sync_all()?;self.dir.sync_all()
    }
    fn read_output(&self,id:&str)->io::Result<Vec<u8>> {let name=task_name("out",id)?;self.unseal(&name,&self.read(&name)?)}
    /// Only a call-scoped task permit can open a verified result for delivery.
    pub fn read_result(&self,id:&str,operation:&str,digest:&str,permit:crate::task::ReadPermit<'_>)->io::Result<Vec<u8>> {
        if !self.current() || !permit.allows_delivery() || !permit.matches(id,operation,digest) {return Err(invalid());}
        self.read_output(id)
    }
}

/// A native-only host bound to one task, operation, and immutable output.
/// The caller must establish user consent and OS directory authorization before construction.
pub struct NativeAlbumHost<'a> {
    vault:&'a NativeVault, policy:&'a crate::policy::Policy, scope:crate::policy::Scope,
    task:String, operation:String, data:Option<Zeroizing<Vec<u8>>>, digest:String, used:bool,
    recovery:Option<(&'a crate::services::RuntimeAccess<'a>,AlbumTask)>,
}
impl<'a> NativeAlbumHost<'a> {
    fn validate(vault:&NativeVault,policy:&crate::policy::Policy,scope:&crate::policy::Scope,task:&AlbumTask,operation:&str)->io::Result<String> {
        let state=task.snapshot();
        if state.task_id!=scope.task || state.owner_id!=vault.owner || state.executing_device!=vault.device ||
            scope.user!=vault.owner || scope.device!=vault.device || scope.page!="album" || scope.action!="export.write" ||
            scope.resource!="private-album" || !task.session_live() || operation.is_empty() || operation.len()>128 || !state.confirmed ||
            policy.authorize(scope).is_none() || !vault.current() {return Err(invalid());}
        task_name("out",&state.task_id)?;
        Ok(task.bound_preview_digest().ok_or_else(invalid)?.to_owned())
    }
    pub fn new(vault:&'a NativeVault,policy:&'a crate::policy::Policy,scope:crate::policy::Scope,task:&AlbumTask,operation:String,data:Vec<u8>)->io::Result<Self> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        let digest=Self::validate(vault,policy,&scope,task,&operation)?;
        if data.len()>MAX || !matches!(task.lease().write(),crate::handoff::Write::Ready) || URL_SAFE_NO_PAD.encode(Sha256::digest(&data))!=digest {return Err(invalid());}
        Ok(Self{vault,policy,scope,task:task.snapshot().task_id.clone(),operation,data:Some(Zeroizing::new(data)),digest,used:false,recovery:None})
    }
    /// Recovery needs no source data and never issues a write.
    pub fn recover(vault:&'a NativeVault,policy:&'a crate::policy::Policy,scope:crate::policy::Scope,task:&AlbumTask,operation:String,access:&'a crate::services::RuntimeAccess<'a>)->io::Result<Self> {
        if !access.permits_recovery(policy,task) {return Err(invalid());}
        let digest=Self::validate(vault,policy,&scope,task,&operation)?;
        if !matches!(task.lease().write(),crate::handoff::Write::Submitted{operation:pending,digest:expected,..} if pending==&operation && expected==&digest) {return Err(invalid());}
        Ok(Self{vault,policy,scope,task:task.snapshot().task_id.clone(),operation,data:None,digest,used:true,recovery:Some((access,task.clone()))})
    }
    pub fn digest(&self)->&str {&self.digest}
}
impl crate::task::AlbumTaskHost for NativeAlbumHost<'_> {
    fn checkpoint(&mut self,task:&AlbumTask)->Result<(),()> {
        if task.snapshot().task_id!=self.task || !self.recheck() {return Err(());}
        self.vault.checkpoint(task).map_err(|_|())
    }
    fn recheck(&mut self)->bool {self.vault.current() && self.policy.authorize(&self.scope).is_some() && self.recovery.as_ref().map_or(true,|(access,task)|access.permits_recovery(self.policy,task))}
    fn write_and_readback(&mut self,operation:&str,permit:crate::WritePermit<'_>)->Result<String,()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        if self.used || operation!=self.operation || !permit.matches(&self.task,operation,&self.digest) || !self.recheck() {return Err(());}
        self.used=true;let data=self.data.as_ref().ok_or(())?;
        self.vault.write_output(&self.task,operation,&self.digest,data,permit).map_err(|_|())?;
        #[cfg(all(debug_assertions, feature = "experimental-p08-fixture"))]
        p08::isolated::interrupt(self.vault, "output-synced");
        let data=Zeroizing::new(self.vault.read_output(&self.task).map_err(|_|())?);
        Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(data.as_slice())))
    }
    fn readback(&mut self,operation:&str,permit:crate::task::ReadPermit<'_>)->Result<Option<String>,()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        if self.recovery.is_none() || operation!=self.operation || !permit.matches(&self.task,operation,&self.digest) || !self.recheck() {return Err(());}
        match self.vault.read_output(&self.task) {
            Ok(data)=>{let data=Zeroizing::new(data);if !self.recheck(){return Err(());}Ok(Some(URL_SAFE_NO_PAD.encode(Sha256::digest(data.as_slice()))))},
            Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Snapshot,Status,WriteOutcome};
    use crate::policy::{Policy,Scope};
    use crate::task::AlbumTask;
    use crate::handoff::Lease;
    use base64::{engine::general_purpose::STANDARD,Engine as _};
    use std::os::unix::fs::PermissionsExt;
    const ID:&str="01234567-89ab-cdef-0123-456789abcdef";
    fn attempt_test_write(vault:&NativeVault,id:&str,data:&[u8])->io::Result<()> {
        use base64::{engine::general_purpose::URL_SAFE_NO_PAD,Engine as _};use sha2::{Digest,Sha256};
        let digest=URL_SAFE_NO_PAD.encode(Sha256::digest(data));let mut call=();
        let permit=crate::WritePermit::issue(&mut call,id,"test",&digest);
        vault.write_output(id,"test",&digest,data,permit)
    }
    fn scope(action:&str)->Scope {Scope{user:"user".into(),device:"device".into(),page:"album".into(),action:action.into(),task:ID.into(),resource:"private-album".into()}}
    fn rebind(vault:&NativeVault,policy:&mut Policy,task:&mut AlbumTask)->crate::handoff::Token {
        let mut session=scope("session.rebind");session.task=task.snapshot().task_id.clone();policy.grant(session.clone());
        let term=task.snapshot().term;let revision=task.snapshot().revision;
        task.rebind_view(policy,&session,term,revision,"view-reopened".into(),|t|vault.checkpoint(t).map_err(|_|())).unwrap()
    }
    struct Context { runtime:crate::services::AlbumRuntime, ticket:crate::services::AlbumTicket }
    impl Context {
        fn new(policy:&Policy,scope:&Scope,layout:&str)->Self {let mut runtime=crate::services::AlbumRuntime::new().unwrap();let ticket=runtime.activate(layout,policy,scope).unwrap();Self{runtime,ticket}}
        fn access(&self)->crate::services::RuntimeAccess<'_> {crate::services::RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket}}
        fn recover(&mut self,policy:&mut Policy,scope:&Scope) {let mut grant=scope.clone();grant.action="export.reconcile".into();policy.grant(grant.clone());self.ticket=self.runtime.activate_recovery("画册",policy,&grant).unwrap();}
    }
    fn prepared(vault:&NativeVault,policy:&mut Policy,confirm:&Scope,state:Snapshot,scheduler:&str,layout:&str,draft:&str)->(AlbumTask,Vec<u8>,Context) {
        use crate::agent::{built_in,Photo,Sort};
        let red=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
        let blue=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
        let photos:Vec<Photo<'_>>=(0..state.count).map(|i|Photo{data:if i%2==0 {&red} else {&blue},captured_at:i as i64}).collect();
        let mut read=confirm.clone();read.action="album.read".into();read.resource="fixture-source".into();policy.grant(read.clone());
        let agent=built_in("original-first",1).unwrap();let plan=agent.prepare(&photos,Sort::AgentDefault,policy,&read).unwrap();
        let count=state.count;let id=state.task_id.clone();
        let mut task=AlbumTask::new_planned(policy,confirm,state,Lease::new(id,"original-first".into(),scheduler.into()).unwrap(),count,draft.into(),plan).unwrap();
        let ctx=Context::new(policy,&read,layout);let token=task.lease().token();let preview=task.preview(policy,confirm,&read,1,1,&token,&photos,&crate::services::album_exporter(layout).unwrap(),&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        (task,preview,ctx)
    }
    fn repreview(vault:&NativeVault,policy:&Policy,confirm:&Scope,task:&mut AlbumTask,token:&crate::handoff::Token,ctx:&Context,layout:&str)->Vec<u8> {
        use crate::agent::Photo;
        let red=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
        let blue=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
        let photos:Vec<Photo<'_>>=(0..task.snapshot().count).map(|i|Photo{data:if i%2==0 {&red} else {&blue},captured_at:i as i64}).collect();
        let mut read=confirm.clone();read.action="album.read".into();read.resource="fixture-source".into();let revision=task.snapshot().revision;
        task.preview(policy,confirm,&read,1,revision,token,&photos,&crate::services::album_exporter(layout).unwrap(),&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap()
    }
    #[test]
    fn verified_delivery_rechecks_session_and_reopens_without_writing() {
        use crate::session::{Authority,Evidence,Session};use std::{cell::Cell,rc::Rc};
        struct Auth {scope:Scope,live:Rc<Cell<bool>>,version:u64}
        impl Authority for Auth {fn current(&mut self,scope:&Scope)->Option<Evidence> {
            if !self.live.get() || scope!=&self.scope {return None;}
            Some(Evidence{scope:scope.clone(),session_id:"synthetic".into(),grant_id:"grant".into(),grant_source:"test".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:self.version,trusted_version:self.version})
        }}
        let dir=std::env::temp_dir().join(format!("pawko-deliver-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[42;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let recovery=scope("export.reconcile");let mut policy=Policy::default();for g in [&confirm,&write,&recovery] {policy.grant(g.clone());}
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let old=task.lease().token();
        task.confirm(&policy,&confirm,1,2,&old,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();
        assert_eq!(task.execute(&policy,&write,1,3,&old,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);drop(host);
        ctx.recover(&mut policy,&recovery);let live=Rc::new(Cell::new(true));let mut auth=Auth{scope:recovery.clone(),live:live.clone(),version:1};let session=Session::bind(&mut auth,&recovery).unwrap();
        let rev=task.snapshot().revision;
        let result=task.deliver_result(&policy,&recovery,1,rev,&old,&ctx.access(),&session,&mut auth,|p|vault.read_result(ID,"op",&digest,p).map_err(|_|())).unwrap();assert_eq!(result.as_slice(),html);drop(result);
        assert!(task.deliver_result(&policy,&recovery,1,rev,&old,&ctx.access(),&session,&mut auth,|p|{let data=vault.read_result(ID,"op",&digest,p).map_err(|_|())?;live.set(false);Ok(data)}).is_err());
        assert!(task.deliver_result(&policy,&recovery,1,rev,&old,&ctx.access(),&session,&mut auth,|_|panic!("revoked read")).is_err());live.set(true);
        let mut restored=vault.restore(ID).unwrap();assert!(restored.deliver_result(&policy,&recovery,1,rev,&old,&ctx.access(),&session,&mut auth,|_|panic!("old session")).is_err());
        let current=rebind(&vault,&mut policy,&mut restored);let rev=restored.snapshot().revision;auth.version=2;
        assert!(restored.deliver_result(&policy,&recovery,1,rev,&current,&ctx.access(),&session,&mut auth,|_|panic!("old session after checkpoint")).is_err());
        let session=Session::bind(&mut auth,&recovery).unwrap();
        assert!(restored.deliver_result(&policy,&recovery,1,rev,&old,&ctx.access(),&session,&mut auth,|_|panic!("old token")).is_err());
        assert!(restored.deliver_result(&policy,&recovery,1,rev,&current,&ctx.access(),&session,&mut auth,|p|vault.read_result(ID,"wrong",&digest,p).map_err(|_|())).is_err());
        for _ in 0..2 {assert_eq!(restored.deliver_result(&policy,&recovery,1,rev,&current,&ctx.access(),&session,&mut auth,|p|vault.read_result(ID,"op",&digest,p).map_err(|_|())).unwrap().as_slice(),html);}
        assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        policy.revoke(&recovery);assert!(restored.deliver_result(&policy,&recovery,1,rev,&current,&ctx.access(),&session,&mut auth,|_|panic!("revoked policy read")).is_err());
        drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn cover_selection_is_checkpointed_and_survives_handoffs() {
        let dir=std::env::temp_dir().join(format!("pawko-cover-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[41;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let cover=scope("cover.select");let mut policy=Policy::default();
        for grant in [&confirm,&write,&cover] {policy.grant(grant.clone());}
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:1,count:2,confirmed:false,receipt:None};
        let (mut task,_,ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let old=task.lease().token();
        policy.revoke(&cover);
        assert_eq!(task.select_cover(&policy,&cover,1,2,&old,2,&ctx.access(),|_|panic!("unauthorized checkpoint")),Err(crate::task::TaskError::Denied));
        assert_eq!(vault.restore(ID).unwrap().snapshot().cover,1);assert!(vault.read_output(ID).is_err());
        policy.grant(cover.clone());
        task.select_cover(&policy,&cover,1,2,&old,2,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert!(task.preview_binding().is_none());assert!(task.confirm(&policy,&confirm,1,3,&old,&ctx.access(),|_|panic!("old preview" )).is_err());
        let agent=task.switch_agent(&policy,&confirm,1,3,"date-first".into(),1,|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert!(task.select_cover(&policy,&cover,1,4,&old,1,&ctx.access(),|_|panic!("old agent" )).is_err());
        let scheduler=task.switch_scheduler(&policy,&confirm,1,4,"priority".into(),1,|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert!(task.select_cover(&policy,&cover,1,5,&agent,1,&ctx.access(),|_|panic!("old scheduler" )).is_err());
        let mut restored=vault.restore(ID).unwrap();assert_eq!(restored.snapshot().cover,2);assert_eq!(restored.snapshot().status,Status::Review);assert!(!restored.snapshot().confirmed);assert_eq!(restored.progress(),2);assert_eq!(restored.draft(),"draft");
        assert!(restored.select_cover(&policy,&cover,1,5,&scheduler,1,&ctx.access(),|_|panic!("old session" )).is_err());
        let current=rebind(&vault,&mut policy,&mut restored);
        let html=repreview(&vault,&policy,&confirm,&mut restored,&current,&ctx,"画册");assert!(std::str::from_utf8(&html).unwrap().contains("封面 · 第 2 张"));
        let rev=restored.snapshot().revision;restored.confirm(&policy,&confirm,1,rev,&current,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let rev=restored.snapshot().revision;let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&restored,"cover-op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();
        assert_eq!(restored.execute(&policy,&write,1,rev,&current,"cover-op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn disabled_runtime_rejects_old_business_confirmation() {
        let dir=std::env::temp_dir().join(format!("pawko-runtime-regression-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[31;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let token=task.lease().token();
        let mut read=confirm.clone();read.action="album.read".into();read.resource="fixture-source".into();
        ctx.runtime.disable();
        assert!(!ctx.runtime.current(&ctx.ticket,&policy));
        assert!(task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).is_err());
        assert!(!dir.join(format!("out_{ID}")).exists());assert!(!task.snapshot().confirmed);
        let new_ticket=ctx.runtime.activate("画册",&policy,&read).unwrap();
        assert!(task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|_|Ok(())).is_err());
        ctx.ticket=new_ticket;assert_eq!(repreview(&vault,&policy,&confirm,&mut task,&token,&ctx,"画册"),html);
        task.confirm(&policy,&confirm,1,3,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();
        assert_eq!(task.execute(&policy,&write,1,4,&token,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn mock_auth_and_directory_regrant_do_not_replay_restricted_write() {
        use crate::{mock_auth::{MockAuth,Refusal,Response,Grant},task::{AlbumTaskHost,ReadPermit}};
        struct Guarded<'a> {inner:NativeAlbumHost<'a>,grant:Grant,policy:&'a Policy,scope:Scope,request:String}
        impl AlbumTaskHost for Guarded<'_> {
            fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{if !self.recheck(){return Err(());}self.inner.checkpoint(t)}
            fn recheck(&mut self)->bool {self.grant.current(self.policy,&self.scope,&self.request) && self.inner.recheck()}
            fn write_and_readback(&mut self,op:&str,permit:crate::WritePermit<'_>)->Result<String,()> {
                if !self.recheck() || op!=self.request {return Err(());}self.inner.write_and_readback(op,permit)
            }
            fn readback(&mut self,op:&str,permit:ReadPermit<'_>)->Result<Option<String>,()> {if !self.recheck(){return Err(());}self.inner.readback(op,permit)}
        }
        let dir=std::env::temp_dir().join(format!("pawko-mock-auth-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[29;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut other=scope("album.read");other.task="other".into();other.resource="other-source".into();
        let mut policy=Policy::default();for grant in [&confirm,&write,&other] {policy.grant(grant.clone());}
        let mut peer=crate::services::AlbumRuntime::new().unwrap();let peer_ticket=peer.activate("紧凑",&policy,&other).unwrap();
        let png=b"\x89PNG\r\n\x1a\nfixture";assert!(peer.render(&peer_ticket,&policy,&[png],1).is_ok());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let (mut task,html,ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let token=task.lease().token();
        task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut auth=MockAuth::default();
        for (id,response,expected) in [("missing",Response::Missing,Refusal::Missing),("timeout",Response::Timeout,Refusal::Timeout),("deny",Response::Denied,Refusal::Denied)] {
            assert_eq!(auth.challenge(&policy,&write,id,response).err(),Some(expected));
            assert!(!dir.join(format!("out_{ID}")).exists());assert!(peer.render(&peer_ticket,&policy,&[png],1).is_ok());
        }
        let old=auth.challenge(&policy,&write,"old-op",Response::Approved).unwrap();assert!(old.current(&policy,&write,"old-op"));
        policy.revoke(&write);assert!(!old.current(&policy,&write,"old-op"));
        assert_eq!(auth.challenge(&policy,&write,"approved-revoked",Response::Approved).err(),Some(Refusal::Directory));
        assert!(NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"old-op".into(),html.clone()).is_err());
        assert!(!dir.join(format!("out_{ID}")).exists());assert!(peer.render(&peer_ticket,&policy,&[png],1).is_ok());
        policy.grant(write.clone());assert!(!old.current(&policy,&write,"old-op"));
        assert_eq!(auth.challenge(&policy,&write,"old-op",Response::Approved).err(),Some(Refusal::Replay));
        for id in ["missing","timeout","deny","approved-revoked"] {assert_eq!(auth.challenge(&policy,&write,id,Response::Approved).err(),Some(Refusal::Replay));}
        assert!(!dir.join(format!("out_{ID}")).exists());
        let grant=auth.challenge(&policy,&write,"new-op",Response::Approved).unwrap();
        let inner=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"new-op".into(),html.clone()).unwrap();let digest=inner.digest().to_owned();
        let mut host=Guarded{inner,grant,policy:&policy,scope:write.clone(),request:"new-op".into()};
        assert_eq!(task.execute(&policy,&write,1,3,&token,"new-op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        assert_eq!(auth.challenge(&policy,&write,"new-op",Response::Approved).err(),Some(Refusal::Replay));
        drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn synthetic_authority_gates_encrypted_write_and_recovery() {
        use crate::{session::{Authority,Evidence,Session},task::AlbumTaskHost};
        struct Fixture(Option<Evidence>);
        impl Authority for Fixture {fn current(&mut self,_:&Scope)->Option<Evidence>{self.0.clone()}}
        struct Guarded<'a> {inner:NativeAlbumHost<'a>, session:Session, authority:&'a mut Fixture, scope:Scope, lose:bool, revoke_during_read:bool}
        impl AlbumTaskHost for Guarded<'_> {
            fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{if !self.recheck(){return Err(());} self.inner.checkpoint(t)}
            fn recheck(&mut self)->bool {self.session.recheck(self.authority,&self.scope).is_ok() && self.inner.recheck()}
            fn write_and_readback(&mut self,op:&str,p:crate::WritePermit<'_>)->Result<String,()> {
                if !self.recheck(){return Err(());} let result=self.inner.write_and_readback(op,p)?;if self.lose {Err(())} else {Ok(result)}
            }
            fn readback(&mut self,op:&str,permit:crate::task::ReadPermit<'_>)->Result<Option<String>,()>{
                if !self.recheck(){return Err(());} let result=self.inner.readback(op,permit)?;
                if self.revoke_during_read {self.authority.0=None;}
                if !self.recheck(){return Err(());} Ok(result)
            }
        }
        let dir=std::env::temp_dir().join(format!("pawko-authority-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let key=[11u8;32];let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let old=task.lease().token();
        task.confirm(&policy,&confirm,1,2,&old,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let evidence=Evidence{scope:write.clone(),session_id:"fixture-session".into(),grant_id:"fixture-grant".into(),grant_source:"fixture-only".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:1,trusted_version:1};
        let mut authority=Fixture(Some(evidence.clone()));let session=Session::bind(&mut authority,&write).unwrap();
        authority.0=None;assert!(session.recheck(&mut authority,&write).is_err());
        authority.0=Some(Evidence{checkpoint_version:1,trusted_version:2,..evidence.clone()});assert!(Session::bind(&mut authority,&write).is_err());
        let evidence=Evidence{grant_generation:2,..evidence};authority.0=Some(evidence.clone());assert!(session.recheck(&mut authority,&write).is_err());
        let session=Session::bind(&mut authority,&write).unwrap();let inner=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=inner.digest().to_owned();
        let mut host=Guarded{inner,session,authority:&mut authority,scope:write.clone(),lose:true,revoke_during_read:false};
        assert_eq!(task.execute(&policy,&write,1,3,&old,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Unknown);
        assert_eq!(vault.read_output(ID).unwrap(),html);drop(host);drop(vault);
        let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();let mut restored=vault.restore(ID).unwrap();
        let token=rebind(&vault,&mut policy,&mut restored);ctx.recover(&mut policy,&write);let session=Session::bind(&mut authority,&write).unwrap();
        let recovery_access=ctx.access();let inner=NativeAlbumHost::recover(&vault,&policy,write.clone(),&restored,"op".into(),&recovery_access).unwrap();let mut host=Guarded{inner,session,authority:&mut authority,scope:write.clone(),lose:false,revoke_during_read:false};
        assert_eq!(restored.reconcile(&policy,&write,1,4,&old,&ctx.access(),&mut host),WriteOutcome::Denied);
        host.authority.0=None;assert_eq!(restored.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Denied);
        host.authority.0=Some(Evidence{grant_generation:3,..evidence.clone()});assert_eq!(restored.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Denied);
        host.session=Session::bind(host.authority,&write).unwrap();host.revoke_during_read=true;
        assert_eq!(restored.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Unknown);
        assert!(matches!(restored.lease().write(),crate::handoff::Write::Submitted{..}));assert!(restored.snapshot().receipt.is_none());
        host.authority.0=Some(Evidence{grant_generation:4,..evidence});
        host.session=Session::bind(host.authority,&write).unwrap();host.revoke_during_read=false;
        assert_eq!(restored.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn encrypted_native_album_persists_reads_back_and_rejects_tampering() {
        let dir=std::env::temp_dir().join(format!("pawko-native-vault-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let key=[7u8;32];let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();
        assert!(NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).is_err());
        let victim=dir.join("victim");std::fs::write(&victim,b"untouched").unwrap();
        std::os::unix::fs::symlink("victim",dir.join(format!("out_{ID}"))).unwrap();
        assert!(attempt_test_write(&vault,ID,b"unexpected").is_err());assert_eq!(std::fs::read(&victim).unwrap(),b"untouched");
        std::fs::remove_file(dir.join(format!("out_{ID}"))).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let unbound=AlbumTask::new(&policy,&confirm,state.clone(),Lease::new(ID.into(),"original-first".into(),"round-robin".into()).unwrap(),2,"draft".into()).unwrap();
        assert!(NativeAlbumHost::new(&vault,&policy,write.clone(),&unbound,"op".into(),b"unbound".to_vec()).is_err());
        let (mut task,html,ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","紧凑","private draft");let token=task.lease().token();
        let old=task.clone();
        task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert!(vault.checkpoint(&old).is_err());assert!(vault.restore(ID).unwrap().snapshot().confirmed);
        assert!(NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),b"different preview".to_vec()).is_err());
        assert!(!dir.join(format!("out_{ID}")).exists());
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();
        std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o500)).unwrap();
        assert_eq!(task.execute(&policy,&write,1,3,&token,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Unknown);
        assert!(!dir.join(format!("out_{ID}")).exists());
        std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();drop(host);
        task=vault.restore(ID).unwrap();let token=rebind(&vault,&mut policy,&mut task);
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();
        assert_eq!(task.execute(&policy,&write,1,4,&token,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Denied);
        assert!(!dir.join(format!("out_{ID}")).exists());drop(host);
        task.reopen_review(&policy,&confirm,1,4,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert_eq!(repreview(&vault,&policy,&confirm,&mut task,&token,&ctx,"紧凑"),html);
        task.confirm(&policy,&confirm,1,6,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();
        assert_eq!(task.execute(&policy,&write,1,7,&token,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),html);assert_eq!(vault.restore(ID).unwrap().snapshot().status,Status::Done);
        let ciphertext=std::fs::read(dir.join(format!("out_{ID}"))).unwrap();assert!(!ciphertext.windows(15).any(|w|w==b"<!doctype html>"));
        let state_cipher=std::fs::read(dir.join(format!("task_{ID}"))).unwrap();assert!(!state_cipher.windows(13).any(|w|w==b"private draft"));
        assert!(attempt_test_write(&vault,ID,b"different").is_err());assert!(vault.checkpoint(&old).is_err());drop(host);drop(vault);
        let reopened=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();
        assert_eq!(reopened.restore(ID).unwrap().snapshot().receipt.as_ref().unwrap().digest,digest);
        assert_eq!(reopened.read_output(ID).unwrap(),html);drop(reopened);
        let wrong=NativeVault::open(File::open(&dir).unwrap(),[8u8;32],"user".into(),"device".into()).unwrap();assert!(wrong.restore(ID).is_err());drop(wrong);
        let wrong_owner=NativeVault::open(File::open(&dir).unwrap(),key,"other".into(),"device".into()).unwrap();assert!(wrong_owner.restore(ID).is_err());drop(wrong_owner);
        let path=dir.join(format!("task_{ID}"));let mut bytes=std::fs::read(&path).unwrap();let last=bytes.len()-1;bytes[last]^=1;std::fs::write(&path,bytes).unwrap();
        let tampered=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();assert!(tampered.restore(ID).is_err());drop(tampered);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn encrypted_output_is_reconciled_after_lost_write_result() {
        use crate::task::AlbumTaskHost;
        struct Lost<'a>(NativeAlbumHost<'a>);
        impl AlbumTaskHost for Lost<'_> {
            fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{self.0.checkpoint(t)}
            fn recheck(&mut self)->bool{self.0.recheck()}
            fn write_and_readback(&mut self,op:&str,permit:crate::WritePermit<'_>)->Result<String,()>{let _=self.0.write_and_readback(op,permit)?;Err(())}
            fn readback(&mut self,op:&str,permit:crate::task::ReadPermit<'_>)->Result<Option<String>,()>{
                if !self.recheck(){return Err(());} let result=self.0.readback(op,permit)?;if !self.recheck(){return Err(());} Ok(result)
            }
        }
        let dir=std::env::temp_dir().join(format!("pawko-native-lost-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let key=[9u8;32];let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:1,count:1,confirmed:false,receipt:None};
        let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let token=task.lease().token();
        task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        use crate::scheduler::{built_in,Candidate};
        let mut first=built_in("round-robin",1).unwrap();assert_eq!(first.choose(&[Candidate{task:&task,priority:1}]),Some(0));
        let host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();let mut lost=Lost(host);
        assert_eq!(task.execute(&policy,&write,1,3,&token,"op",&digest,&ctx.access(),&mut lost),WriteOutcome::Unknown);
        assert_eq!(vault.read_output(ID).unwrap(),html);drop(lost);drop(vault);
        let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();let mut restored=vault.restore(ID).unwrap();
        let old=restored.lease().token();let _fresh=rebind(&vault,&mut policy,&mut restored);
        let token=restored.switch_scheduler(&policy,&write,1,4,"priority".into(),1,|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut next=built_in("priority",1).unwrap();assert_eq!(next.choose(&[Candidate{task:&restored,priority:1}]),None);
        let mut source=confirm.clone();source.action="album.read".into();source.resource="fixture-source".into();policy.revoke(&source);
        assert!(NativeAlbumHost::recover(&vault,&policy,write.clone(),&restored,"op".into(),&ctx.access()).is_err());
        ctx.recover(&mut policy,&write);let recovery_access=ctx.access();let mut host=NativeAlbumHost::recover(&vault,&policy,write.clone(),&restored,"op".into(),&recovery_access).unwrap();
        assert_eq!(restored.reconcile(&policy,&write,1,5,&old,&ctx.access(),&mut host),WriteOutcome::Denied);
        assert_eq!(restored.reconcile(&policy,&write,1,5,&token,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(restored.snapshot().receipt.as_ref().unwrap().digest,digest);
        assert!(attempt_test_write(&vault,ID,b"second").is_err());drop(host);drop(vault);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn encrypted_checkpoint_reported_error_requires_recovery() {
        use crate::task::AlbumTaskHost;
        struct LostCheckpoint<'a> { inner:NativeAlbumHost<'a>, fail_done:bool }
        impl AlbumTaskHost for LostCheckpoint<'_> {
            fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()> {
                self.inner.checkpoint(t)?;
                if (t.snapshot().status==Status::Done)==self.fail_done {Err(())} else {Ok(())}
            }
            fn recheck(&mut self)->bool {self.inner.recheck()}
            fn write_and_readback(&mut self,op:&str,permit:crate::WritePermit<'_>)->Result<String,()> {self.inner.write_and_readback(op,permit)}
            fn readback(&mut self,op:&str,permit:crate::task::ReadPermit<'_>)->Result<Option<String>,()> {self.inner.readback(op,permit)}
        }
        for fail_done in [false,true] {
            let dir=std::env::temp_dir().join(format!("pawko-native-checkpoint-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),fail_done));
            std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
            let key=[5u8;32];let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();
            let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
            let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:1,count:1,confirmed:false,receipt:None};
            let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let token=task.lease().token();
            task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
            let inner=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=inner.digest().to_owned();let mut host=LostCheckpoint{inner,fail_done};
            assert_eq!(task.execute(&policy,&write,1,3,&token,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Unknown);
            drop(host);drop(vault);
            let vault=NativeVault::open(File::open(&dir).unwrap(),key,"user".into(),"device".into()).unwrap();let mut restored=vault.restore(ID).unwrap();
            if fail_done {
                assert_eq!(restored.snapshot().status,Status::Done);assert_eq!(restored.snapshot().receipt.as_ref().unwrap().digest,digest);assert_eq!(vault.read_output(ID).unwrap(),html);
            } else {
                let token=rebind(&vault,&mut policy,&mut restored);ctx.recover(&mut policy,&write);let recovery_access=ctx.access();let mut host=NativeAlbumHost::recover(&vault,&policy,write.clone(),&restored,"op".into(),&recovery_access).unwrap();
                assert_eq!(restored.reconcile(&policy,&write,1,4,&token,&ctx.access(),&mut host),WriteOutcome::Unknown);assert!(vault.read_output(ID).is_err());
            }
            drop(vault);std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn built_in_schedulers_select_real_encrypted_album_writes() {
        use crate::scheduler::{built_in,Candidate};
        const SECOND:&str="01234567-89ab-cdef-0123-456789abcdee";
        for priority_first in [false,true] {
            let dir=std::env::temp_dir().join(format!("pawko-native-scheduler-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),priority_first));
            std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
            let vault=NativeVault::open(File::open(&dir).unwrap(),[6u8;32],"user".into(),"device".into()).unwrap();
            let mut policy=Policy::default();let confirm_a=scope("export.confirm");let write_a=scope("export.write");
            let mut confirm_b=confirm_a.clone();confirm_b.task=SECOND.into();let mut write_b=write_a.clone();write_b.task=SECOND.into();
            for grant in [&confirm_a,&write_a,&confirm_b,&write_b] {policy.grant(grant.clone());}
            let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:1,count:1,confirmed:false,receipt:None};
            let mut other=state.clone();other.task_id=SECOND.into();
            let scheduler_name=if priority_first {"priority"} else {"round-robin"};
            let (mut a,html_a,ctx_a)=prepared(&vault,&mut policy,&confirm_a,state,scheduler_name,"画册","a");
            let (mut b,html_b,ctx_b)=prepared(&vault,&mut policy,&confirm_b,other,scheduler_name,"紧凑","b");
            let ta=a.lease().token();let tb=b.lease().token();
            a.confirm(&policy,&confirm_a,1,2,&ta,&ctx_a.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();b.confirm(&policy,&confirm_b,1,2,&tb,&ctx_b.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
            let mut host_a=NativeAlbumHost::new(&vault,&policy,write_a.clone(),&a,"op-a".into(),html_a.clone()).unwrap();let da=host_a.digest().to_owned();
            let mut host_b=NativeAlbumHost::new(&vault,&policy,write_b.clone(),&b,"op-b".into(),html_b.clone()).unwrap();let db=host_b.digest().to_owned();
            let mut scheduler=built_in(if priority_first {"priority"} else {"round-robin"},1).unwrap();
            for step in 0..2 {
                let selected=scheduler.choose(&[Candidate{task:&a,priority:1},Candidate{task:&b,priority:9}]).unwrap();assert_eq!(selected,if priority_first {1-step}else{step});
                if selected==0 {assert_eq!(a.execute(&policy,&write_a,1,3,&ta,"op-a",&da,&ctx_a.access(),&mut host_a),WriteOutcome::Written);}
                else {assert_eq!(b.execute(&policy,&write_b,1,3,&tb,"op-b",&db,&ctx_b.access(),&mut host_b),WriteOutcome::Written);}
            }
            assert_eq!(vault.read_output(ID).unwrap(),html_a);assert_eq!(vault.read_output(SECOND).unwrap(),html_b);
            assert_eq!(scheduler.choose(&[Candidate{task:&a,priority:1},Candidate{task:&b,priority:9}]),None);
            drop(host_a);drop(host_b);drop(vault);std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn built_in_agents_preserve_reviewed_photo_plan_through_encrypted_export() {
        use crate::agent::{built_in,Photo,Sort};
        const SECOND:&str="01234567-89ab-cdef-0123-456789abcdee";
        let dir=std::env::temp_dir().join(format!("pawko-native-agents-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[4u8;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut read=scope("album.read");read.resource="source".into();
        let mut confirm_b=confirm.clone();confirm_b.task=SECOND.into();let mut write_b=write.clone();write_b.task=SECOND.into();let mut read_b=read.clone();read_b.task=SECOND.into();
        let mut policy=Policy::default();for grant in [&confirm,&write,&read,&confirm_b,&write_b,&read_b] {policy.grant(grant.clone());}
        let red=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC").unwrap();
        let blue=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC").unwrap();
        let green=STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNg+M8AAAICAQB7CYF4AAAAAElFTkSuQmCC").unwrap();
        let photos=[Photo{data:&red,captured_at:300},Photo{data:&blue,captured_at:200},Photo{data:&green,captured_at:100}];
        let first=built_in("original-first",1).unwrap();let next=built_in("date-first",1).unwrap();
        let first_plan=first.prepare(&photos,Sort::AgentDefault,&policy,&read).unwrap();let date_plan=next.prepare(&photos,Sort::AgentDefault,&policy,&read).unwrap();
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:3,confirmed:false,receipt:None};
        let lease=Lease::new(ID.into(),"original-first".into(),"round-robin".into()).unwrap();
        let mut task=AlbumTask::new_planned(&policy,&confirm,state.clone(),lease,3,"unsent draft".into(),first_plan).unwrap();let old=task.lease().token();
        let ctx=Context::new(&policy,&read,"画册");let ctx_b=Context::new(&policy,&read_b,"画册");let binding=crate::services::album_exporter("画册").unwrap();let expected_preview=first.resume(&task,&photos,&binding,&policy,&read,&old,&ctx.access()).unwrap();
        vault.checkpoint(&task).unwrap();
        let preview=task.preview(&policy,&confirm,&read,1,1,&old,&photos,&binding,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();assert_eq!(preview,expected_preview);
        let alternative=AlbumTask::new_planned(&policy,&confirm,state,Lease::new(ID.into(),"date-first".into(),"round-robin".into()).unwrap(),3,"draft".into(),date_plan).unwrap();
        let alt=next.resume(&alternative,&photos,&binding,&policy,&read,&alternative.lease().token(),&ctx.access()).unwrap();assert_ne!(preview,alt);
        let current=task.switch_agent(&policy,&confirm,1,2,"date-first".into(),1,|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        assert!(next.resume(&task,&photos,&binding,&policy,&read,&old,&ctx.access()).is_err());
        assert_eq!(next.resume(&task,&photos,&binding,&policy,&read,&current,&ctx.access()).unwrap(),preview);
        assert_eq!(task.snapshot().cover,2);assert_eq!(task.progress(),3);assert_eq!(task.draft(),"unsent draft");
        task.confirm(&policy,&confirm,1,3,&current,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),preview.clone()).unwrap();let digest=host.digest().to_owned();
        assert_eq!(task.execute(&policy,&write,1,4,&current,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(vault.read_output(ID).unwrap(),preview);assert!(attempt_test_write(&vault,ID,b"duplicate").is_err());
        let restored=vault.restore(ID).unwrap();assert_eq!(restored.snapshot().cover,2);assert_eq!(restored.draft(),"unsent draft");assert_eq!(restored.plan().unwrap().order(),&[0,1,2]);
        let mut state_b=alternative.snapshot().clone();state_b.task_id=SECOND.into();
        let plan_b=next.prepare(&photos,Sort::AgentDefault,&policy,&read_b).unwrap();
        let mut task_b=AlbumTask::new_planned(&policy,&confirm_b,state_b,Lease::new(SECOND.into(),"date-first".into(),"round-robin".into()).unwrap(),3,"other draft".into(),plan_b).unwrap();let token_b=task_b.lease().token();
        let preview_b=task_b.preview(&policy,&confirm_b,&read_b,1,1,&token_b,&photos,&binding,&ctx_b.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();assert_eq!(preview_b,alt);
        task_b.confirm(&policy,&confirm_b,1,2,&token_b,&ctx_b.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let mut host_b=NativeAlbumHost::new(&vault,&policy,write_b.clone(),&task_b,"op-b".into(),preview_b.clone()).unwrap();let digest_b=host_b.digest().to_owned();
        assert_eq!(task_b.execute(&policy,&write_b,1,3,&token_b,"op-b",&digest_b,&ctx_b.access(),&mut host_b),WriteOutcome::Written);
        assert_eq!(vault.read_output(SECOND).unwrap(),preview_b);assert!(attempt_test_write(&vault,SECOND,b"duplicate").is_err());
        drop(host_b);drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dialogue_agents_handoff_while_interview_text_continues() {
        let dir=std::env::temp_dir().join(format!("pawko-dialogue-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let vault=NativeVault::open(File::open(&dir).unwrap(),[12u8;32],"user".into(),"device".into()).unwrap();
        let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
        let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
        let (mut task,html,mut ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","旅途草稿");let old=task.lease().token();
        let first=crate::agent::built_in("original-first",1).unwrap();let second=crate::agent::built_in("date-first",1).unwrap();
        let first_answer=first.respond(&task,&policy,&confirm,&old,"草稿和确认步骤？").unwrap();assert!(first_answer.contains("旅途草稿"));
        assert!(first.respond(&task,&policy,&confirm,&old,"封面是哪张？").unwrap().contains("第 2 张"));
        use crate::interview::{Append,Interview,fixtures::{FileStore,scopes}};use std::sync::Arc;
        let (iw,ir)=scopes();let mut ip=Policy::default();ip.grant(iw.clone());ip.grant(ir.clone());let ip=Arc::new(ip);
        let transcript_path=dir.join("interview.json");let session=Arc::new(Interview::open(&ip,iw.clone(),Box::new(FileStore{path:transcript_path.clone()})).unwrap());
        let (a_tx,a_rx)=std::sync::mpsc::channel::<(&'static str,u64,&'static str)>();let (a_ack,a_done)=std::sync::mpsc::channel();
        let a_session=Arc::clone(&session);let a_policy=Arc::clone(&ip);
        let a=std::thread::spawn(move||while let Ok((id,n,text))=a_rx.recv(){a_ack.send(a_session.append(&a_policy,id,"a",n,text)).unwrap();});
        let (b_tx,b_rx)=std::sync::mpsc::channel::<(&'static str,u64,&'static str)>();let (b_ack,b_done)=std::sync::mpsc::channel();
        let b_session=Arc::clone(&session);let b_policy=Arc::clone(&ip);
        let b=std::thread::spawn(move||while let Ok((id,n,text))=b_rx.recv(){b_ack.send(b_session.append(&b_policy,id,"b",n,text)).unwrap();});
        a_tx.send(("a1",1,"访谈第一段")).unwrap();assert_eq!(a_done.recv().unwrap(),Ok(Append::Committed(1)));
        let current=task.switch_agent(&policy,&confirm,1,2,"date-first".into(),1,|t|{
            b_tx.send(("b1",1,"访谈第二段")).unwrap();assert_eq!(b_done.recv().unwrap(),Ok(Append::Committed(2)));
            vault.checkpoint(t).map_err(|_|())
        }).unwrap();
        assert!(first.respond(&task,&policy,&confirm,&old,"确认导出").is_err());
        assert_eq!(task.confirm(&policy,&confirm,1,3,&old,&ctx.access(),|_|Ok(())),Err(crate::task::TaskError::Stale));
        assert!(!dir.join(format!("out_{ID}")).exists());
        let answer=second.respond(&task,&policy,&confirm,&current,"草稿和确认步骤？").unwrap();
        assert_ne!(first_answer,answer);assert!(answer.contains("第 2 张") && answer.contains("旅途草稿") && answer.contains("待确认"));
        let mut read=confirm.clone();read.action="album.read".into();read.resource="fixture-source".into();policy.revoke(&read);
        assert!(second.respond(&task,&policy,&confirm,&current,"草稿").is_err());policy.grant(read.clone());
        assert_eq!(task.confirm(&policy,&confirm,1,3,&current,&ctx.access(),|_|Ok(())),Err(crate::task::TaskError::Denied));
        assert!(!dir.join(format!("out_{ID}")).exists());
        ctx.ticket=ctx.runtime.activate("画册",&policy,&read).unwrap();
        assert_eq!(repreview(&vault,&policy,&confirm,&mut task,&current,&ctx,"画册"),html);
        assert_eq!(task.progress(),2);assert_eq!(task.resource(),"private-album");assert_eq!(task.snapshot().cover,2);assert!(!task.snapshot().confirmed);
        task.confirm(&policy,&confirm,1,4,&current,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        a_tx.send(("a2",2,"访谈第三段")).unwrap();assert_eq!(a_done.recv().unwrap(),Ok(Append::Committed(3)));
        let mut host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html.clone()).unwrap();let digest=host.digest().to_owned();
        assert_eq!(task.execute(&policy,&write,1,5,&current,"op",&digest,&ctx.access(),&mut host),WriteOutcome::Written);
        drop(a_tx);drop(b_tx);a.join().unwrap();b.join().unwrap();assert_eq!(vault.read_output(ID).unwrap(),html);
        let saved=session.transcript(&ip,&ir).unwrap();assert_eq!(saved.events().iter().map(|e|e.text.as_str()).collect::<Vec<_>>(),["访谈第一段","访谈第二段","访谈第三段"]);drop(session);
        let reopened=Interview::open(&ip,iw,Box::new(FileStore{path:transcript_path})).unwrap();assert_eq!(reopened.transcript(&ip,&ir).unwrap(),saved);
        assert_eq!(reopened.append(&ip,"b1","b",1,"访谈第二段"),Ok(Append::Duplicate(2)));drop(reopened);
        assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        assert!(attempt_test_write(&vault,ID,b"late").is_err());drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn native_process_exit_after_album_write() {
        use crate::task::AlbumTaskHost;
        use crate::session::{Authority,Evidence,Session};
        struct Fixture(Option<Evidence>);
        impl Authority for Fixture {fn current(&mut self,_:&Scope)->Option<Evidence>{self.0.clone()}}
        fn authority(scope:&Scope)->Fixture {Fixture(Some(Evidence{scope:scope.clone(),session_id:"fixture-session".into(),grant_id:"fixture-grant".into(),grant_source:"fixture-only".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:1,trusted_version:1}))}
        struct ExitAfterWrite<'a>(NativeAlbumHost<'a>,Session,Fixture,Scope,bool);
        impl AlbumTaskHost for ExitAfterWrite<'_> {
            fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{if !self.recheck(){return Err(());}self.0.checkpoint(t)}
            fn recheck(&mut self)->bool{self.1.recheck(&mut self.2,&self.3).is_ok() && self.0.recheck()}
            fn write_and_readback(&mut self,op:&str,permit:crate::WritePermit<'_>)->Result<String,()>{
                if !self.recheck(){return Err(());}
                let _=self.0.write_and_readback(op,permit)?;
                std::process::exit(0)
            }
            fn readback(&mut self,op:&str,permit:crate::task::ReadPermit<'_>)->Result<Option<String>,()>{
                if !self.recheck(){return Err(());} let result=self.0.readback(op,permit)?;
                if self.4 {self.2.0=None;}
                if !self.recheck(){return Err(());} Ok(result)
            }
        }
        struct DeniedHost {reads:usize,writes:usize}
        impl AlbumTaskHost for DeniedHost {
            fn checkpoint(&mut self,_:&AlbumTask)->Result<(),()>{panic!("unauthorized checkpoint")}
            fn recheck(&mut self)->bool {true}
            fn write_and_readback(&mut self,_:&str,_:crate::WritePermit<'_>)->Result<String,()>{self.writes+=1;Err(())}
            fn readback(&mut self,_:&str,_:crate::task::ReadPermit<'_>)->Result<Option<String>,()>{self.reads+=1;Err(())}
        }
        const ENV:&str="PAWKO_NATIVE_CRASH_FIXTURE";const PARENT:&str="PAWKO_NATIVE_CRASH_PARENT";
        if let Some(root)=std::env::var_os(ENV) {
            let root=std::path::PathBuf::from(root);let parent=std::env::var(PARENT).unwrap().parse::<u32>().unwrap();
            assert_eq!(parent,unsafe{libc::getppid()} as u32);assert_eq!(root.parent(),Some(std::env::temp_dir().as_path()));
            assert!(root.file_name().unwrap().to_string_lossy().starts_with(&format!("pawko-native-process-{parent}-")));
            assert!(std::fs::read_dir(&root).unwrap().next().is_none());
            let vault=NativeVault::open(File::open(root).unwrap(),[3u8;32],"user".into(),"device".into()).unwrap();
            let confirm=scope("export.confirm");let write=scope("export.write");let mut policy=Policy::default();policy.grant(confirm.clone());policy.grant(write.clone());
            let state=Snapshot{task_id:ID.into(),owner_id:"user".into(),executing_device:"device".into(),term:1,revision:1,view_id:"view".into(),status:Status::Review,cover:2,count:2,confirmed:false,receipt:None};
            let (mut task,html,ctx)=prepared(&vault,&mut policy,&confirm,state,"round-robin","画册","draft");let token=task.lease().token();
            task.confirm(&policy,&confirm,1,2,&token,&ctx.access(),|t|vault.checkpoint(t).map_err(|_|())).unwrap();
            assert_eq!(crate::scheduler::built_in("round-robin",1).unwrap().choose(&[crate::scheduler::Candidate{task:&task,priority:1}]),Some(0));
            let host=NativeAlbumHost::new(&vault,&policy,write.clone(),&task,"op".into(),html).unwrap();let digest=host.digest().to_owned();
            let mut fixture=authority(&write);let session=Session::bind(&mut fixture,&write).unwrap();let mut exit=ExitAfterWrite(host,session,fixture,write.clone(),false);
            let _=task.execute(&policy,&write,1,3,&token,"op",&digest,&ctx.access(),&mut exit);
            panic!("write callback did not exit");
        }
        let dir=std::env::temp_dir().join(format!("pawko-native-process-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();std::fs::set_permissions(&dir,std::fs::Permissions::from_mode(0o700)).unwrap();
        let status=std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact","vault::tests::native_process_exit_after_album_write"]).env(ENV,&dir).env(PARENT,std::process::id().to_string()).status().unwrap();assert!(status.success());
        let vault=NativeVault::open(File::open(&dir).unwrap(),[3u8;32],"user".into(),"device".into()).unwrap();
        let mut task=vault.restore(ID).unwrap();assert!(matches!(task.lease().write(),crate::handoff::Write::Submitted{..}));
        let old=task.lease().token();let write=scope("export.write");let mut policy=Policy::default();policy.grant(write.clone());let fresh=rebind(&vault,&mut policy,&mut task);
        let mut source=scope("album.read");source.resource="fixture-source".into();assert!(policy.authorize(&source).is_none());
        let current=task.switch_scheduler(&policy,&write,1,4,"priority".into(),1,|t|vault.checkpoint(t).map_err(|_|())).unwrap();
        let digest=match task.lease().write(){crate::handoff::Write::Submitted{operation,digest,..} if operation=="op"=>digest.clone(),_=>panic!("missing submission")};
        let mut delayed=task.lease().clone();
        for token in [&old,&old,&fresh] {assert_eq!(delayed.verified(token,"op",digest.clone()),Err(crate::handoff::Error::Stale));}
        assert!(matches!(task.lease().write(),crate::handoff::Write::Submitted{..}));
        assert_eq!(task.lease().check_dispatch(&current,"op"),Err(crate::handoff::Error::Stale));
        assert_eq!(crate::scheduler::built_in("priority",1).unwrap().choose(&[crate::scheduler::Candidate{task:&task,priority:1}]),None);
        let encrypted_before=std::fs::read(dir.join(format!("out_{ID}"))).unwrap();
        policy.grant(source.clone());let mut probe_runtime=crate::services::AlbumRuntime::new().unwrap();
        let probe_ticket=probe_runtime.activate("画册",&policy,&source).unwrap();let probe_access=crate::services::RuntimeAccess{runtime:&probe_runtime,ticket:&probe_ticket};
        let mut denied=DeniedHost{reads:0,writes:0};
        for token in [&old,&old,&fresh] {assert_eq!(task.execute(&policy,&write,1,5,token,"op",&digest,&probe_access,&mut denied),WriteOutcome::Denied);}
        assert_eq!((denied.reads,denied.writes),(0,0));assert_eq!(std::fs::read(dir.join(format!("out_{ID}"))).unwrap(),encrypted_before);
        policy.revoke(&source);assert!(policy.authorize(&source).is_none());
        let mut recovery_scope=write.clone();recovery_scope.action="export.reconcile".into();policy.grant(recovery_scope.clone());let mut runtime=crate::services::AlbumRuntime::new().unwrap();let ticket=runtime.activate_recovery("画册",&policy,&recovery_scope).unwrap();let ctx=Context{runtime,ticket};
        policy.revoke(&recovery_scope);
        assert_eq!(task.reconcile(&policy,&write,1,5,&current,&ctx.access(),&mut denied),WriteOutcome::Denied);
        assert_eq!(task.execute(&policy,&write,1,5,&old,"op",&digest,&ctx.access(),&mut denied),WriteOutcome::Denied);
        assert_eq!((denied.reads,denied.writes),(0,0));assert!(task.snapshot().receipt.is_none());
        policy.grant(recovery_scope.clone());
        assert_eq!(task.reconcile(&policy,&write,1,5,&current,&ctx.access(),&mut denied),WriteOutcome::Denied);
        let mut ctx=ctx;ctx.ticket=ctx.runtime.activate_recovery("画册",&policy,&recovery_scope).unwrap();
        let mut fixture=authority(&write);let session=Session::bind(&mut fixture,&write).unwrap();assert!(session.recheck(&mut fixture,&write).is_ok());
        let recovery_access=ctx.access();let inner=NativeAlbumHost::recover(&vault,&policy,write.clone(),&task,"op".into(),&recovery_access).unwrap();
        let mut host=ExitAfterWrite(inner,session,fixture,write.clone(),true);
        assert_eq!(task.reconcile(&policy,&write,1,5,&old,&ctx.access(),&mut host),WriteOutcome::Denied);
        assert_eq!(task.reconcile(&policy,&write,1,5,&current,&ctx.access(),&mut host),WriteOutcome::Unknown);
        assert!(task.snapshot().receipt.is_none());assert!(matches!(task.lease().write(),crate::handoff::Write::Submitted{..}));
        let mut evidence=authority(&write).0.unwrap();evidence.grant_generation=2;host.2.0=Some(evidence);
        assert!(host.1.recheck(&mut host.2,&write).is_err());host.1=Session::bind(&mut host.2,&write).unwrap();host.4=false;
        assert_eq!(task.reconcile(&policy,&write,1,5,&current,&ctx.access(),&mut host),WriteOutcome::Written);
        assert_eq!(task.reconcile(&policy,&write,1,6,&current,&ctx.access(),&mut host),WriteOutcome::Denied);
        assert_eq!(task.lease().clone().verified(&old,"op",digest.clone()),Err(crate::handoff::Error::Stale));
        assert_eq!(task.lease().clone().verified(&current,"op",digest.clone()),Err(crate::handoff::Error::Complete));
        assert!(policy.authorize(&source).is_none());
        assert_eq!(std::fs::read(dir.join(format!("out_{ID}"))).unwrap(),encrypted_before);
        let data=vault.read_output(ID).unwrap();let html=std::str::from_utf8(&data).unwrap();
        assert!(html.contains("封面 · 第 2 张") && html.contains("<figcaption>旅行 · 1</figcaption>") && html.contains("<figcaption>旅行 · 2</figcaption>"));
        assert!(html.find("alt=\"第 2 张\"").unwrap()<html.find("alt=\"第 1 张\"").unwrap());
        assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count(),1);
        assert!(attempt_test_write(&vault,ID,b"again").is_err());drop(host);drop(vault);std::fs::remove_dir_all(dir).unwrap();
    }

}
