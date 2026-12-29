use std::{cell::RefCell,ffi::{c_char,c_void,CStr},fs,path::{Path,PathBuf},rc::Rc,sync::{Arc,Mutex,atomic::{AtomicBool,AtomicU64,Ordering}},time::{SystemTime,UNIX_EPOCH}};
use nsh_engine::{Bundle,HostCall};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::NSView,AppOptions,AppView,Limits,set_ui_sets};
use nsh_package::{App,Contents,HostProfile,PublicKey,SecretKey,build,certify};
use pawko_personal_shared::{Service,Ticket,exclusive::ExclusiveHost,page,policy::Scope,conversation::{self,Request,BaseVersion},recovery::{StartupLease,StartupOutcome,TrustInput}};
use pawko_personal_trust::{StoreAccess,accept,open_store,verify};
use rusqlite::Connection;
use serde_json::{json,Value};use sha2::{Digest,Sha256};
#[cfg(feature="model-n08")]
mod probe;
#[cfg(feature="model-n08")]
const APP:&str="com.example.n07.healthy";
#[cfg(not(feature="model-n08"))]
const APP:&str="com.example.chat-split";
const IDS:[&str;3]=["adult1","adult2","child"];
static VIEWS:AtomicU64=AtomicU64::new(0);
struct Tickets {read:Ticket,write:Ticket,calc:Ticket}
struct Shared {h:ExclusiveHost, tickets:Option<Tickets>, old:Option<Tickets>, live:u64, pending:Option<HostCall>, armed:bool, calls:Vec<(String,Value)>}
struct View {app:Rc<AppView>, id:u64, start:Ticket, lease:StartupLease}
struct Live { shared:Arc<Mutex<Shared>>,view:Option<View>,root:PublicKey,caps:Option<Value>,base:PathBuf,packages:[Vec<u8>;2],fresh:bool }
thread_local! {static LIVE:RefCell<Option<Live>>=const {RefCell::new(None)};}
static USED:AtomicBool=AtomicBool::new(false);
fn digest(v:&[u8])->String{format!("{:x}",Sha256::digest(v))}
fn scope(task:&str,action:&str)->Scope{Scope{user:"alice".into(),device:"isolated".into(),page:"split".into(),action:action.into(),task:task.into(),resource:APP.into()}}
fn issue(h:&mut ExclusiveHost,task:&str,action:&str)->Ticket{h.execute(|s|{let p=scope(task,action);s.grant(p.clone())?;s.authorize(p)}).unwrap()}
fn trust<'a>(dir:&'a Path,root:&'a PublicKey,caps:&'a Option<Value>)->TrustInput<'a>{TrustInput{directory:dir,root,approved:caps,runtime:"0.11.1"}}
fn ids()->[String;3]{IDS.map(str::to_owned)}
fn count(base:&Path)->i64{Connection::open_with_flags(base.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap().query_row("SELECT count(*) FROM fixture_writes",[],|r|r.get(0)).unwrap()}
fn current(base:&Path)->Option<Value>{let db=Connection::open_with_flags(base.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let mut q=db.prepare("SELECT inputs FROM drafts WHERE user='alice' AND app=?1").unwrap();let mut rows=q.query([APP]).unwrap();rows.next().unwrap().map(|r|serde_json::from_str::<Value>(&r.get::<_,String>(0).unwrap()).unwrap())}
fn activate(h:&mut ExclusiveHost,root:&PublicKey,caps:&Option<Value>,base:&Path,pkg:&[u8],request:&str,prior:Option<&[u8]>) {
 let dir=base.join("trust");let t=trust(&dir,root,caps);let q=issue(h,request,"conversation.queue");let o=issue(h,request,"version.open");
 let req=Request{prompt:"synthetic test request".into(),base:prior.map(|p|BaseVersion{build:1,package_sha256:digest(p)})};
 assert!(conversation::enqueue(h,&q,&o,APP,request,&req,&t).unwrap());
 let p=issue(h,request,"version.preview");h.execute(|s|s.preview_candidate(&p,APP,request,pkg,&digest(pkg),&t)).unwrap();
 let e=issue(h,request,"version.enable");h.execute(|s|s.prepare_recovery(&e,APP,request,&digest(pkg),&t)).unwrap();assert!(h.execute(|s|s.resume_recovery(&e,APP,request,&digest(pkg),&t)).unwrap());
}
fn initialize(base:&Path,root:&PublicKey,caps:&Option<Value>,packages:&[Vec<u8>;2],fresh:bool)->Shared {
 fs::create_dir(base).unwrap();drop(Service::initialize(&base.join("state.sqlite"),"alice","isolated").unwrap());fs::write(base.join("authority.lock"),b"").unwrap();
 let bootstrap=SecretKey::generate().unwrap();let key=SecretKey::generate().unwrap();let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();let cert=certify(&bootstrap,&key.public(),&["com.example.bootstrap".into()],now-60,now+3600);
 let seed=build(&Contents::new(App{id:"com.example.bootstrap".into(),name:"Seed".into(),version:"1".into(),build:1},""),&key,&cert).unwrap();
 let mut ts=open_store(&base.join("trust"),StoreAccess::AuthorizedFirstInitialization).unwrap();ts.add_root(bootstrap.public());accept(&mut ts,&seed,"","com.example.bootstrap",&HostProfile::new("0.11.1"),&None).unwrap();drop(ts);
 let mut h=ExclusiveHost::acquire(base,"alice","isolated").unwrap();h.recover().unwrap();
 #[cfg(not(feature="model-n08"))]
 if !fresh {let w=issue(&mut h,"view","draft.write");let data=json!({"total":30000,"ids":IDS,"weights":[5,6,7]});h.execute(|s|s.save_draft(&w,APP,"synthetic","trusted fixture",&data.to_string())).unwrap();}
 let db=Connection::open(base.join("state.sqlite")).unwrap();db.execute_batch("CREATE TABLE fixture_writes(n INTEGER); CREATE TRIGGER fixture_update AFTER UPDATE ON drafts BEGIN INSERT INTO fixture_writes VALUES(1); END; CREATE TRIGGER fixture_insert AFTER INSERT ON drafts BEGIN INSERT INTO fixture_writes VALUES(1); END;").unwrap();drop(db);
 assert_eq!(count(base),0);if fresh {assert!(current(base).is_none());}
 activate(&mut h,root,caps,base,if fresh{&packages[1]}else{&packages[0]},"install",None);
 Shared{h,tickets:None,old:None,live:0,pending:None,armed:false,calls:vec![]}
}
fn answer(shared:&Arc<Mutex<Shared>>,id:u64,call:HostCall){
 let mut s=shared.lock().unwrap();if s.live!=id {call.reject("view closed");return;}
 if call.name()=="pawko.split.update" && s.armed {s.armed=false;s.pending=Some(call);return;}
 let raw=serde_json::to_vec(call.data()).unwrap();let Shared{h,tickets,..}=&mut *s;let t=tickets.as_ref().unwrap();
 let reply=page::dispatch_json(h,call.name(),call.is_post(),&t.read,&t.write,&t.calc,APP,"synthetic","test",&ids(),&raw);
 match reply {Ok(b)=>{let value:Value=serde_json::from_slice(&b).unwrap();s.calls.push((call.name().into(),value.clone()));call.resolve(value)},Err(e)=>{s.calls.push((call.name().into(),json!({"denied":true})));call.reject(e)}}
}
fn attach(parent:*mut c_void, shared:Arc<Mutex<Shared>>, root:&PublicKey,caps:&Option<Value>,base:&Path,pkg:&[u8],index:usize,data:&Path)->View {
 let dir=base.join("trust");let t=trust(&dir,root,caps);let mut s=shared.lock().unwrap();let st=issue(&mut s.h,"view","version.start");let op=issue(&mut s.h,"view","version.open");
 let prepared=s.h.execute(|x|x.begin_start(&st,&op,APP,&digest(pkg),if index==0{"view-one"}else if cfg!(feature="model-n08") && std::env::var("N08_STEP").as_deref()==Ok("reopen") {"view-reopen"}else{"view-two"},&t)).unwrap();assert_eq!(prepared.package,pkg);
 let r=issue(&mut s.h,"view","draft.read");let w=issue(&mut s.h,"view","draft.write");let c=issue(&mut s.h,"view","split.calculate");s.tickets=Some(Tickets{read:r,write:w,calc:c});
 let mut store=open_store(&dir,StoreAccess::Existing).unwrap();store.add_root(root.clone());let v=verify(&store,&prepared.package,"",APP,&HostProfile::new("0.11.1"),caps).unwrap();assert_eq!(v.app.build,index as u64+1);
 #[cfg(not(feature="model-n08"))]
 let expected=if index==0{include_bytes!(env!("SIGNED_JS1")).as_slice()}else{include_bytes!(env!("SIGNED_JS2")).as_slice()};
 #[cfg(not(feature="model-n08"))]
 assert_eq!(v.source.as_bytes(),expected);
 #[cfg(feature="model-n08")]
 probe::check_source(&v,index);
 let captext=serde_json::to_string(caps.as_ref().unwrap()).unwrap();
 #[cfg(feature="direct-package-test")]
 let bundle={
  // The engine and personal trust use distinct Cargo sources of nsh-package; reverify the same bytes for the engine type.
  let mut store=nsh_engine::package::TrustStore::new();
  store.add_root(nsh_engine::package::PublicKey::from_base64(&root.to_base64()).unwrap());
  let engine_verified=store.verify(&prepared.package,"").unwrap();
  assert_eq!(engine_verified.app.id,APP);assert_eq!(engine_verified.app.build,index as u64+1);assert_eq!(engine_verified.capabilities,*caps);
  let mut b=Bundle::from_package(&engine_verified).unwrap();assert_eq!(b.package.as_ref().unwrap().build,index as u64+1);
  b.policy.granted=Some(nsh_engine::parse_capabilities(&captext).unwrap());b
 };
 #[cfg(not(feature="direct-package-test"))]
 let bundle=Bundle::source(v.source).with_capabilities_json(Some(&captext)).unwrap();
 let mtm=MainThreadMarker::new().unwrap();set_ui_sets(vec![nsh_base::registry()]);let limits=Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()};
 let app=AppView::new(mtm,AppOptions{limits,data_dir:Some(data.into()),cache:nsh_engine::CacheOptions::off(),app_id:APP.into(),..AppOptions::default()});let id=VIEWS.fetch_add(1,Ordering::SeqCst)+1;s.live=id;s.calls.clear();drop(s);
 let host=app.host();for name in ["pawko.split.open","pawko.split.update"]{let state=shared.clone();host.handle(name,move |call|answer(&state,id,call));}
 let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);app.load(bundle.into());View{app,id,start:st,lease:prepared.lease}
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn fence_create(parent:*mut c_void,base:*const c_char,data:*const c_char,fresh:bool)->bool {
 if parent.is_null()||base.is_null()||data.is_null()||USED.swap(true,Ordering::SeqCst){return false;}
 let base=PathBuf::from(unsafe{CStr::from_ptr(base)}.to_str().unwrap());let data=PathBuf::from(unsafe{CStr::from_ptr(data)}.to_str().unwrap());
 let root=PublicKey::from_base64(include_str!(env!("FENCE_ROOT")).trim()).unwrap();let caps=Some(serde_json::from_slice(include_bytes!(env!("FENCE_CAPS"))).unwrap());
 let packages=[include_bytes!(env!("FENCE_PKG1")).to_vec(),include_bytes!(env!("FENCE_PKG2")).to_vec()];
 #[cfg(feature="direct-package-test")]
 {
  let mut trusted=nsh_package::TrustStore::new();trusted.add_root(root.clone());
  let mut tampered=packages[0].clone();let last=tampered.len()-1;tampered[last]^=1;
  assert!(verify(&trusted,&tampered,"",APP,&HostProfile::new("0.11.1"),&caps).is_err());
  #[cfg(not(feature="model-n08"))]
  {
  let expired_root=PublicKey::from_base64(include_str!(env!("FENCE_EXPIRED_ROOT")).trim()).unwrap();
  let mut expired=nsh_package::TrustStore::new();expired.add_root(expired_root);
  for pkg in [include_bytes!(env!("FENCE_EXPIRED1")).as_slice(),include_bytes!(env!("FENCE_EXPIRED2")).as_slice()] {
   assert!(expired.verify(pkg,"").is_ok());
   assert_eq!(verify(&expired,pkg,"",APP,&HostProfile::new("0.11.1"),&caps).unwrap_err(),"certificate not currently valid");
  }
  println!("TAMPER_AND_EXPIRED_REJECTED_BEFORE_LOAD");
  }
 }
 #[cfg(feature="model-n08")]
 let state=probe::installation(&base,&root,&caps,&packages,fresh);
 #[cfg(not(feature="model-n08"))]
 let state=initialize(&base,&root,&caps,&packages,fresh);let shared=Arc::new(Mutex::new(state));let index=if fresh{1}else{0};let view=attach(parent,shared.clone(),&root,&caps,&base,&packages[index],index,&data);
 LIVE.with(|v|*v.borrow_mut()=Some(Live{shared,view:Some(view),root,caps,base,packages,fresh}));true
}
#[unsafe(no_mangle)] pub extern "C" fn fence_open_ready()->bool {LIVE.with(|v|{let v=v.borrow();let Some(v)=v.as_ref()else{return false;};let s=v.shared.lock().unwrap();let amounts=if v.fresh{json!([12000,12000,6000])}else{json!([8333,10000,11667])};s.calls.first().is_some_and(|c|c.0=="pawko.split.open" && c.1["amounts"]==amounts)})}
#[unsafe(no_mangle)] pub extern "C" fn fence_healthy()->bool {LIVE.with(|v|{let v=v.borrow();let v=v.as_ref().unwrap();let view=v.view.as_ref().unwrap();let mut s=v.shared.lock().unwrap();let dir=v.base.join("trust");let t=trust(&dir,&v.root,&v.caps);s.h.execute(|s|s.finish_start(&view.start,&view.lease,StartupOutcome::Healthy,&t)).is_ok()})}
#[unsafe(no_mangle)] pub extern "C" fn fence_hold()->bool {LIVE.with(|v|{let v=v.borrow();let Some(v)=v.as_ref()else{return false;};let mut s=v.shared.lock().unwrap();if s.pending.is_some(){return false;}s.armed=true;true})}
#[unsafe(no_mangle)] pub extern "C" fn fence_pending()->bool {LIVE.with(|v|v.borrow().as_ref().is_some_and(|v|v.shared.lock().unwrap().pending.is_some()))}
#[unsafe(no_mangle)] pub unsafe extern "C" fn fence_upgrade(parent:*mut c_void,data:*const c_char)->bool {LIVE.with(|v|{
 let mut v=v.borrow_mut();let v=v.as_mut().unwrap();if v.fresh{return false;}
 {let mut s=v.shared.lock().unwrap();if s.pending.is_none(){return false;}s.live=0;s.old=s.tickets.take();}
 let oldview=v.view.take().unwrap();oldview.app.stop();oldview.app.view().removeFromSuperview();
 {let mut s=v.shared.lock().unwrap();activate(&mut s.h,&v.root,&v.caps,&v.base,&v.packages[1],"upgrade",Some(&v.packages[0]));assert_eq!(count(&v.base),0);}
 let data=unsafe{CStr::from_ptr(data)}.to_str().unwrap();v.view=Some(attach(parent,v.shared.clone(),&v.root,&v.caps,&v.base,&v.packages[1],1,Path::new(data)));true
})}
#[unsafe(no_mangle)] pub extern "C" fn fence_reject_old()->bool {LIVE.with(|v|{
 let v=v.borrow();let v=v.as_ref().unwrap();let mut s=v.shared.lock().unwrap();let Some(call)=s.pending.take()else{return false;};
 {
  let Shared{h,old,..}=&mut *s;let t=old.as_ref().unwrap();let raw=serde_json::to_vec(call.data()).unwrap();
  assert!(h.execute(|x|Ok(x.open_draft(&t.read,APP))).unwrap().is_err());
  assert!(h.execute(|x|Ok(x.save_draft(&t.write,APP,"old","old","{}"))).unwrap().is_err());
  assert!(h.execute(|x|Ok(x.calculate(&t.calc,APP,30000,0,&[1,1,1]))).unwrap().is_err());
  assert!(page::dispatch_json(h,call.name(),call.is_post(),&t.read,&t.write,&t.calc,APP,"old","old",&ids(),&raw).is_err());
  call.reject("old view revoked");assert_eq!(count(&v.base),0);assert_eq!(current(&v.base).unwrap()["weights"],json!([5,6,7]));h.recover().unwrap();
 }
 // Recovery issues fresh v2 view scopes; the retained v1 call never receives them.
 let r=issue(&mut s.h,"view","draft.read");let w=issue(&mut s.h,"view","draft.write");let c=issue(&mut s.h,"view","split.calculate");
 s.tickets=Some(Tickets{read:r,write:w,calc:c});true
})}
#[unsafe(no_mangle)] pub extern "C" fn fence_new_written()->bool {LIVE.with(|v|{let v=v.borrow();let v=v.as_ref().unwrap();let s=v.shared.lock().unwrap();let calls:Vec<_>=s.calls.iter().filter(|c|c.0=="pawko.split.update" && c.1.get("inputs").is_some()).collect();let saved=current(&v.base);count(&v.base)==1 && calls.len()==1 && saved.as_ref().is_some_and(|x|*x==calls[0].1["inputs"] && x["weights"]!=json!([5,6,7]) && x["total"]==30000)})}
#[cfg(feature="direct-package-test")]
#[unsafe(no_mangle)] pub extern "C" fn fence_revoke_pending()->bool {LIVE.with(|v|{
 let v=v.borrow();let Some(v)=v.as_ref()else{return false;};let mut s=v.shared.lock().unwrap();
 let Some(call)=s.pending.take()else{return false;};
 let raw=serde_json::to_vec(call.data()).unwrap();
 let Shared{h,tickets,..}=&mut *s;let Some(t)=tickets.as_ref()else{return false;};
 if h.execute(|x|x.revoke(&scope("view","draft.write"))).is_err(){return false;}
 let denied=page::dispatch_json(h,call.name(),call.is_post(),&t.read,&t.write,&t.calc,APP,"synthetic","test",&ids(),&raw).is_err();
 call.reject("scope revoked");denied && count(&v.base)==0 && current(&v.base).is_none()
})}
#[unsafe(no_mangle)] pub extern "C" fn fence_fresh_empty()->bool {LIVE.with(|v|{let v=v.borrow();let v=v.as_ref().unwrap();v.fresh && count(&v.base)==0 && current(&v.base).is_none()})}
#[unsafe(no_mangle)] pub extern "C" fn fence_close(){LIVE.with(|v|if let Some(mut v)=v.borrow_mut().take(){let mut s=v.shared.lock().unwrap();s.live=0;drop(s);if let Some(view)=v.view.take(){view.app.stop();view.app.view().removeFromSuperview();}})}
