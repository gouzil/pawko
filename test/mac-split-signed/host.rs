use std::{cell::RefCell, ffi::{c_char,c_void,CStr}, rc::Rc};
use nsh_platform_macos::{objc2::MainThreadMarker,objc2_app_kit::NSView,AppOptions,AppView,Limits,set_ui_sets};
use std::sync::atomic::AtomicU64;

static USED: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicU64 = AtomicU64::new(0);
struct Hold { armed:AtomicBool, pending:Mutex<Option<HostCall>> }
struct Live { app:Rc<AppView>, state:Arc<Mutex<State>>, hold:Arc<Hold>, alive:Arc<AtomicBool>, healthy:Arc<AtomicBool>, start:Ticket, lease:StartupLease, root:PublicKey, caps:Option<Value>, trust:std::path::PathBuf }
thread_local! {static LIVE: RefCell<Option<Live>>=const {RefCell::new(None)};}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pawko_split_create(parent:*mut c_void, base:*const c_char, data:*const c_char)->bool {
    if parent.is_null()||base.is_null()||data.is_null()||USED.swap(true,Ordering::SeqCst) {return false;}
    let Ok(cutoff)=env!("PAWKO_CERT_CUTOFF").parse::<u64>() else{return false;};
    let Ok(now)=SystemTime::now().duration_since(UNIX_EPOCH) else{return false;};
    if now.as_secs()>=cutoff {return false;}
    let Some(mtm)=MainThreadMarker::new() else{return false;};
    let Ok(base)=unsafe {CStr::from_ptr(base)}.to_str() else{return false;};
    let Ok(data)=unsafe {CStr::from_ptr(data)}.to_str() else{return false;};
    let base=Path::new(base);
    let pkg=include_bytes!(env!("PAWKO_SIGNED_PACKAGE"));
    let Ok(root)=PublicKey::from_base64(include_str!(env!("PAWKO_SIGNED_ROOT")).trim()) else{return false;};
    let Ok(caps)=serde_json::from_slice::<Value>(include_bytes!(env!("PAWKO_SIGNED_CAPS"))) else{return false;};
    let caps=Some(caps);
    setup(base,pkg,&root,&caps);
    let mut initial=session(base);
    let trust=base.join("trust");
    let (bundle,start,lease)=start(&mut initial,&trust,pkg,&root,&caps,"mac-first-view");
    let state=Arc::new(Mutex::new(initial));let alive=Arc::new(AtomicBool::new(true));let healthy=Arc::new(AtomicBool::new(false));
    let hold=Arc::new(Hold{armed:AtomicBool::new(false),pending:Mutex::new(None)});
    set_ui_sets(vec![nsh_base::registry()]);
    let limits=Limits {memory_bytes:64<<20,stack_bytes:2<<20,max_nodes:10000,max_op_values:200000,max_canvas_ops:10000,..Limits::default()};
    let app=AppView::new(mtm,AppOptions{limits,data_dir:Some(data.into()),cache:nsh_engine::CacheOptions::off(),app_id:APP.into(),..AppOptions::default()});
    let host=app.host();
    for name in ["pawko.split.open","pawko.split.update"] {
        let state=state.clone();let alive=alive.clone();let healthy=healthy.clone();let hold=hold.clone();
        host.handle(name,move |call| {
            if !alive.load(Ordering::SeqCst)|| (call.name()=="pawko.split.update" && !healthy.load(Ordering::SeqCst)) {call.reject("view unavailable");return;}
            if call.name()=="pawko.split.open" {OPEN.fetch_add(1,Ordering::SeqCst);}
            if call.name()=="pawko.split.update" && hold.armed.swap(false,Ordering::SeqCst) {
                if let Ok(mut pending)=hold.pending.lock() { *pending=Some(call); } else {call.reject("view unavailable");}
                return;
            }
            answer(state.clone(),call,alive.clone())
        });
    }
    let parent=unsafe{&*(parent as *const NSView)};let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);app.load(bundle.into());
    LIVE.with(|v|*v.borrow_mut()=Some(Live{app,state,hold,alive,healthy,start,lease,root,caps,trust}));true
}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_open_observed()->bool {LIVE.with(|v|{
    let v=v.borrow();let Some(v)=v.as_ref() else{return false;};let Ok(s)=v.state.lock()else{return false;};
    OPEN.load(Ordering::SeqCst)==1 && s.calls.first().is_some_and(|c|c.0=="pawko.split.open" && c.2["amounts"]==serde_json::json!([10000,10000,10000]))
})}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_finish_healthy()->bool {LIVE.with(|v|{
    let v=v.borrow();let Some(v)=v.as_ref() else{return false;};let Ok(mut s)=v.state.lock()else{return false;};
    if v.healthy.load(Ordering::SeqCst)|| OPEN.load(Ordering::SeqCst)!=1 || !s.calls.first().is_some_and(|c|c.0=="pawko.split.open" && c.2["amounts"]==serde_json::json!([10000,10000,10000])) {return false;}
    let t=trust_input(&v.trust,&v.root,&v.caps);
    let ok=s.h.execute(|service|service.finish_start(&v.start,&v.lease,StartupOutcome::Healthy,&t)).is_ok();
    if ok {v.healthy.store(true,Ordering::SeqCst);}ok
})}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_hold()->bool {LIVE.with(|v|{
    let v=v.borrow();let Some(v)=v.as_ref() else{return false;};
    if !v.healthy.load(Ordering::SeqCst){return false;}v.hold.armed.store(true,Ordering::SeqCst);true
})}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_pending()->bool {LIVE.with(|v|v.borrow().as_ref().is_some_and(|v|v.hold.pending.lock().is_ok_and(|p|p.is_some())))}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_revoke_pending()->bool {LIVE.with(|v|{
    let v=v.borrow();let Some(v)=v.as_ref() else{return false;};
    let Ok(mut pending)=v.hold.pending.lock()else{return false;};let Some(call)=pending.take()else{return false;};drop(pending);
    {let Ok(mut state)=v.state.lock()else{return false;};if state.h.execute(|service|service.revoke(&scope("draft.write"))).is_err(){return false;}}
    answer(v.state.clone(),call,v.alive.clone());
    let Ok(mut s)=v.state.lock()else{return false;};
    if !s.calls.last().is_some_and(|c|c.0=="pawko.split.update" && c.2["rejected"]==true){return false;}
    // Failed dispatch blocks the host; this test explicitly recovers only read and calculation scopes.
    if s.h.recover().is_err(){return false;}
    let read=issue(&mut s.h,"draft.read");let calc=issue(&mut s.h,"split.calculate");
    let ids=["alice".into(),"bob".into(),"child".into()];
    let raw=serde_json::to_vec(&serde_json::json!({"total":30000,"ids":ids,"weights":[5,5,7]})).unwrap();
    let State{h,write,..}=&mut *s;
    let Ok(saved)=page::dispatch_json(h,"pawko.split.open",false,&read,write,&calc,APP,"Synthetic","trusted test",&ids,&raw)else{return false;};
    serde_json::from_slice::<Value>(&saved).is_ok_and(|v|v["inputs"]["weights"]==serde_json::json!([10,10,10]))
})}
#[unsafe(no_mangle)]
pub extern "C" fn pawko_split_close(){LIVE.with(|v|if let Some(view)=v.borrow_mut().take(){let guard=view.state.lock().unwrap_or_else(|e|e.into_inner());view.alive.store(false,Ordering::SeqCst);drop(guard);view.app.stop();view.app.view().removeFromSuperview();});}
