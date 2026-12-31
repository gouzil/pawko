//! Test-only preflight. It never enables or loads candidate code.
use std::{ffi::{c_char,CStr},fs,path::Path};
use nsh_package::{HostProfile,PublicKey};
use crate::trust::{open_store,verify,StoreAccess};

unsafe fn text<'a>(p:*const c_char)->Option<&'a str> {
    if p.is_null(){return None;}
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}
fn check(root:&str,package:&str,store:&str,mode:u32,fixture:u32)->Result<bool,String> {
    if mode>2||fixture>2{return Ok(false);}
    let root=PublicKey::from_base64(fs::read_to_string(root).map_err(|e|e.to_string())?.trim()).map_err(|e|e.to_string())?;
    let data=fs::read(package).map_err(|e|e.to_string())?;
    let mut trust=open_store(Path::new(store),StoreAccess::Existing)?;
    trust.add_root(root);
    let mut approved=Some(serde_json::json!({"clipboard":false,"fs":{"read":[],"write":[]},"network":{"hosts":[],"http":[]},"openUrl":false,"picker":false,"process":{"env":[],"execute":[],"exit":false},"statusBar":false}));
    if fixture==2 {approved.as_mut().unwrap().as_object_mut().unwrap().insert("host".into(),serde_json::json!(["pawko.split.open","pawko.split.update"]));}
    let id=if mode==1 {"wrong.test.identity"} else if fixture>=1 {"com.example.pawko.planexperiment"} else {"com.example.pawko.splitfixture"};
    let approved=if mode==2 {None} else {approved};
    Ok(verify(&trust,&data,"",id,&HostProfile::new("0.11.1"),&approved)
        .is_ok_and(|package|package.app.version=="1.0.0"&&matches!(package.app.build,1|2)))
}
/// 0: rejected, 1: signed and approved capabilities but denied execution.
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_preflight(root:*const c_char,package:*const c_char,store:*const c_char,mode:u32,fixture:u32)->u32 {
    let (Some(root),Some(package),Some(store))=(unsafe{text(root)},unsafe{text(package)},unsafe{text(store)}) else{return 0;};
    if check(root,package,store,mode,fixture).unwrap_or(false) {1} else {0}
}

use std::{cell::RefCell, collections::HashMap, ffi::c_void, rc::Rc};
use nsh_platform_macos::{objc2::MainThreadMarker, objc2_app_kit::NSView, AppOptions, AppView, Bundle, Limits};
thread_local! { static POLICY_VIEWS: RefCell<HashMap<u64,Rc<AppView>>> = RefCell::new(HashMap::new()); }
/// Runs only the hand-written policy fixture, never a candidate package.
#[no_mangle]
pub unsafe extern "C" fn pawko_nsh_test_policy(parent:*mut c_void,callback:extern "C" fn(*mut c_void,u32),context:*mut c_void)->bool {
    if parent.is_null(){return false;}
    let Some(mtm)=MainThreadMarker::new() else{return false;};
    let Ok(declared)=nsh_engine::parse_capabilities(r#"{"host":["probe.denied","probe.report"]}"#) else{return false;};
    let Ok(granted)=nsh_engine::parse_capabilities(r#"{"host":["probe.report"]}"#) else{return false;};
    let mut bundle=Bundle::source(include_str!(env!("PAWKO_NSH_POLICY_JS")).to_owned());
    bundle.policy.declared=Some(declared);bundle.policy.granted=Some(granted);
    let limits=Limits {memory_bytes:16<<20,stack_bytes:2<<20,max_nodes:1000,max_op_values:10000,max_canvas_ops:1000,..Limits::default()};
    nsh_platform_macos::set_ui_sets(vec![nsh_base::registry()]);
    let Some(data_dir)=std::env::var_os("PAWKO_NSH_TEST_DATA") else{return false;};
    let app=AppView::new(mtm,AppOptions{limits,data_dir:Some(data_dir.into()),cache:nsh_engine::CacheOptions::off(),app_id:"local.pawko.policytest".into(),..AppOptions::default()});
    let channel=app.host();channel.handle("probe.denied",|call|call.resolve(serde_json::Value::Null));
    let context=context as usize;
    channel.handle("probe.report",move |call|{
        let denied=call.data().get("denied").and_then(|v|v.as_bool()).unwrap_or(false);
        call.resolve(serde_json::Value::Null);callback(context as *mut c_void,denied as u32);
    });
    let parent=unsafe { &*(parent as *const NSView) };let child=app.view();child.setFrame(parent.bounds());parent.addSubview(&child);
    app.load(bundle.into());POLICY_VIEWS.with(|views|{views.borrow_mut().insert(1,app);});true
}
