//! Isolated synthetic host; never linked into the shipping application.
use std::{cell::RefCell, ffi::{c_char,c_void,CStr}, fs::{self,File}, path::{Path,PathBuf}, rc::Rc, sync::{Arc,Mutex}};
use base64::{engine::general_purpose::STANDARD,Engine as _};
use nsh_engine::{Bundle,HostCall};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::NSView,set_ui_sets,AppOptions,AppView,Limits};
use pawko_album::{agent::{self,Photo,Sort},handoff::{Lease,Token,Write},policy::{Policy,Scope},services::{self,AlbumRuntime,AlbumTicket,RuntimeAccess},session::{Authority,Evidence,Session},task::{AlbumTask,AlbumTaskHost,ReadPermit},vault::{NativeVault,NativeAlbumHost},Intent,Snapshot,Status,WriteOutcome,WritePermit};
use serde_json::{json,Value};
const ID:&str="01234567-89ab-cdef-0123-456789abcdef";
const OP:&str="synthetic-operation";
const RED:&str="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
const BLUE:&str="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYPgPAAEDAQAIicLsAAAAAElFTkSuQmCC";
fn scope(action:&str)->Scope {Scope{user:"synthetic-user".into(),device:"synthetic-mac".into(),page:"album".into(),action:action.into(),task:ID.into(),resource:"private-album".into()}}
fn source()->Scope {let mut s=scope("album.read");s.resource="synthetic-source".into();s}
fn files(dir:&Path)->usize {fs::read_dir(dir).unwrap().filter_map(Result::ok).filter(|e|e.file_name().to_string_lossy().starts_with("out_")).count()}
struct FixtureAuthority {scope:Scope,live:bool,version:u64}
impl Authority for FixtureAuthority {fn current(&mut self,s:&Scope)->Option<Evidence>{if !self.live||s!=&self.scope{return None;}Some(Evidence{scope:s.clone(),session_id:"fixture".into(),grant_id:"fixture".into(),grant_source:"test-only".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:self.version,trusted_version:self.version})}}
struct State {vault:NativeVault,policy:Policy,task:AlbumTask,runtime:AlbumRuntime,ticket:AlbumTicket,token:Token,photos:[Vec<u8>;2],preview:Vec<u8>,dir:PathBuf,crash:bool,selected:bool}
impl State {
 fn access(&self)->RuntimeAccess<'_>{RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket}}
 fn new(dir:PathBuf,crash:bool)->Self {
  let vault=NativeVault::open(File::open(&dir).unwrap(),[42;32],"synthetic-user".into(),"synthetic-mac".into()).unwrap();
  let mut policy=Policy::default();for x in [source(),scope("export.confirm"),scope("export.write"),scope("cover.select"),scope("export.reconcile"),scope("session.rebind")] {policy.grant(x);}
  let photos=[STANDARD.decode(RED).unwrap(),STANDARD.decode(BLUE).unwrap()];let inputs=[Photo{data:&photos[0],captured_at:0},Photo{data:&photos[1],captured_at:1}];
  let plan=agent::built_in("original-first",1).unwrap().prepare(&inputs,Sort::AgentDefault,&policy,&source()).unwrap();
  let snapshot=Snapshot{task_id:ID.into(),owner_id:"synthetic-user".into(),executing_device:"synthetic-mac".into(),term:1,revision:1,view_id:"synthetic-view".into(),status:Status::Review,cover:1,count:2,confirmed:false,receipt:None};
  let mut task=AlbumTask::new_planned(&policy,&scope("export.confirm"),snapshot,Lease::new(ID.into(),"original-first".into(),"round-robin".into()).unwrap(),2,"synthetic draft".into(),plan).unwrap();
  let mut runtime=AlbumRuntime::new().unwrap();let ticket=runtime.activate("画册",&policy,&source()).unwrap();let token=task.lease().token();
  let preview=task.preview(&policy,&scope("export.confirm"),&source(),1,1,&token,&inputs,&services::album_exporter("画册").unwrap(),&RuntimeAccess{runtime:&runtime,ticket:&ticket},|t|vault.checkpoint(t).map_err(|_|())).unwrap();
  Self{vault,policy,task,runtime,ticket,token,photos,preview,dir,crash,selected:false}
 }
 fn select(&mut self,intent:Intent)->Result<(),()> {
  let Intent::SelectCover{task_id,expected_term,expected_revision,view_id,cover}=intent else{return Err(())};
  if task_id!=ID || view_id!=self.task.snapshot().view_id || cover!=2 {return Err(());}
  let a=RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket};let old=self.token.clone();let target=scope("cover.select");
  self.policy.revoke(&target);
  if self.task.select_cover(&self.policy,&target,expected_term,expected_revision,&old,cover,&a,|_|panic!("revoked checkpoint")).is_ok() || files(&self.dir)!=0 {return Err(());}
  self.policy.grant(target.clone());
  self.task.select_cover(&self.policy,&target,expected_term,expected_revision,&old,cover,&a,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let inputs=[Photo{data:&self.photos[0],captured_at:0},Photo{data:&self.photos[1],captured_at:1}];
  let binding=services::album_exporter("画册").unwrap();let rev=self.task.snapshot().revision;
  self.preview=self.task.preview(&self.policy,&scope("export.confirm"),&source(),1,rev,&old,&inputs,&binding,&a,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let original=agent::built_in("original-first",1).ok_or(())?;
  if !original.respond(&self.task,&self.policy,&scope("export.confirm"),&old,"封面").map_err(|_|())?.contains("第 2 张") {return Err(());}
  let (sent,received)=std::sync::mpsc::sync_channel(0);let (advance,wait)=std::sync::mpsc::sync_channel(0);
  let interview=std::thread::spawn(move ||->Result<(),()> {sent.send("第一段").map_err(|_|())?;wait.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|())?;sent.send("第二段").map_err(|_|())?;sent.send("第三段").map_err(|_|())?;Ok(())});
  if received.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|())?!="第一段" {return Err(());}
  let rev=self.task.snapshot().revision;self.token=self.task.switch_agent(&self.policy,&scope("export.confirm"),1,rev,"date-first".into(),1,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let rev=self.task.snapshot().revision;let saved=self.vault.restore(ID).map_err(|_|())?;
  if self.task.lease().agent()!="date-first" || saved.lease().agent()!="date-first" || self.task.preview_binding().is_none() || self.policy.authorize(&source()).is_none() || self.policy.authorize(&scope("export.confirm")).is_none() || self.policy.authorize(&scope("export.write")).is_none() || self.task.snapshot().cover!=2 || self.task.progress()!=2 || self.task.draft()!="synthetic draft" || self.task.snapshot().status!=Status::Review || self.task.snapshot().confirmed || saved.snapshot().cover!=2 || saved.progress()!=2 || saved.draft()!="synthetic draft" || saved.snapshot().status!=Status::Review || saved.snapshot().confirmed || files(&self.dir)!=0 {return Err(());}
  if self.task.lease().check(&old).is_ok() || self.task.confirm(&self.policy,&scope("export.confirm"),1,rev,&old,&a,|_|panic!("old agent checkpoint")).is_ok() || original.resume(&self.task,&inputs,&binding,&self.policy,&source(),&old,&a).is_ok() || files(&self.dir)!=0 {return Err(());}
  let replacement=agent::built_in("date-first",1).ok_or(())?;
  let reply=replacement.respond(&self.task,&self.policy,&scope("export.confirm"),&self.token,"草稿").map_err(|_|())?;
  if !reply.contains("第 2 张") || !reply.contains("synthetic draft") || !reply.contains("2 / 2") || !reply.contains("待确认") {return Err(());}
  advance.send(()).map_err(|_|())?;
  if received.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|())?!="第二段" || received.recv_timeout(std::time::Duration::from_secs(5)).map_err(|_|())?!="第三段" || interview.join().map_err(|_|())?.is_err() {return Err(());}
  println!("P03_AGENT_SWITCH_INTERVIEW_PASS");
  let agent_token=self.token.clone();self.token=self.task.switch_scheduler(&self.policy,&scope("export.confirm"),1,rev,"priority".into(),1,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let rev=self.task.snapshot().revision;
  if self.task.select_cover(&self.policy,&target,1,rev,&agent_token,1,&a,|_|panic!("stale checkpoint")).is_ok(){return Err(());}
  self.preview=self.task.preview(&self.policy,&scope("export.confirm"),&source(),1,rev,&self.token,&inputs,&binding,&a,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let html=std::str::from_utf8(&self.preview).map_err(|_|())?;
  if !html.contains("封面 · 第 2 张") || !matches!((html.find(BLUE),html.find(RED)),(Some(a),Some(b)) if a<b) || self.vault.restore(ID).map_err(|_|())?.snapshot().cover!=2 {return Err(());}
  self.selected=true;Ok(())
 }
 fn confirm(&mut self)->Result<(),()> {
  if !self.selected || files(&self.dir)!=0{return Err(());}
  let access=RuntimeAccess{runtime:&self.runtime,ticket:&self.ticket};let revision=self.task.snapshot().revision;
  self.task.confirm(&self.policy,&scope("export.confirm"),1,revision,&self.token,&access,|t|self.vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
  let host=NativeAlbumHost::new(&self.vault,&self.policy,scope("export.write"),&self.task,OP.into(),self.preview.clone()).map_err(|_|())?;let digest=host.digest().to_owned();
  let mut host=ExitHost{inner:host,crash:self.crash};let rev=self.task.snapshot().revision;
  if self.task.execute(&self.policy,&scope("export.write"),1,rev,&self.token,OP,&digest,&access,&mut host)!=WriteOutcome::Written{return Err(());}drop(host);
  if files(&self.dir)!=1{return Err(());}
  self.ticket=self.runtime.activate_recovery("画册",&self.policy,&scope("export.reconcile")).ok_or(())?;
  let mut auth=FixtureAuthority{scope:scope("export.reconcile"),live:true,version:1};let session=Session::bind(&mut auth,&scope("export.reconcile")).map_err(|_|())?;
  let data=self.task.deliver_result(&self.policy,&scope("export.reconcile"),1,self.task.snapshot().revision,&self.token,&self.access(),&session,&mut auth,|p|self.vault.read_result(ID,OP,&digest,p).map_err(|_|())).map_err(|_|())?;
  if data.as_slice()!=self.preview.as_slice(){return Err(());}auth.live=false;
  if self.task.deliver_result(&self.policy,&scope("export.reconcile"),1,self.task.snapshot().revision,&self.token,&self.access(),&session,&mut auth,|_|panic!("revoked read")).is_ok(){return Err(());}
  Ok(())
 }
}
struct ExitHost<'a>{inner:NativeAlbumHost<'a>,crash:bool}
impl AlbumTaskHost for ExitHost<'_>{
 fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{self.inner.checkpoint(t)}
 fn recheck(&mut self)->bool{self.inner.recheck()}
 fn write_and_readback(&mut self,o:&str,p:WritePermit<'_>)->Result<String,()>{let digest=self.inner.write_and_readback(o,p)?;if self.crash {println!("TEST_PROCESS_EXIT_AFTER_WRITE");std::process::exit(0);}Ok(digest)}
 fn readback(&mut self,o:&str,p:ReadPermit<'_>)->Result<Option<String>,()>{self.inner.readback(o,p)}
}
struct View {app:Rc<AppView>,state:Arc<Mutex<State>>}
thread_local!{static VIEW:RefCell<Option<View>>=const{RefCell::new(None)};}
fn snapshot(s:&State)->Value {json!({"snapshot":s.task.snapshot()})}
fn handle(state:&Arc<Mutex<State>>,call:HostCall){let mut s=state.lock().unwrap();let intent=serde_json::from_value(call.data().clone());match intent.ok().and_then(|i|s.select(i).ok()){Some(())=>call.resolve(Value::Null),None=>call.reject("denied")}}
#[no_mangle] pub unsafe extern "C" fn fixture_create(parent:*mut c_void,dir:*const c_char,crash:bool)->bool {
 if parent.is_null()||dir.is_null(){return false;}let Ok(dir)=unsafe{CStr::from_ptr(dir)}.to_str() else{return false;};let dir=PathBuf::from(dir);
 let state=Arc::new(Mutex::new(State::new(dir.clone(),crash)));let Some(mtm)=MainThreadMarker::new() else{return false;};
 let caps=nsh_engine::parse_capabilities(r#"{"host":["album.snapshot","album.intent"]}"#).unwrap();let mut bundle=Bundle::source(include_str!(env!("ALBUM_JS")).into());bundle.policy.declared=Some(caps.clone());bundle.policy.granted=Some(caps);
 set_ui_sets(vec![nsh_base::registry()]);let app=AppView::new(mtm,AppOptions{limits:Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()},app_id:"local.pawko.test.album".into(),data_dir:Some(dir.join("view")),cache:nsh_engine::CacheOptions::off(),..AppOptions::default()});
 let host=app.host();let shared=state.clone();host.handle("album.snapshot",move|c|c.resolve(snapshot(&shared.lock().unwrap())));let shared=state.clone();host.handle("album.intent",move|c|handle(&shared,c));
 let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);app.load(bundle.into());VIEW.with(|v|*v.borrow_mut()=Some(View{app,state}));true
}
#[no_mangle] pub extern "C" fn fixture_selected()->bool{VIEW.with(|v|v.borrow().as_ref().is_some_and(|v|v.state.lock().unwrap().selected))}
#[no_mangle] pub extern "C" fn fixture_confirm()->bool{VIEW.with(|v|v.borrow().as_ref().is_some_and(|v|v.state.lock().unwrap().confirm().is_ok()))}
#[no_mangle] pub extern "C" fn fixture_close(){VIEW.with(|v|if let Some(v)=v.borrow_mut().take(){v.app.stop();v.app.view().removeFromSuperview();})}
struct CountHost<'a> {inner:NativeAlbumHost<'a>,reads:usize,writes:usize}
impl AlbumTaskHost for CountHost<'_>{
 fn checkpoint(&mut self,t:&AlbumTask)->Result<(),()>{self.inner.checkpoint(t)}
 fn recheck(&mut self)->bool{self.inner.recheck()}
 fn write_and_readback(&mut self,o:&str,p:WritePermit<'_>)->Result<String,()>{self.writes+=1;self.inner.write_and_readback(o,p)}
 fn readback(&mut self,o:&str,p:ReadPermit<'_>)->Result<Option<String>,()>{self.reads+=1;self.inner.readback(o,p)}
}
fn recover(dir:&Path)->Result<(),()> {
 let vault=NativeVault::open(File::open(dir).map_err(|_|())?,[42;32],"synthetic-user".into(),"synthetic-mac".into()).map_err(|_|())?;
 let mut task=vault.restore(ID).map_err(|_|())?;let digest=match task.lease().write(){Write::Submitted{operation,digest,..} if operation==OP=>digest.clone(),_=>return Err(())};
 let old=task.lease().token();let mut policy=Policy::default();for g in [scope("export.write"),scope("session.rebind"),scope("export.reconcile")] {policy.grant(g);}
 let rev=task.snapshot().revision;let token=task.rebind_view(&policy,&scope("session.rebind"),1,rev,"recovered-view".into(),|t|vault.checkpoint(t).map_err(|_|())).map_err(|_|())?;
 if policy.authorize(&source()).is_some(){return Err(());}
 let mut runtime=AlbumRuntime::new().ok_or(())?;let mut ticket=runtime.activate_recovery("画册",&policy,&scope("export.reconcile")).ok_or(())?;
 policy.revoke(&scope("export.reconcile"));let access=RuntimeAccess{runtime:&runtime,ticket:&ticket};
 if NativeAlbumHost::recover(&vault,&policy,scope("export.write"),&task,OP.into(),&access).is_ok(){return Err(());}
 policy.grant(scope("export.reconcile"));ticket=runtime.activate_recovery("画册",&policy,&scope("export.reconcile")).ok_or(())?;
 let access=RuntimeAccess{runtime:&runtime,ticket:&ticket};let inner=NativeAlbumHost::recover(&vault,&policy,scope("export.write"),&task,OP.into(),&access).map_err(|_|())?;let mut host=CountHost{inner,reads:0,writes:0};
 let rev=task.snapshot().revision;
 if task.reconcile(&policy,&scope("export.write"),1,rev,&old,&access,&mut host)!=WriteOutcome::Denied || host.reads!=0 || host.writes!=0{return Err(());}
 if task.reconcile(&policy,&scope("export.write"),1,rev,&token,&access,&mut host)!=WriteOutcome::Written || host.reads!=1 || host.writes!=0{return Err(());}drop(host);
 let mut auth=FixtureAuthority{scope:scope("export.reconcile"),live:true,version:2};let session=Session::bind(&mut auth,&scope("export.reconcile")).map_err(|_|())?;
 let output=task.deliver_result(&policy,&scope("export.reconcile"),1,task.snapshot().revision,&token,&access,&session,&mut auth,|p|vault.read_result(ID,OP,&digest,p).map_err(|_|())).map_err(|_|())?;
 let html=std::str::from_utf8(&output).map_err(|_|())?;if !html.contains("封面 · 第 2 张") || !matches!((html.find(BLUE),html.find(RED)),(Some(a),Some(b)) if a<b) || files(dir)!=1{return Err(());}
 auth.live=false;if task.deliver_result(&policy,&scope("export.reconcile"),1,task.snapshot().revision,&token,&access,&session,&mut auth,|_|panic!("revoked result read")).is_ok(){return Err(());}
 Ok(())
}
#[no_mangle] pub unsafe extern "C" fn fixture_recover(dir:*const c_char)->bool{if dir.is_null(){return false;}let Ok(dir)=unsafe{CStr::from_ptr(dir)}.to_str() else{return false;};recover(Path::new(dir)).is_ok()}
