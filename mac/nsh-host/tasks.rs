//! Built-in task selection view; no task mutation or authority is delegated to it.
use std::{cell::RefCell,collections::HashMap,ffi::{c_char,c_void,CStr,CString},rc::Rc,sync::{Arc,Mutex,atomic::{AtomicBool,AtomicU64,Ordering}}};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::{NSView,NSAutoresizingMaskOptions},AppOptions,AppView,Bundle,Limits};
use serde_json::{json,Value};
static NEXT:AtomicU64=AtomicU64::new(1);
type Callback=extern "C" fn(*mut c_void,u64,*const c_char);
struct State { value:Mutex<Value>, mode:&'static str, callback:Callback, context:usize, seen:AtomicBool }
struct View { app:Rc<AppView>,state:Arc<State> }
thread_local! { static VIEWS:RefCell<HashMap<u64,View>>=RefCell::new(HashMap::new()); }
fn valid(value:&Value)->bool {
    let Some(generation)=value.get("generation").and_then(Value::as_str) else{return false};
    let Some(cards)=value.get("cards").and_then(Value::as_array) else{return false};
    let Some(selected)=value.get("selected").and_then(Value::as_u64) else{return false};
    matches!(value.get("mode").and_then(Value::as_str),Some("list"|"detail"))&&
    !generation.is_empty()&&generation.len()<=20&&generation.bytes().all(|c|c.is_ascii_digit())&&cards.len()<=512&&
    (cards.is_empty()&&selected==0||selected<cards.len() as u64)&&cards.iter().all(|c|
        ["id","title","group","body"].iter().all(|key|c.get(*key).and_then(Value::as_str).is_some_and(|s|s.len()<=65536))&&
        c.get("actions").and_then(Value::as_array).is_some_and(|a|a.len()<=64&&a.iter().all(|x|x.as_str().is_some_and(|s|s.len()<=512))))
}
fn selected(input:&Value,state:&Value,action:bool)->Option<String> {
    if state.get("mode")?.as_str()?!=if action {"detail"}else{"list"}{return None;}
    let generation=state.get("generation")?.as_str()?;
    if input.get("generation")?.as_str()?!=generation{return None;}
    let index=input.get("index")?.as_u64()? as usize;
    let card=state.get("cards")?.as_array()?.get(index)?;
    if input.get("id")?.as_str()?!=card.get("id")?.as_str()?{return None;}
    if action {
        if state.get("selected")?.as_u64()? as usize != index{return None;}
        let action=input.get("action")?.as_u64()? as usize;
        card.get("actions")?.as_array()?.get(action)?.as_str()?;
        Some(format!("action,{generation},{index},{action}"))
    } else {Some(format!("select,{generation},{index}"))}
}
#[no_mangle]
pub unsafe extern "C" fn pawko_tasks_create(parent:*mut c_void,mode:u32,callback:Callback,context:*mut c_void)->u64 {
    if parent.is_null()||mode>1{return 0;}let Some(mtm)=MainThreadMarker::new()else{return 0;};
    let Ok(declared)=nsh_engine::parse_capabilities(r#"{"host":["tasks.snapshot","tasks.select","tasks.action"]}"#)else{return 0;};
    let (mode,granted)=if mode==0 {("list",r#"{"host":["tasks.snapshot","tasks.select"]}"#)} else {("detail",r#"{"host":["tasks.snapshot","tasks.action"]}"#)};
    let Ok(granted)=nsh_engine::parse_capabilities(granted)else{return 0;};
    let mut bundle=Bundle::source(include_str!(env!("PAWKO_NSH_TASKS_JS")).to_owned());
    bundle.policy.declared=Some(declared);bundle.policy.granted=Some(granted);
    nsh_platform_macos::set_ui_sets(vec![nsh_base::registry()]);
    let id=NEXT.fetch_add(1,Ordering::Relaxed);
    let data_dir=std::env::temp_dir().join(format!("pawko-task-view-{}-{id}",std::process::id()));
    let app=AppView::new(mtm,AppOptions{data_dir:Some(data_dir),cache:nsh_engine::CacheOptions::off(),limits:Limits{memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()},app_id:"local.pawko.tasks".into(),..AppOptions::default()});
    let state=Arc::new(State{value:Mutex::new(Value::Null),mode,callback,context:context as usize,seen:AtomicBool::new(false)});
    let host=app.host();let copy=state.clone();
    host.handle("tasks.snapshot",move|call|{copy.seen.store(true,Ordering::Release);call.resolve(copy.value.lock().map(|v|v.clone()).unwrap_or(Value::Null));});
    for (name,action) in [("tasks.select",false),("tasks.action",true)] {
        let copy=state.clone();
        host.handle(name,move|call|{
            let message=copy.value.lock().ok().and_then(|v|selected(call.data(),&v,action));
            if let Some(text)=message.and_then(|v|CString::new(v).ok()){
                (copy.callback)(copy.context as *mut c_void,id,text.as_ptr());call.resolve(Value::Null);
            }else{call.reject("任务列表已变化");}
        });
    }
    let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());
    child.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable|NSAutoresizingMaskOptions::ViewHeightSizable);
    parent.addSubview(&child);app.load(bundle.into());VIEWS.with(|v|{v.borrow_mut().insert(id,View{app,state});});id
}
#[no_mangle]
pub unsafe extern "C" fn pawko_tasks_update(id:u64,data:*const c_char)->bool {
    if data.is_null(){return false;}let Ok(text)=unsafe{CStr::from_ptr(data)}.to_str()else{return false;};
    let Ok(value)=serde_json::from_str::<Value>(text)else{return false;};if !valid(&value){return false;}
    VIEWS.with(|v|{let views=v.borrow();let Some(view)=views.get(&id)else{return false;};
        if value.get("mode").and_then(Value::as_str)!=Some(view.state.mode){return false;}
        let Ok(mut current)=view.state.value.lock()else{return false;};*current=value;
        view.app.host().send("tasks.changed",json!(null)).is_ok()})
}
#[no_mangle]
pub extern "C" fn pawko_tasks_seen(id:u64)->bool {VIEWS.with(|v|v.borrow().get(&id).is_some_and(|view|view.state.seen.load(Ordering::Acquire)))}
#[no_mangle]
pub extern "C" fn pawko_tasks_destroy(id:u64){VIEWS.with(|v|{if let Some(view)=v.borrow_mut().remove(&id){view.app.stop();view.app.view().removeFromSuperview();}})}
#[cfg(test)] mod tests {use super::*;
#[test] fn rejects_stale_or_wrong_selection(){let mut s=json!({"generation":"5","mode":"list","selected":0,"cards":[{"id":"a","title":"A","group":"","body":"B","actions":["go"]}]});assert!(valid(&s));assert!(selected(&json!({"generation":"5","index":0,"id":"a"}),&s,false).is_some());assert!(selected(&json!({"generation":"4","index":0,"id":"a"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"b"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":0}),&s,true).is_none());s["mode"]=json!("detail");assert!(selected(&json!({"generation":"5","index":0,"id":"a"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":0}),&s,true).is_some());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":1}),&s,true).is_none());}}
