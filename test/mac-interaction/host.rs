//! Test-only synthetic interaction host, with no audio APIs or production authority.
use std::{cell::RefCell,ffi::{c_char,c_void,CStr},fs::{self,File,OpenOptions},io::Write,os::unix::fs::MetadataExt,path::{Path,PathBuf},rc::Rc,sync::{Arc,Mutex,OnceLock}};
use nsh_engine::Bundle;
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::NSView,set_ui_sets,AppOptions,AppView,Limits};
use pawko_album::{interaction::{Claim,Error,EventKind,Interaction,Journal,ResourceTicket,StopTicket,Ticket,Transition},policy::{Policy,Scope}};
use serde_json::Value;use sha2::{Digest,Sha256};
fn scope(task:&str)->Scope{Scope{user:"synthetic".into(),device:"test-mac".into(),page:"interaction".into(),action:"interaction.use".into(),task:task.into(),resource:"simulated-audio".into()}}
struct FileJournal(PathBuf);
impl Journal for FileJournal {
 fn ready(&mut self,_:&Scope)->Result<(),()>{let m=fs::metadata(&self.0).map_err(|_|())?;if m.is_dir() && m.uid()==unsafe{libc::geteuid()} && m.mode()&0o777==0o700 {Ok(())}else{Err(())}}
 fn claim(&mut self,s:&Scope,kind:EventKind,id:&str)->Result<Claim,()> {
  let mut hash=Sha256::new();for part in [&s.user,&s.device,&s.page,&s.action,&s.task,&s.resource] {hash.update((part.len() as u64).to_be_bytes());hash.update(part.as_bytes());}
  hash.update([match kind {EventKind::Capture=>0,EventKind::Input=>1,EventKind::Playback=>2}]);hash.update(id.as_bytes());let name=hash.finalize().iter().map(|b|format!("{b:02x}")).collect::<String>();
  match OpenOptions::new().write(true).create_new(true).open(self.0.join(name)) {
   Ok(mut f)=>{f.write_all(b"claimed").map_err(|_|())?;f.sync_all().map_err(|_|())?;File::open(&self.0).and_then(|d|d.sync_all()).map_err(|_|())?;Ok(Claim::Fresh)},
   Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>Ok(Claim::Duplicate),Err(_)=>Err(())
  }
 }
}
fn fixture(dir:&Path,task:&str)->(Policy,Interaction,Ticket){let s=scope(task);let mut p=Policy::default();p.grant(s.clone());let (i,t)=Interaction::new(&p,s,"direct",1,Box::new(FileJournal(dir.into()))).unwrap();(p,i,t)}
struct State {policy:Policy,interaction:Interaction,ticket:Ticket,capture:ResourceTicket,playback:ResourceTicket,stop:Option<StopTicket>,phase:u8,view_closed:bool,muted:bool}
impl State {
 fn new(dir:&Path)->Self {
  let (p,mut i,t)=fixture(dir,"main");let c=i.begin_capture(&p,&t,"capture-1").unwrap();
  assert_eq!(i.receive(&p,&t,&c,"input-1","synthetic").unwrap(),"synthetic");assert_eq!(i.receive(&p,&t,&c,"input-1","synthetic"),Err(Error::Duplicate));
  let playback=i.begin_playback(&p,&t,"sound-1").unwrap();assert_eq!(i.begin_capture(&p,&t,"other"),Err(Error::Busy));assert_eq!(i.begin_playback(&p,&t,"other"),Err(Error::Busy));
  Self{policy:p,interaction:i,ticket:t,capture:c,playback,stop:None,phase:0,view_closed:false,muted:false}
 }
 fn label(&self)->&'static str {match self.phase {0=>"direct 已生效",1=>"等待收音与播报停止后生效",2=>"等待播报停止后生效",3=>"guided 已生效",_=>"已停止"}}
 fn switch(&mut self)->Result<(),()> {
  if self.phase!=0{return Err(());}let Transition::Waiting{stop,capture:true,playback:true}=self.interaction.switch(&self.policy,&self.ticket,"guided",1).map_err(|_|())? else{return Err(())};
  if self.interaction.receive(&self.policy,&self.ticket,&self.capture,"late","synthetic")!=Err(Error::Stale) || self.interaction.begin_playback(&self.policy,&self.ticket,"late")!=Err(Error::Stale) || self.interaction.begin_capture(&self.policy,&self.ticket,"late-capture")!=Err(Error::Stale){return Err(());}
  self.stop=Some(stop);self.phase=1;Ok(())
 }
 fn ack_capture(&mut self)->Result<(),()> {
  if self.phase!=1{return Err(());}let stop=self.stop.as_ref().ok_or(())?;
  if !matches!(self.interaction.acknowledge_stop(&self.policy,stop,true,false),Ok(Transition::Waiting{capture:false,playback:true,..})){return Err(());}
  self.phase=2;Ok(())
 }
 fn ack_playback(&mut self)->Result<(),()> {
  if self.phase!=2{return Err(());}let stop=self.stop.take().ok_or(())?;
  let Transition::Active(t)=self.interaction.acknowledge_stop(&self.policy,&stop,false,true).map_err(|_|())? else{return Err(())};
  if self.interaction.acknowledge_stop(&self.policy,&stop,true,true)!=Err(Error::Stale) || self.interaction.begin_capture(&self.policy,&t,"capture-1")!=Err(Error::Duplicate) {return Err(());}
  let c=self.interaction.begin_capture(&self.policy,&t,"capture-2").map_err(|_|())?;
  if self.interaction.receive(&self.policy,&t,&c,"input-1","synthetic")!=Err(Error::Duplicate) || self.interaction.receive(&self.policy,&t,&c,"input-2","synthetic").map_err(|_|())?!="已收到：synthetic" || self.interaction.begin_playback(&self.policy,&t,"sound-1")!=Err(Error::Duplicate){return Err(());}
  let p=self.interaction.begin_playback(&self.policy,&t,"sound-2").map_err(|_|())?;
  if self.interaction.begin_capture(&self.policy,&t,"busy-capture")!=Err(Error::Busy) || self.interaction.begin_playback(&self.policy,&t,"busy-playback")!=Err(Error::Busy){return Err(());}
  self.ticket=t;self.capture=c;self.playback=p;self.phase=3;Ok(())
 }
 fn interrupt(&mut self)->Result<(),()> {
  if !self.view_closed || self.phase!=3{return Err(());}self.interaction.complete(&self.playback).map_err(|_|())?;
  if self.interaction.complete(&self.playback)!=Err(Error::Stale) || self.interaction.begin_playback(&self.policy,&self.ticket,"sound-1")!=Err(Error::Duplicate) || self.interaction.begin_playback(&self.policy,&self.ticket,"sound-2")!=Err(Error::Duplicate){return Err(());}Ok(())
 }
 fn begin_capture(&mut self,id:&str)->Result<ResourceTicket,Error> {
  if self.muted{return Err(Error::Denied);}self.interaction.begin_capture(&self.policy,&self.ticket,id)
 }
 fn mute(&mut self)->Result<(),()> {
  if !self.view_closed || self.phase!=3{return Err(());}self.interaction.complete(&self.capture).map_err(|_|())?;self.muted=true;
  if self.interaction.receive(&self.policy,&self.ticket,&self.capture,"late-input","synthetic")!=Err(Error::Stale) || self.begin_capture("muted-capture")!=Err(Error::Denied){return Err(());}Ok(())
 }
 fn stop(&mut self)->Result<(),()> {
  if !self.view_closed || self.phase!=3 || !self.muted{return Err(());}
  if self.interaction.stop()!=Transition::Stopped || self.interaction.begin_capture(&self.policy,&self.ticket,"after-stop")!=Err(Error::Stale) || self.interaction.begin_playback(&self.policy,&self.ticket,"after-stop")!=Err(Error::Stale) || self.interaction.stop()!=Transition::Stopped{return Err(());}self.phase=4;Ok(())
 }
}
struct BrokenJournal;
impl Journal for BrokenJournal {fn ready(&mut self,_:&Scope)->Result<(),()>{Ok(())}fn claim(&mut self,_:&Scope,_:EventKind,_:&str)->Result<Claim,()>{Err(())}}
fn stop_checks(dir:&Path)->bool {
 for action in [false,true] {
  let (mut p,mut i,t)=fixture(dir,if action{"revoke"}else{"stop"});let c=i.begin_capture(&p,&t,"capture").unwrap();i.begin_playback(&p,&t,"playback").unwrap();
  let Transition::Waiting{stop,capture:true,playback:true}=i.switch(&p,&t,"guided",1).unwrap() else{return false;};
  let waiting=if action{i.revoke(&mut p)}else{i.stop()};if !matches!(waiting,Transition::Waiting{capture:true,playback:true,..}){return false;}
  if i.receive(&p,&t,&c,"late","synthetic").is_ok() || !matches!(i.acknowledge_stop(&p,&stop,true,false),Ok(Transition::Waiting{capture:false,playback:true,..})) || i.acknowledge_stop(&p,&stop,false,true)!=Ok(Transition::Stopped){return false;}
 }
 let s=scope("journal-error");let mut p=Policy::default();p.grant(s.clone());let (mut i,t)=Interaction::new(&p,s,"direct",1,Box::new(BrokenJournal)).unwrap();
 i.begin_capture(&p,&t,"uncertain")==Err(Error::Journal) && i.begin_playback(&p,&t,"new")==Err(Error::Journal) && i.stop()==Transition::Stopped
}
static STATE:OnceLock<Arc<Mutex<State>>>=OnceLock::new();
thread_local!{static VIEW:RefCell<Option<Rc<AppView>>>=const{RefCell::new(None)};}
fn update(){VIEW.with(|v|if let Some(app)=v.borrow().as_ref(){let _=app.host().send("p06.changed",Value::Null);});}
fn state<F:FnOnce(&mut State)->Result<(),()>>(f:F)->bool{STATE.get().is_some_and(|s|s.lock().ok().is_some_and(|mut x|f(&mut x).is_ok()))}
#[no_mangle] pub unsafe extern "C" fn p06_create(parent:*mut c_void,dir:*const c_char)->bool {
 if parent.is_null()||dir.is_null(){return false;}let Ok(dir)=unsafe{CStr::from_ptr(dir)}.to_str() else{return false;};let dir=PathBuf::from(dir);
 if !stop_checks(&dir){return false;}let s=Arc::new(Mutex::new(State::new(&dir)));if STATE.set(s.clone()).is_err(){return false;}
 let Some(mtm)=MainThreadMarker::new() else{return false;};let caps=nsh_engine::parse_capabilities(r#"{"host":["p06.status","p06.switch"]}"#).unwrap();
 let mut bundle=Bundle::source(include_str!(env!("P06_JS")).into());bundle.policy.declared=Some(caps.clone());bundle.policy.granted=Some(caps);
 set_ui_sets(vec![nsh_base::registry()]);let app=AppView::new(mtm,AppOptions{limits:Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()},app_id:"local.pawko.test.interaction".into(),data_dir:Some(dir.join("view")),cache:nsh_engine::CacheOptions::off(),..AppOptions::default()});
 let host=app.host();let state=s.clone();host.handle("p06.status",move |call|{let label=state.lock().unwrap().label();call.resolve(Value::String(label.into()));});
 let state=s.clone();host.handle("p06.switch",move |call|{let mut s=state.lock().unwrap();if !call.is_post() && s.switch().is_ok(){call.resolve(Value::String(s.label().into()));}else{call.reject("denied");}});
 let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);app.load(bundle.into());VIEW.with(|v|*v.borrow_mut()=Some(app));true
}
#[no_mangle] pub extern "C" fn p06_ack_capture()->bool{let ok=state(|s|s.ack_capture());if ok{update()}ok}
#[no_mangle] pub extern "C" fn p06_ack_playback()->bool{let ok=state(|s|s.ack_playback());if ok{update()}ok}
#[no_mangle] pub extern "C" fn p06_close()->bool{let ok=state(|s|{if s.phase!=3{return Err(());}s.view_closed=true;Ok(())});if ok{VIEW.with(|v|if let Some(app)=v.borrow_mut().take(){app.stop();app.view().removeFromSuperview();});}ok}
#[no_mangle] pub extern "C" fn p06_interrupt()->bool{state(|s|s.interrupt())}
#[no_mangle] pub extern "C" fn p06_mute()->bool{state(|s|s.mute())}
#[no_mangle] pub extern "C" fn p06_stop()->bool{state(|s|s.stop())}
fn reopen(dir:&Path)->bool {
 let (p,mut i,t)=fixture(dir,"main");if i.begin_capture(&p,&t,"capture-1")!=Err(Error::Duplicate){return false;}
 let c=match i.begin_capture(&p,&t,"capture-reopen"){Ok(c)=>c,_=>return false};
 if i.receive(&p,&t,&c,"input-1","synthetic")!=Err(Error::Duplicate) || i.receive(&p,&t,&c,"input-2","synthetic")!=Err(Error::Duplicate) || i.begin_playback(&p,&t,"sound-1")!=Err(Error::Duplicate) || i.begin_playback(&p,&t,"sound-2")!=Err(Error::Duplicate){return false;}
 let (p,mut other,t)=fixture(dir,"other-task");other.begin_capture(&p,&t,"capture-1").is_ok()
}
#[no_mangle] pub unsafe extern "C" fn p06_reopen(dir:*const c_char)->bool {if dir.is_null(){return false;}let Ok(dir)=unsafe{CStr::from_ptr(dir)}.to_str() else{return false;};reopen(Path::new(dir))}

#[no_mangle] pub unsafe extern "C" fn p06_race(dir:*const c_char)->i32 {
 if dir.is_null(){return 3;}let Ok(dir)=unsafe{CStr::from_ptr(dir)}.to_str() else{return 3;};
 let (p,mut i,t)=fixture(Path::new(dir),"race");match i.begin_capture(&p,&t,"same-capture"){Ok(_)=>0,Err(Error::Duplicate)=>2,_=>3}
}
