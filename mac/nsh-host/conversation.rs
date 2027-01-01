//! Trusted built-in conversation display and session selection, without message writes.
use std::{cell::RefCell,collections::HashMap,ffi::{c_char,c_void,CStr,CString},rc::Rc,sync::{Arc,Mutex,atomic::{AtomicBool,AtomicU64,Ordering}}};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::{NSView,NSAutoresizingMaskOptions},AppOptions,AppView,Bundle,Limits};
use nsh_core::platform::Appearance;
use serde_json::{json,Value};
static NEXT:AtomicU64=AtomicU64::new(1);
type Callback=extern "C" fn(*mut c_void,u64,*const c_char);
struct State { value:Mutex<Value>, callback:Callback, context:usize, seen:AtomicBool }
struct View { app:Rc<AppView>,state:Arc<State> }
thread_local! { static VIEWS:RefCell<HashMap<u64,View>>=RefCell::new(HashMap::new()); }
fn token(value:&str)->bool {value.len()<=128&&value.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_')}
fn valid(value:&Value)->bool {
    let Some(generation)=value.get("generation").and_then(Value::as_str) else{return false;};
    let Some(current)=value.get("current").and_then(Value::as_str) else{return false;};
    let Some(sessions)=value.get("sessions").and_then(Value::as_array) else{return false;};
    !generation.is_empty()&&generation.len()<=20&&generation.bytes().all(|b|b.is_ascii_digit())&&token(current)&&sessions.len()<=512&&
    value.get("title").and_then(Value::as_str).is_some_and(|x|x.len()<=1024)&&
    value.get("history").and_then(Value::as_str).is_some_and(|x|x.len()<=1_000_000)&&
    sessions.iter().all(|s|s.get("id").and_then(Value::as_str).is_some_and(token)&&s.get("title").and_then(Value::as_str).is_some_and(|x|x.len()<=1024))&&
    sessions.iter().any(|s|s.get("id").and_then(Value::as_str)==Some(current))
}
fn selection(input:&Value,state:&Value)->Option<String> {
    let generation=state.get("generation")?.as_str()?;
    if input.get("generation")?.as_str()?!=generation{return None;}
    let id=input.get("id")?.as_str()?;
    if let Some(source)=id.strip_prefix('@') {
        if source.is_empty() || !token(source) || state.get("split")?.as_str()? != source {return None;}
        return Some(format!("{generation}|{id}"));
    }
    if !token(id)||!state.get("sessions")?.as_array()?.iter().any(|s|s.get("id").and_then(Value::as_str)==Some(id)){return None;}
    Some(format!("{generation}|{id}"))
}
#[no_mangle]
pub unsafe extern "C" fn pawko_chat_create(parent:*mut c_void,callback:Callback,context:*mut c_void)->u64 {
    if parent.is_null(){return 0;}let Some(mtm)=MainThreadMarker::new()else{return 0;};
    let Ok(caps)=nsh_engine::parse_capabilities(r#"{"host":["conversation.snapshot","conversation.select"]}"#)else{return 0;};
    let mut bundle=Bundle::source(include_str!(env!("PAWKO_NSH_CHAT_JS")).to_owned());
    bundle.policy.declared=Some(caps.clone());bundle.policy.granted=Some(caps);
    nsh_platform_macos::set_ui_sets(vec![nsh_base::registry()]);
    let id=NEXT.fetch_add(1,Ordering::Relaxed);let Some(data_dir)=crate::private_view_dir("chat",id)else{return 0;};
    let app=AppView::new(mtm,AppOptions{data_dir:Some(data_dir),cache:nsh_engine::CacheOptions::off(),limits:Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()},app_id:"local.pawko.conversation".into(),appearance:Appearance::Dark,..AppOptions::default()});
    if app.set_theme_overrides(Some(crate::theme::MAC_THEME)).is_err(){return 0;}
    let state=Arc::new(State{value:Mutex::new(Value::Null),callback,context:context as usize,seen:AtomicBool::new(false)});
    let host=app.host();let copy=state.clone();
    host.handle("conversation.snapshot",move|call|{copy.seen.store(true,Ordering::Release);call.resolve(copy.value.lock().map(|v|v.clone()).unwrap_or(Value::Null));});
    let copy=state.clone();host.handle("conversation.select",move|call|{
        let message=copy.value.lock().ok().and_then(|v|selection(call.data(),&v));
        if let Some(text)=message.and_then(|v|CString::new(v).ok()){
            (copy.callback)(copy.context as *mut c_void,id,text.as_ptr());call.resolve(Value::Null);
        }else{call.reject("会话已变化");}
    });
    let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());
    child.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable|NSAutoresizingMaskOptions::ViewHeightSizable);
    parent.addSubview(&child);app.load(bundle.into());VIEWS.with(|v|{v.borrow_mut().insert(id,View{app,state});});id
}
#[no_mangle]
pub unsafe extern "C" fn pawko_chat_update(id:u64,data:*const c_char)->bool {
    if data.is_null(){return false;}let Ok(text)=unsafe{CStr::from_ptr(data)}.to_str()else{return false;};
    let Ok(value)=serde_json::from_str::<Value>(text)else{return false;};if !valid(&value){return false;}
    VIEWS.with(|v|{let views=v.borrow();let Some(view)=views.get(&id)else{return false;};
        let Ok(mut current)=view.state.value.lock()else{return false;};*current=value;
        view.app.host().send("conversation.changed",json!(null)).is_ok()})
}
#[no_mangle] pub extern "C" fn pawko_chat_seen(id:u64)->bool {VIEWS.with(|v|v.borrow().get(&id).is_some_and(|x|x.state.seen.load(Ordering::Acquire)))}
#[no_mangle] pub extern "C" fn pawko_chat_destroy(id:u64){VIEWS.with(|v|{if let Some(view)=v.borrow_mut().remove(&id){view.app.stop();view.app.view().removeFromSuperview();}})}
#[cfg(test)] mod tests {use super::*;
#[test] fn rejects_old_or_unknown_session(){let s=json!({"generation":"3","current":"","title":"主对话","history":"","sessions":[{"id":"","title":"主对话"},{"id":"task-a","title":"任务"}]});assert!(valid(&s));assert!(selection(&json!({"generation":"3","id":"task-a"}),&s).is_some());assert!(selection(&json!({"generation":"2","id":"task-a"}),&s).is_none());assert!(selection(&json!({"generation":"3","id":"task-b"}),&s).is_none());
let split=json!({"generation":"3","current":"","title":"主对话","history":"","split":"m7","sessions":[{"id":"","title":"主对话"}]});
assert_eq!(selection(&json!({"generation":"3","id":"@m7"}),&split).as_deref(),Some("3|@m7"));
assert!(selection(&json!({"generation":"3","id":"@m8"}),&split).is_none());
assert!(selection(&json!({"generation":"3","id":"@m7"}),&s).is_none());}}
