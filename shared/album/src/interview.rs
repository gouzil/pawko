//! Ordered synthetic transcript contract. The trusted host owns authorized persistence.
use std::{collections::{HashMap,HashSet},sync::Mutex};
use serde::{Deserialize,Serialize};
use crate::policy::{Permit,Policy,Scope};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {user:String,device:String,task:String,resource:String}
impl Identity {
    fn matches(&self,scope:&Scope)->bool {self.user==scope.user && self.device==scope.device && self.task==scope.task && self.resource==scope.resource}
    fn from_scope(scope:&Scope)->Self {Self{user:scope.user.clone(),device:scope.device.clone(),task:scope.task.clone(),resource:scope.resource.clone()}}
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {pub order:u64,pub id:String,pub stream:String,pub source_order:u64,pub text:String}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Phase {Accepting,Paused,Finished}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transcript {identity:Identity,revision:u64,phase:Phase,events:Vec<Segment>}
impl Transcript {
    pub fn events(&self)->&[Segment] {&self.events}
    pub fn revision(&self)->u64 {self.revision}
    pub fn phase(&self)->Phase {self.phase}
    #[cfg(any(test,feature="experimental-native-vault"))]
    pub(crate) fn bound_to(&self,scope:&Scope)->bool {self.identity.matches(scope) && self.valid()}
    fn valid(&self)->bool {
        if self.events.len()>4096 || self.revision<self.events.len() as u64 || self.revision>9_007_199_254_740_991 {return false;}
        let mut ids=HashSet::new();let mut streams=HashMap::<&str,u64>::new();let mut bytes=0usize;
        for (index,e) in self.events.iter().enumerate() {
            if e.order!=index as u64+1 || e.id.is_empty() || e.id.len()>256 || e.stream.is_empty() || e.stream.len()>256 || e.text.is_empty() || e.text.len()>4096 || !ids.insert(e.id.as_str()) {return false;}
            bytes=match bytes.checked_add(e.text.len()) {Some(n) if n<=4*1024*1024=>n,_=>return false};
            let expected=streams.entry(&e.stream).or_insert(0);*expected+=1;if e.source_order!=*expected {return false;}
        }true
    }
}
/// A trusted store must authenticate the session, prevent rollback and atomically
/// compare the expected revision and persist the full next transcript.
/// An error includes a committed-but-unacknowledged outcome.
pub trait Store:Send {
    fn load(&mut self)->Result<Option<Transcript>,()>;
    fn commit(&mut self,expected:u64,next:&Transcript)->Result<(),()>;
}
#[derive(Debug,PartialEq,Eq)]
pub enum Error {Denied,Invalid,OutOfOrder,Conflict,Unknown,Blocked}
#[derive(Debug,PartialEq,Eq)]
pub enum Append {Committed(u64),Duplicate(u64)}
struct State {scope:Scope,permit:Permit,transcript:Transcript,store:Box<dyn Store>,blocked:bool}
/// One mutex serializes concurrent producers, authorization and persistence.
pub struct Interview {state:Mutex<State>}
impl Interview {
    pub fn open(policy:&Policy,scope:Scope,mut store:Box<dyn Store>)->Result<Self,Error> {
        if scope.page!="interview" || scope.action!="transcript.write" || [&scope.user,&scope.device,&scope.task,&scope.resource].iter().any(|s|s.is_empty() || s.len()>256) {return Err(Error::Invalid);}
        let permit=policy.authorize(&scope).ok_or(Error::Denied)?;let identity=Identity::from_scope(&scope);
        let transcript=store.load().map_err(|_|Error::Unknown)?.unwrap_or_else(||Transcript{identity:identity.clone(),revision:0,phase:Phase::Accepting,events:vec![]});
        if transcript.identity!=identity || !transcript.valid() {return Err(Error::Invalid);}
        Ok(Self{state:Mutex::new(State{scope,permit,transcript,store,blocked:false})})
    }
    pub fn append(&self,policy:&Policy,id:&str,stream:&str,source_order:u64,text:&str)->Result<Append,Error> {
        let mut state=self.state.lock().map_err(|_|Error::Blocked)?;
        if state.blocked {return Err(Error::Blocked);}if !policy.current(&state.permit,&state.scope) {return Err(Error::Denied);}
        if id.is_empty() || id.len()>256 || stream.is_empty() || stream.len()>256 || text.is_empty() || text.len()>4096 || source_order==0 {return Err(Error::Invalid);}
        if let Some(old)=state.transcript.events.iter().find(|e|e.id==id) {
            return if old.stream==stream && old.source_order==source_order && old.text==text {Ok(Append::Duplicate(old.order))} else {Err(Error::Conflict)};
        }
        if state.transcript.phase!=Phase::Accepting {return Err(Error::Denied);}
        let expected=state.transcript.events.iter().filter(|e|e.stream==stream).count() as u64+1;
        if source_order!=expected {return Err(Error::OutOfOrder);}
        let mut next=state.transcript.clone();let revision=next.revision();let order=next.events.len() as u64+1;
        next.revision=revision.checked_add(1).ok_or(Error::Invalid)?;
        next.events.push(Segment{order,id:id.into(),stream:stream.into(),source_order,text:text.into()});
        if !next.valid() {return Err(Error::Invalid);}
        if state.store.commit(revision,&next).is_err() {state.blocked=true;return Err(Error::Unknown);}
        if !policy.current(&state.permit,&state.scope) {state.blocked=true;return Err(Error::Unknown);}
        state.transcript=next;Ok(Append::Committed(order))
    }
    /// Phase is persisted intent only; the native host separately controls actual devices.
    pub fn set_phase(&self,policy:&Policy,phase:Phase)->Result<(),Error> {
        let mut state=self.state.lock().map_err(|_|Error::Blocked)?;
        if state.blocked {return Err(Error::Blocked);}if !policy.current(&state.permit,&state.scope) {return Err(Error::Denied);}
        if state.transcript.phase==phase {return Ok(());}if state.transcript.phase==Phase::Finished {return Err(Error::Denied);}
        let mut next=state.transcript.clone();let revision=next.revision();next.revision=revision.checked_add(1).ok_or(Error::Invalid)?;next.phase=phase;
        if !next.valid() {return Err(Error::Invalid);}
        if state.store.commit(revision,&next).is_err() {state.blocked=true;return Err(Error::Unknown);}
        if !policy.current(&state.permit,&state.scope) {state.blocked=true;return Err(Error::Unknown);}
        state.transcript=next;Ok(())
    }
    pub fn transcript(&self,policy:&Policy,scope:&Scope)->Result<Transcript,Error> {
        let state=self.state.lock().map_err(|_|Error::Blocked)?;
        if state.blocked {return Err(Error::Blocked);}
        if !policy.current(&state.permit,&state.scope) || scope.page!="interview" || scope.action!="transcript.read" || !state.transcript.identity.matches(scope) || policy.authorize(scope).is_none() {return Err(Error::Denied);}
        Ok(state.transcript.clone())
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;use std::{fs::{self,File,OpenOptions},io::{self,Write},path::PathBuf};
    /// Single-host, isolated plaintext fixture. Not a production store or anti-rollback root.
    pub struct FileStore {pub path:PathBuf}
    impl Store for FileStore {
        fn load(&mut self)->Result<Option<Transcript>,()> {
            match fs::read(&self.path) {Ok(data)=>serde_json::from_slice(&data).map(Some).map_err(|_|()),Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(None),Err(_)=>Err(())}
        }
        fn commit(&mut self,expected:u64,next:&Transcript)->Result<(),()> {
            if self.load()?.as_ref().map_or(0,Transcript::revision)!=expected {return Err(());}
            let tmp=self.path.with_extension("new");let mut f=OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_|())?;
            f.write_all(&serde_json::to_vec(next).map_err(|_|())?).map_err(|_|())?;f.sync_all().map_err(|_|())?;
            fs::rename(tmp,&self.path).map_err(|_|())?;File::open(self.path.parent().ok_or(())?).and_then(|d|d.sync_all()).map_err(|_|())
        }
    }
    pub fn scopes()->(Scope,Scope) {
        let write=Scope{user:"user".into(),device:"device".into(),page:"interview".into(),action:"transcript.write".into(),task:"interview-fixture".into(),resource:"synthetic".into()};
        let mut read=write.clone();read.action="transcript.read".into();(write,read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;use super::fixtures::{FileStore,scopes};use std::{path::PathBuf,sync::Arc};
    fn temp_dir()->PathBuf {
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
        let path=std::env::temp_dir().join(format!("pawko-interview-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
        std::fs::create_dir(&path).unwrap();path
    }
    fn authorized()->(Policy,Scope,Scope) {let (write,read)=scopes();let mut policy=Policy::default();policy.grant(write.clone());policy.grant(read.clone());(policy,write,read)}
    #[test]
    fn concurrent_streams_are_ordered_deduplicated_and_reopen() {
        let dir=temp_dir();let path=dir.join("transcript.json");let (policy,write,read)=authorized();let policy=Arc::new(policy);
        let session=Arc::new(Interview::open(&policy,write.clone(),Box::new(FileStore{path:path.clone()})).unwrap());
        let threads:Vec<_>=["a","b"].into_iter().map(|stream|{let session=Arc::clone(&session);let policy=Arc::clone(&policy);std::thread::spawn(move || {
            for n in 1..=10 {let id=format!("{stream}-{n}");assert!(matches!(session.append(&policy,&id,stream,n,"模拟转写"),Ok(Append::Committed(_))));}
        })}).collect();
        for t in threads {t.join().unwrap();}
        assert_eq!(session.append(&policy,"a-1","a",1,"模拟转写"),Ok(Append::Duplicate(session.transcript(&policy,&read).unwrap().events().iter().find(|e|e.id=="a-1").unwrap().order)));
        assert_eq!(session.append(&policy,"a-1","a",1,"different"),Err(Error::Conflict));
        assert_eq!(session.append(&policy,"a-12","a",12,"gap"),Err(Error::OutOfOrder));
        let before=session.transcript(&policy,&read).unwrap();assert_eq!(before.events().len(),20);assert!(before.valid());drop(session);
        let reopened=Interview::open(&policy,write.clone(),Box::new(FileStore{path:path.clone()})).unwrap();assert_eq!(reopened.transcript(&policy,&read).unwrap(),before);
        assert!(matches!(reopened.append(&policy,"a-11","a",11,"继续"),Ok(Append::Committed(21))));
        reopened.set_phase(&policy,Phase::Paused).unwrap();drop(reopened);
        let reopened=Interview::open(&policy,write.clone(),Box::new(FileStore{path:path.clone()})).unwrap();
        assert_eq!(reopened.transcript(&policy,&read).unwrap().phase(),Phase::Paused);
        assert_eq!(reopened.append(&policy,"a-12","a",12,"暂停"),Err(Error::Denied));
        reopened.set_phase(&policy,Phase::Accepting).unwrap();assert_eq!(reopened.append(&policy,"a-12","a",12,"继续"),Ok(Append::Committed(22)));
        reopened.set_phase(&policy,Phase::Finished).unwrap();drop(reopened);
        let final_session=Interview::open(&policy,write,Box::new(FileStore{path})).unwrap();assert_eq!(final_session.transcript(&policy,&read).unwrap().phase(),Phase::Finished);
        assert_eq!(final_session.set_phase(&policy,Phase::Accepting),Err(Error::Denied));drop(final_session);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unknown_commit_blocks_until_reopen_and_reconcile() {
        struct LostAck(FileStore);
        impl Store for LostAck {
            fn load(&mut self)->Result<Option<Transcript>,()> {self.0.load()}
            fn commit(&mut self,expected:u64,next:&Transcript)->Result<(),()> {self.0.commit(expected,next)?;Err(())}
        }
        let dir=temp_dir();let path=dir.join("transcript.json");let (mut policy,write,read)=authorized();
        let session=Interview::open(&policy,write.clone(),Box::new(LostAck(FileStore{path:path.clone()}))).unwrap();
        assert_eq!(session.append(&policy,"one","a",1,"文本"),Err(Error::Unknown));assert_eq!(session.transcript(&policy,&read),Err(Error::Blocked));
        assert_eq!(session.append(&policy,"two","a",2,"文本"),Err(Error::Blocked));drop(session);
        let reopened=Interview::open(&policy,write.clone(),Box::new(FileStore{path:path.clone()})).unwrap();
        assert_eq!(reopened.append(&policy,"one","a",1,"文本"),Ok(Append::Duplicate(1)));
        assert_eq!(reopened.transcript(&policy,&read).unwrap().events().len(),1);
        policy.revoke(&read);assert_eq!(reopened.transcript(&policy,&read),Err(Error::Denied));policy.grant(read.clone());
        policy.revoke(&write);assert_eq!(reopened.append(&policy,"two","a",2,"文本"),Err(Error::Denied));policy.grant(write.clone());
        assert_eq!(reopened.append(&policy,"two","a",2,"文本"),Err(Error::Denied));drop(reopened);
        let fresh=Interview::open(&policy,write,Box::new(FileStore{path})).unwrap();assert_eq!(fresh.append(&policy,"two","a",2,"文本"),Ok(Append::Committed(2)));
        drop(fresh);std::fs::remove_dir_all(dir).unwrap();
    }
}
