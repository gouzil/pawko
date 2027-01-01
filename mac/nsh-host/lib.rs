#[cfg(feature = "chat-ui")]
mod conversation;
#[cfg(feature = "task-list")]
pub mod task_intent;
#[cfg(feature = "task-list")]
mod tasks;
mod theme;
#[cfg(feature = "desktop-view")]
mod desktop_view;
#[cfg(feature = "desktop-view")]
mod desktop_chat;
#[cfg(feature = "desktop-view-test")]
mod services_fixture;
#[cfg(feature = "desktop-view-test")]
mod interaction_fixture;
#[cfg(feature = "desktop-view-test")]
use pawko_album::policy; // The pinned test service imports crate::policy.
#[cfg(feature = "personal-audit")]
mod personal_audit;
#[cfg(feature = "personal65-audit")]
mod personal65_audit;
#[cfg(feature = "trust-audit")]
mod trust;
#[cfg(feature = "trust-audit")]
mod trust_audit;
// Built-in album view only. No package, URL, or runtime code is accepted here.
use std::{cell::RefCell, collections::HashMap, ffi::{c_char, c_void, CStr, CString}, rc::Rc, sync::{Arc, Mutex, atomic::{AtomicBool,AtomicU64,Ordering}}};
use nsh_platform_macos::{objc2::MainThreadMarker, objc2_app_kit::{NSView,NSAutoresizingMaskOptions}, set_ui_sets, AppOptions, AppView, Bundle, Limits};
use nsh_engine::HostCall;
use nsh_core::platform::Appearance;
use pawko_album::{Intent, Snapshot};
use serde_json::{json, Value};

static NEXT: AtomicU64=AtomicU64::new(1);
fn private_view_dir(kind:&str,id:u64)->Option<std::path::PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let time=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let path=std::env::temp_dir().join(format!("pawko-{kind}-{}-{id}-{time}",std::process::id()));
    let mut builder=std::fs::DirBuilder::new();builder.mode(0o700);builder.create(&path).ok()?;Some(path)
}
type Callback=extern "C" fn(*mut c_void,u64,u64,*const c_char);
struct Bridge { snapshot:Mutex<Value>, pending:Mutex<HashMap<u64,HostCall>>, callback:Callback, context:usize, seen:AtomicBool }
struct View { app:Rc<AppView>, bridge:Arc<Bridge> }
thread_local! { static VIEWS: RefCell<HashMap<u64,View>>=RefCell::new(HashMap::new()); }

fn token(s:&str)->bool { !s.is_empty() && s.len()<=128 && s.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_') }
fn payload(intent:Intent,current:&Value)->Option<String> {
    let state:Snapshot=serde_json::from_value(current.get("snapshot")?.clone()).ok()?;
    match intent {
        Intent::SelectCover{task_id,expected_term,expected_revision,view_id,cover} => {
            if task_id!=state.task_id||view_id!=state.view_id||expected_term!=state.term||expected_revision!=state.revision||!token(&task_id)||!token(&view_id)||cover==0||cover>state.count {return None;}
            Some(format!("select|{task_id}|{expected_term}|{expected_revision}|{view_id}|{cover}"))
        }
        Intent::ConfirmExport{task_id,expected_term,expected_revision,view_id} => {
            if task_id!=state.task_id||view_id!=state.view_id||expected_term!=state.term||expected_revision!=state.revision||!token(&task_id)||!token(&view_id) {return None;}
            Some(format!("confirm|{task_id}|{expected_term}|{expected_revision}|{view_id}|0"))
        }
    }
}
fn confirm_message(current:&Value)->Option<String> {
    let snapshot:Snapshot=serde_json::from_value(current.get("snapshot")?.clone()).ok()?;
    payload(Intent::ConfirmExport {
        task_id:snapshot.task_id,
        expected_term:snapshot.term,
        expected_revision:snapshot.revision,
        view_id:snapshot.view_id,
    },current)
}

#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_create(parent:*mut c_void, callback:Callback, context:*mut c_void)->u64 {
    if parent.is_null(){return 0;}
    let Some(mtm)=MainThreadMarker::new() else {return 0;};
    let caps=match nsh_engine::parse_capabilities(r#"{"host":["album.snapshot","album.intent","album.choose_photos"]}"#){Ok(v)=>v,Err(_)=>return 0};
    let mut bundle=Bundle::source(include_str!(env!("PAWKO_NSH_ALBUM_JS")).to_owned());
    bundle.policy.declared=Some(caps.clone());bundle.policy.granted=Some(caps);
    let limits=Limits { memory_bytes:64<<20, stack_bytes:2<<20, max_nodes:10000, max_op_values:200000, max_canvas_ops:10000, ..Limits::default() };
    set_ui_sets(vec![nsh_base::registry()]);
    let id=NEXT.fetch_add(1,Ordering::Relaxed);
    let Some(data_dir)=private_view_dir("album",id) else{return 0;};
    let app=AppView::new(mtm,AppOptions{limits,app_id:"local.pawko.album".into(),data_dir:Some(data_dir),cache:nsh_engine::CacheOptions::off(),appearance:Appearance::Dark,..AppOptions::default()});
    if app.set_theme_overrides(Some(crate::theme::MAC_THEME)).is_err(){return 0;}
    let bridge=Arc::new(Bridge{snapshot:Mutex::new(Value::Null),pending:Mutex::new(HashMap::new()),callback,context:context as usize,seen:AtomicBool::new(false)});
    let host=app.host();let state=bridge.clone();
    host.handle("album.snapshot",move |call|{
        state.seen.store(true,Ordering::Release);let mut value=state.snapshot.lock().map(|v|v.clone()).unwrap_or(Value::Null);
        if let Some(object)=value.as_object_mut(){object.insert("supports_photo_picker".into(),Value::Bool(true));}call.resolve(value);
    });
    let state=bridge.clone();let view_id=id;
    host.handle("album.choose_photos",move |call|{
        let allowed = !call.is_post() && state.snapshot.lock().ok().and_then(|v|v.get("snapshot").cloned())
            .and_then(|v|serde_json::from_value::<Snapshot>(v).ok())
            .is_some_and(|s| matches!(s.status,pawko_album::Status::Review) && !s.confirmed);
        if !allowed {call.reject("任务或页面已过期");return;}
        let request=NEXT.fetch_add(1,Ordering::Relaxed);
        if let Ok(mut pending)=state.pending.lock(){pending.insert(request,call);}else{return;}
        let text=c"choose";
        (state.callback)(state.context as *mut c_void,view_id,request,text.as_ptr());
    });
    let state=bridge.clone();let view_id=id;
    host.handle("album.intent",move |call|{
        let intent=serde_json::from_value::<Intent>(call.data().clone());
        let message=intent.ok().and_then(|i|state.snapshot.lock().ok().and_then(|v|payload(i,&v)));
        let Some(message)=message else {call.reject("任务或页面已过期");return;};
        let id=NEXT.fetch_add(1,Ordering::Relaxed);
        let Ok(text)=CString::new(message) else {call.reject("无效意图");return;};
        if let Ok(mut pending)=state.pending.lock(){pending.insert(id,call);}else{return;}
        (state.callback)(state.context as *mut c_void,view_id,id,text.as_ptr());
    });
    let parent=unsafe { &*(parent as *const NSView) };
    let child=app.view();child.setFrame(parent.bounds());
    child.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable|NSAutoresizingMaskOptions::ViewHeightSizable);
    parent.addSubview(&child);app.load(bundle.into());
    VIEWS.with(|views|{views.borrow_mut().insert(id,View{app,bridge});});id
}
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_update(id:u64,json_value:*const c_char)->bool {
    if json_value.is_null(){return false;}
    let Ok(text)=unsafe{CStr::from_ptr(json_value)}.to_str() else{return false;};
    let Ok(mut value)=serde_json::from_str::<Value>(text) else{return false;};
    if !value.is_null() {
        if value.get("snapshot").cloned().and_then(|v|serde_json::from_value::<Snapshot>(v).ok()).is_none(){return false;}
        if let Some(object)=value.as_object_mut(){object.insert("shell_confirm".into(),Value::Bool(true));}
    }
    VIEWS.with(|views|{
        let views=views.borrow();let Some(view)=views.get(&id) else{return false;};
        let Ok(mut snapshot)=view.bridge.snapshot.lock() else{return false;};*snapshot=value;
        view.app.host().send("album.changed",json!(null)).is_ok()
    })
}
#[no_mangle]
pub extern "C" fn pawko_nsh_confirm(id:u64)->bool {
    VIEWS.with(|views|{
        let views=views.borrow();let Some(view)=views.get(&id) else{return false;};
        let Ok(snapshot)=view.bridge.snapshot.lock() else{return false;};
        let Some(message)=confirm_message(&snapshot) else{return false;};
        let Ok(text)=CString::new(message) else{return false;};
        let request=NEXT.fetch_add(1,Ordering::Relaxed);
        (view.bridge.callback)(view.bridge.context as *mut c_void,id,request,text.as_ptr());
        true
    })
}
#[no_mangle]
pub extern "C" fn pawko_nsh_reply(id:u64,request:u64,ok:bool) {
    VIEWS.with(|views|{if let Some(view)=views.borrow().get(&id){
        if let Ok(mut pending)=view.bridge.pending.lock(){if let Some(call)=pending.remove(&request){if ok{call.resolve(Value::Null)}else{call.reject("操作未完成")}}}
    }});
}
#[no_mangle]
pub extern "C" fn pawko_nsh_destroy(id:u64) {
    VIEWS.with(|views|{if let Some(view)=views.borrow_mut().remove(&id){
        if let Ok(mut pending)=view.bridge.pending.lock(){pending.clear();}view.app.stop();view.app.view().removeFromSuperview();
    }});
}

#[no_mangle]
pub extern "C" fn pawko_nsh_seen(id:u64)->bool {
    VIEWS.with(|views| views.borrow().get(&id).is_some_and(|v|v.bridge.seen.load(Ordering::Acquire)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_and_invalid_intents() {
        let state=json!({"snapshot":{"task_id":"task","owner_id":"owner","executing_device":"mac","term":2,"revision":3,"view_id":"view","status":"review","cover":1,"count":3,"confirmed":false,"receipt":null}});
        let select=|revision,cover| Intent::SelectCover{task_id:"task".into(),expected_term:2,expected_revision:revision,view_id:"view".into(),cover};
        assert!(payload(select(3,2),&state).is_some());
        assert!(payload(select(2,2),&state).is_none());
        assert!(payload(select(3,4),&state).is_none());
        let confirm=Intent::ConfirmExport{task_id:"task".into(),expected_term:2,expected_revision:3,view_id:"view".into()};
        assert_eq!(payload(confirm,&state).as_deref(),Some("confirm|task|2|3|view|0"));
        assert_eq!(confirm_message(&state).as_deref(),Some("confirm|task|2|3|view|0"));
        let stale=Intent::ConfirmExport{task_id:"task".into(),expected_term:2,expected_revision:2,view_id:"view".into()};
        assert!(payload(stale,&state).is_none());
    }
}
