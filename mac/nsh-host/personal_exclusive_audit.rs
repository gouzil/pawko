//! Test-only host of a hand-written page and the pinned shared Rust service.
use std::{cell::RefCell,collections::HashMap,ffi::{c_char,c_void,CStr},rc::Rc,sync::{Arc,Mutex,atomic::{AtomicU64,Ordering}}};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::NSView,AppOptions,AppView,Bundle,Limits};
use pawko_personal_shared::{exclusive::ExclusiveHost,page,policy::Scope,Ticket};
use serde_json::{json,Value};
static NEXT:AtomicU64=AtomicU64::new(1);
type Callback=extern "C" fn(*mut c_void,u64,u32);
struct State { host:ExclusiveHost,read:Ticket,write:Ticket,calc:Ticket,write_scope:Scope,identity:String,active:bool,paused:bool,armed:bool,last:u32,hold:bool,pending:Option<nsh_engine::HostCall> }
struct View { app:Rc<AppView>,state:Arc<Mutex<State>> }
thread_local! { static VIEWS:RefCell<HashMap<u64,View>>=RefCell::new(HashMap::new()); }
fn scope(user:&str,action:&str)->Scope {Scope{user:user.into(),device:"test-device".into(),page:"test-view".into(),action:action.into(),task:"test-task".into(),resource:"test-app".into()}}
fn issue(host:&mut ExclusiveHost,user:&str,action:&str)->Result<Ticket,String> {let s=scope(user,action);host.execute(|service|{service.grant(s.clone())?;service.authorize(s)})}
fn code(result:&Value)->u32 {
    let amounts=result.get("amounts");
    if amounts==Some(&json!([10000,10000,10000])){1}
    else if amounts==Some(&json!([12000,12000,6000])){2}
    else if amounts==Some(&json!([8824,8823,12353])){3}
    else {0}
}
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_personal65_create(parent:*mut c_void,db:*const c_char,user:u32,defaults:u32,initialize:bool,callback:Callback,context:*mut c_void)->u64 {
    if parent.is_null()||db.is_null()||user>1||defaults>1||VIEWS.with(|v|!v.borrow().is_empty()){return 0;}
    let Some(mtm)=MainThreadMarker::new() else{return 0;};
    let Ok(path)=unsafe{CStr::from_ptr(db)}.to_str() else{return 0;};
    let identity=if user==0 {"alice"}else{"bob"};
    let path=std::path::Path::new(path);
    let approved=std::env::var_os("PAWKO_NSH_FIRST_INSTALL").and_then(|p|std::fs::read(p).ok()).as_deref()==Some(b"test-first-install");
    if !approved{return 0;}
    if initialize{return 0;} // Test provisioning is a separate first-install step.
    let Ok(mut host)=ExclusiveHost::acquire(path,identity,"test-device") else{return 0;};
    let approved=std::env::var_os("PAWKO_NSH_RECOVERY_APPROVED").and_then(|p|std::fs::read(p).ok()).as_deref()==Some(b"test-recovery-approved");
    if !approved||host.recover().is_err(){return 0;}
    let (Ok(read),Ok(write),Ok(calc))=(issue(&mut host,identity,"draft.read"),issue(&mut host,identity,"draft.write"),issue(&mut host,identity,"split.calculate")) else{return 0;};
    let state=Arc::new(Mutex::new(State{host,read,write,calc,write_scope:scope(identity,"draft.write"),identity:identity.into(),active:true,paused:false,armed:false,last:0,hold:false,pending:None}));
    let caps=match nsh_engine::parse_capabilities(r#"{"host":["pawko.split.open","pawko.split.update","probe.defaults","probe.report"]}"#){Ok(c)=>c,Err(_)=>return 0};
    let mut bundle=Bundle::source(include_str!(env!("PAWKO_NSH_PERSONAL_JS")).to_owned());bundle.policy.declared=Some(caps.clone());bundle.policy.granted=Some(caps);
    let Some(data_dir)=std::env::var_os("PAWKO_NSH_TEST_DATA") else{return 0;};
    nsh_platform_macos::set_ui_sets(vec![nsh_base::registry()]);
    let limits=Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:1000,max_op_values:10000,max_canvas_ops:1000,..Limits::default()};
    let app=AppView::new(mtm,AppOptions{limits,data_dir:Some(data_dir.into()),cache:nsh_engine::CacheOptions::off(),app_id:"local.pawko.personaltest".into(),..AppOptions::default()});
    let id=NEXT.fetch_add(1,Ordering::Relaxed);
    let host=app.host();
    host.handle("probe.defaults",move |call|call.resolve(json!({"weights":if defaults==0 {[1,1,1]}else{[2,2,1]}})));
    let callback_context=context as usize;
    for (name,update) in [("pawko.split.open",false),("pawko.split.update",true)] {
        let shared=state.clone();host.handle(name,move |call|{
            let Ok(mut state)=shared.lock() else {call.reject("test operation denied");return;};
            if update && state.hold && state.pending.is_none() {
                state.hold=false;state.pending=Some(call);callback(callback_context as *mut c_void,id,5);return;
            }
            let State{host,read,write,calc,active,paused,..}=&mut *state;
            let result=if !*active||*paused {Err("closed".to_owned())} else {
                host.execute(|service|page::handle(service,read,write,calc,"test-app","synthetic","trusted fixture",&["alice".into(),"bob".into(),"child".into()],call.data(),update))
            };
            match result {
                Ok(value)=>{state.last=code(&value);call.resolve(value);}
                Err(_)=>{state.last=4;call.reject("test operation denied");}
            }
        });
    }
    let shared=state.clone();let context=context as usize;
    host.handle("probe.report",move |call|{
        let expected=shared.lock().map(|s|if s.active{s.last}else{0}).unwrap_or(0);
        let observed=if call.data().get("ok").and_then(Value::as_bool)==Some(false){4}
            else {code(&json!({"amounts":call.data().get("amounts")}))};
        call.resolve(Value::Null);callback(context as *mut c_void,id,if observed==expected{observed}else{0});
    });
    let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);app.load(bundle.into());
    VIEWS.with(|views|{views.borrow_mut().insert(id,View{app,state});});id
}
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_personal_create(parent:*mut c_void,db:*const c_char,user:u32,defaults:u32,callback:Callback,context:*mut c_void)->u64 {
    unsafe{pawko_nsh_test_personal65_create(parent,db,user,defaults,false,callback,context)}
}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_exclusive_hold(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||s.pending.is_some(){return false;}s.hold=true;true})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_exclusive_release(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};let Some(call)=s.pending.take()else{return false;};
    let State{host,read,write,calc,active,paused,..}=&mut *s;
    let result=if !*active||*paused {Err("closed".to_owned())} else {host.execute(|service|page::handle(service,read,write,calc,"test-app","synthetic","trusted fixture",&["alice".into(),"bob".into(),"child".into()],call.data(),true))};
    match result {Ok(value)=>{s.last=code(&value);call.resolve(value);},Err(_)=>{s.last=4;call.reject("test operation denied");}};true
})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal65_pause(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active{return false;}s.paused=true;true})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal65_resume(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||s.armed||false{return false;}s.paused=false;true})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal65_arm(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||!s.paused{return false;}match s.host.execute(|service|service.arm_authority()){Ok(())=>{s.armed=true;true},Err(_)=>{s.active=false;false}}})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal_revoke(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||!s.paused||!s.armed{return false;}let scope=s.write_scope.clone();let result=s.host.execute(|service|service.revoke(&scope));s.armed=false;if result.is_err(){s.active=false;drop(s);view.app.stop();false}else{true}})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal_switch(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||!s.paused||!s.armed{return false;}let next=if s.identity=="alice"{"bob"}else{"alice"};let result=s.host.execute(|service|service.switch_identity(next,"test-device"));s.armed=false;if result.is_err(){s.active=false;drop(s);view.app.stop();false}else{s.identity=next.into();true}})}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal65_refresh(id:u64)->bool {VIEWS.with(|v|{let v=v.borrow();let Some(view)=v.get(&id)else{return false;};let Ok(mut s)=view.state.lock()else{return false;};if !s.active||!s.paused||s.armed{return false;}let identity=s.identity.clone();
    let result=(||{issue(&mut s.host,&identity,"draft.read")?;issue(&mut s.host,&identity,"draft.write")?;issue(&mut s.host,&identity,"split.calculate")?;Ok::<_,String>(())})();
    match result {Ok(())=>true,Err(_)=>{s.active=false;drop(s);view.app.stop();false}}
})}
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_personal65_recover(db:*const c_char,user:u32)->bool {
    if db.is_null()||user>1||VIEWS.with(|v|!v.borrow().is_empty()){return false;}
    let approved=std::env::var_os("PAWKO_NSH_RECOVERY_APPROVED").and_then(|p|std::fs::read(p).ok()).as_deref()==Some(b"test-recovery-approved");
    let installed=std::env::var_os("PAWKO_NSH_FIRST_INSTALL").and_then(|p|std::fs::read(p).ok()).as_deref()==Some(b"test-first-install");
    if !approved||!installed{return false;}let Ok(path)=unsafe{CStr::from_ptr(db)}.to_str()else{return false;};
    let identity=if user==0{"alice"}else{"bob"};let Ok(mut host)=ExclusiveHost::acquire(std::path::Path::new(path),identity,"test-device")else{return false;};host.recover().is_ok()
}
#[no_mangle]
pub extern "C" fn pawko_nsh_test_personal_destroy(id:u64) {VIEWS.with(|views|{if let Some(view)=views.borrow_mut().remove(&id){if let Ok(mut state)=view.state.lock(){state.active=false;}view.app.stop();view.app.view().removeFromSuperview();}})}
