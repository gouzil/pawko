#![cfg(target_os = "android")]
mod health;
#[cfg(feature="offline")]
mod offline;
#[cfg(feature="travel")]
mod travel;
#[cfg(feature="protected-first")]
mod first;
#[cfg(feature="n04")]
mod n04;
#[cfg(feature="n06")]
mod n06;
#[cfg(feature="n06-hot")]
mod n06_hot;
#[cfg(feature="n06-hot-fixed")]
mod view_revocation;
#[cfg(feature="cross")]
mod cross;
#[cfg(feature="retained-app")]
mod retained;
use std::{rc::Rc, path::PathBuf, sync::{Arc,Mutex}, time::{SystemTime,UNIX_EPOCH}};
use nsh::{AppView,Bundle,ComponentContext,Components,NativeComponent,SurfaceOptions,jni::{JNIEnv,objects::{GlobalRef,JString}}};
use nsh_core::JsonValue;
use pawko_personal_shared::{Service,Ticket,exclusive::ExclusiveHost,page,policy::Scope,recovery::{TrustInput,StartupLease,StartupState}};
use pawko_personal_trust::{StoreAccess,accept,open_store};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
#[cfg(feature="equal")]
const APP:&str="com.example.n07.healthy";
#[cfg(not(feature="equal"))]
const APP:&str="com.example.chat-split";
const RUN_ID:&str=env!("PAWKO_RUN_ID");
const EXPECTED_PACKAGE:&str=env!("PAWKO_FIXTURE_PACKAGE");
const EXPECTED_SOURCE:&str=env!("PAWKO_FIXTURE_SOURCE");
const EXPECTED_BUILD:&str=env!("PAWKO_FIXTURE_BUILD");
const PACKAGE:&[u8]=include_bytes!("../v1.nshpkg");
const ROOT:&str=include_str!("../root.pub");
#[cfg(not(feature="travel"))]
const VERIFIED:&[u8]=include_bytes!("../verified-1.js");
fn digest(b:&[u8])->String {format!("{:x}",Sha256::digest(b))}
fn scope(action:&str)->Scope {Scope{user:"synthetic".into(),device:"device".into(),page:"page".into(),action:action.into(),task:"install".into(),resource:APP.into()}}
fn issue(h:&mut ExclusiveHost,action:&str)->Ticket {h.execute(|s|{let p=scope(action);s.grant(p.clone())?;s.authorize(p)}).unwrap()}
struct State { h:ExclusiveHost, read:Ticket, write:Ticket, calc:Ticket, start:Ticket, status:Ticket, lease:StartupLease, trust_dir:PathBuf, active:bool, healthy:bool, writes:u32, last_inputs:Option<Value>,
    #[cfg(any(feature="offline",feature="cross"))] build:u64,
    #[cfg(feature="offline")] outer:ComponentContext,
    #[cfg(feature="cross")] barrier:cross::Barrier,
    #[cfg(feature="n06-hot")] hot:n06_hot::Probe,
    #[cfg(feature="retained-app")] removal:retained::Pending,
}
struct MiniApp {app:AppView, state:Option<Arc<Mutex<State>>>, _health:Option<health::HealthMonitor>,
    #[cfg(feature="protected-first")] first_context: Option<ComponentContext>,
    #[cfg(feature="n06")] blocked_context: Option<ComponentContext>,
    #[cfg(feature="retained-app")] retained:retained::Controller,
}
fn approved()->Option<Value> {Some(json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}))}
fn storage_dir(context:&ComponentContext)->PathBuf {
    context.with_env(|env| {
        let file=env.call_method(context.android_context().as_obj(),"getFilesDir","()Ljava/io/File;",&[])?.l()?;
        let path=env.call_method(file,"getAbsolutePath","()Ljava/lang/String;",&[])?.l()?;
        let path=JString::from(path); let path:String=env.get_string(&path)?.into();Ok(PathBuf::from(path))
    }).unwrap().join("split-isolated-fixture")
}
fn setup(context:&ComponentContext)->(Bundle,Arc<Mutex<State>>) {
    #[cfg(any(feature="offline", feature="fresh-cross"))]
    assert_eq!(digest(ROOT.as_bytes()),env!("PAWKO_FIXTURE_ROOT"));
    #[cfg(not(any(feature="offline", feature="fresh-cross")))]
    assert_eq!(digest(ROOT.as_bytes()),"bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306");
    #[cfg(not(feature="travel"))]
    assert_eq!(digest(VERIFIED),EXPECTED_SOURCE);
    assert_eq!(digest(PACKAGE),EXPECTED_PACKAGE);
    let approved=approved();
    let root=nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let mut trust=nsh_package::TrustStore::new();trust.add_root(root.clone());
    let verified=pawko_personal_trust::verify(&trust,PACKAGE,"",APP,&nsh_package::HostProfile::new("0.11.1"),&approved).unwrap();
    assert_eq!(verified.app.build,EXPECTED_BUILD.parse::<u64>().unwrap());assert_eq!(digest(verified.source.as_bytes()),EXPECTED_SOURCE);
    #[cfg(not(feature="travel"))]
    assert_eq!(verified.source.as_bytes(),VERIFIED);
    let base=storage_dir(context);let upgrading=base.exists();
    if !upgrading {
        std::fs::create_dir(&base).unwrap(); std::fs::write(base.join("authority.lock"),b"").unwrap();
        drop(Service::initialize(&base.join("state.sqlite"),"synthetic","device").unwrap());
        #[cfg(feature="cross")]
        cross::install_audit(&base);
    } else {assert_eq!(option_env!("PAWKO_UPGRADE_TEST"),Some("1"));assert_eq!(EXPECTED_BUILD,"2");}
    let trust_dir=base.join("trust");
    let input=TrustInput{directory:&trust_dir,root:&root,approved:&approved,runtime:"0.11.1"};
    if !upgrading {
        let seed_root=nsh_package::SecretKey::generate().unwrap();let seed_key=nsh_package::SecretKey::generate().unwrap();
        let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let cert=nsh_package::certify(&seed_root,&seed_key.public(),&["com.example.bootstrap".into()],now-60,now+3600);
        let seed=nsh_package::build(&nsh_package::Contents::new(nsh_package::App{id:"com.example.bootstrap".into(),name:"Synthetic".into(),version:"1".into(),build:1},""),&seed_key,&cert).unwrap();
        let mut store=open_store(&trust_dir,StoreAccess::AuthorizedFirstInitialization).unwrap();store.add_root(seed_root.public());
        accept(&mut store,&seed,"","com.example.bootstrap",&nsh_package::HostProfile::new("0.11.1"),&None).unwrap();
    }
    let mut h=ExclusiveHost::acquire(&base,"synthetic","device").unwrap();h.recover().unwrap();
    let request_id=if upgrading {
        let status=issue(&mut h,"version.status");
        assert_eq!(h.execute(|s|s.startup_state(&status,APP)).unwrap(),Some(StartupState::Eligible));
        let read=issue(&mut h,"draft.read");let saved=h.execute(|s|s.open_draft(&read,APP)).unwrap().unwrap();
        let saved:Value=serde_json::from_str(&saved.2).unwrap();assert_eq!(saved["weights"],json!([6,10,10]));
        let queue=issue(&mut h,"draft.enqueue");h.execute(|s|s.enqueue(&queue,APP,"upgrade").map(|_|())).unwrap();
        log::warn!("SYNTHETIC_UPGRADE_EXISTING_INPUT_VERIFIED run={RUN_ID}");"upgrade"
    } else {
        #[cfg(all(feature="offline", not(feature="travel")))]
        offline::install_audit(&base);
        #[cfg(feature="travel")]
        travel::install_audit(&base);
        #[cfg(not(feature="travel"))]
        {
            let queue=issue(&mut h,"conversation.queue");let version=issue(&mut h,"version.open");
            let request=pawko_personal_shared::conversation::Request{prompt:"Synthetic split test".into(),base:None};
            assert!(pawko_personal_shared::conversation::enqueue(&mut h,&queue,&version,APP,"install",&request,&input).unwrap());
        }
        "install"
    };
    let preview=issue(&mut h,"version.preview");h.execute(|s|s.preview_candidate(&preview,APP,request_id,PACKAGE,&digest(PACKAGE),&input)).unwrap();
    let enable=issue(&mut h,"version.enable");h.execute(|s|s.prepare_recovery(&enable,APP,request_id,&digest(PACKAGE),&input)).unwrap();
    assert!(h.execute(|s|s.resume_recovery(&enable,APP,request_id,&digest(PACKAGE),&input)).unwrap());
    let start=issue(&mut h,"version.start");let open=issue(&mut h,"version.open");
    let attempt=if upgrading {"upgrade-attempt"} else {"window-attempt"};
    let prepared=h.execute(|s|s.begin_start(&start,&open,APP,&digest(PACKAGE),attempt,&input)).unwrap();
    assert_eq!(prepared.package,PACKAGE);
    let mut engine_trust=nsh_engine::package::TrustStore::new();engine_trust.add_root(nsh_engine::package::PublicKey::from_base64(ROOT.trim()).unwrap());
    let engine_package=engine_trust.verify(&prepared.package,"").unwrap();
    #[cfg(not(feature="travel"))]
    assert_eq!(engine_package.source.as_bytes(),VERIFIED);
    #[cfg(feature="travel")]
    travel::check_package(&engine_package, 1, EXPECTED_SOURCE);
    #[cfg(feature="n04")]
    let bundle=n04::configure(&engine_package,&approved.as_ref().unwrap().to_string()).unwrap();
    #[cfg(not(feature="n04"))]
    let bundle={
        let mut bundle=Bundle::from_package(&engine_package).unwrap();
        bundle.policy.granted=Some(nsh::Capabilities::from_json(approved.as_ref().unwrap()).unwrap());
        bundle
    };
    let read=issue(&mut h,"draft.read");let write=issue(&mut h,"draft.write");let calc=issue(&mut h,"split.calculate");let status=issue(&mut h,"version.status");
    assert_eq!(h.execute(|s|s.startup_state(&status,APP)).unwrap(),Some(StartupState::Unconfirmed));
    (bundle,Arc::new(Mutex::new(State{h,read,write,calc,start,status,lease:prepared.lease,trust_dir,active:true,healthy:false,writes:0,last_inputs:None,
        #[cfg(any(feature="offline",feature="cross"))] build:1,
        #[cfg(feature="offline")] outer:context.clone(),
        #[cfg(feature="cross")] barrier:cross::Barrier::new(),
        #[cfg(feature="n06-hot")] hot:n06_hot::Probe::default(),
        #[cfg(feature="retained-app")] removal:retained::Pending::default(),
    })))
}
impl MiniApp {
 fn new(context:&ComponentContext)->Self {
    #[cfg(feature="travel")]
    std::panic::set_hook(Box::new(|info| {
        log::error!("N01_PANIC {} run={RUN_ID}", info.to_string().replace('\n', " "));
    }));
    let base=storage_dir(context);
    #[cfg(feature="retained-app")]
    if retained::has_receipt(&base) {return Self::blank(context);}
    #[cfg(feature="protected-first")]
    return first::open(context,base);
    #[cfg(not(feature="protected-first"))]
    {
    #[cfg(feature="n06")]
    if n06::both_staged(&base) {return n06::blocked_reopen(context,base);}
    #[cfg(feature="offline")]
    if base.exists() {return offline::reopen(context,base);}
    let can_upgrade=option_env!("PAWKO_UPGRADE_TEST")==Some("1") && EXPECTED_BUILD=="2" && base.exists() && {
        let db=rusqlite::Connection::open_with_flags(base.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok();
        db.and_then(|db|db.query_row("SELECT build FROM current_versions WHERE user=?1 AND app=?2",["synthetic",APP],|row|row.get::<_,i64>(0)).ok())==Some(1)
    };
    if base.exists() && !can_upgrade {
        let db=rusqlite::Connection::open_with_flags(base.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let count:i64=db.query_row("SELECT COUNT(*) FROM drafts",[],|row|row.get(0)).unwrap();
        let weights=if count==1 {
            let input:String=db.query_row("SELECT inputs FROM drafts WHERE user=?1 AND app=?2",["synthetic",APP],|row|row.get(0)).unwrap();
            serde_json::from_str::<Value>(&input).unwrap()["weights"].clone()
        } else {Value::Null};
        #[cfg(feature="cross")]
        cross::audit(&base,2,&[1,2],json!([4,10,10]));
        log::warn!("SYNTHETIC_RESTART_AUDIT count={count} weights={weights} run={RUN_ID}");
        log::warn!("SYNTHETIC_EXISTING_INSTALL_START_DENIED run={RUN_ID}");
        let app=context.with_env(|env|AppView::new(env,context.android_context().as_obj(),SurfaceOptions::default())).unwrap();
        return Self{app,state:None,_health:None,
            #[cfg(feature="n06")] blocked_context:None,
            #[cfg(feature="retained-app")] retained:retained::Controller::new(context),
        };
    }
    let (bundle,state)=setup(context);
    Self::mount(context,bundle,state)
    }
 }
 #[cfg(any(feature="protected-first",feature="retained-app"))]
 fn blank(context:&ComponentContext)->Self {
    let app=context.with_env(|env|AppView::new(env,context.android_context().as_obj(),SurfaceOptions::default())).unwrap();
    Self{app,state:None,_health:None,
        #[cfg(feature="protected-first")] first_context:Some(context.clone()),
        #[cfg(feature="n06")] blocked_context:None,
        #[cfg(feature="retained-app")] retained:retained::Controller::new(context),
    }
 }
 fn bind_split(host:&nsh_engine::HostChannel,state:&Arc<Mutex<State>>) {
    for name in ["pawko.split.open","pawko.split.update"] {let state=state.clone();host.handle(name,move |call| {
        let mut s=state.lock().unwrap();
        if !s.active || call.is_post() {
            #[cfg(feature="cross")]
            log::error!("CROSS_UNEXPECTED_RETIRED_CALLBACK run={RUN_ID}");
            call.reject("inactive or post");return;
        }
        if call.name()=="pawko.split.update" && !s.healthy {
            let State{h,read,status,..}=&mut *s;
            assert_eq!(h.execute(|service|service.startup_state(status,APP)).unwrap(),Some(StartupState::Unconfirmed));
            assert!(h.execute(|service|service.open_draft(read,APP)).unwrap().is_none());
            log::warn!("SYNTHETIC_UNCONFIRMED_UPDATE_REJECTED_NO_DRAFT run={RUN_ID}");
            call.reject("unconfirmed");return;
        }
        let update=call.name()=="pawko.split.update";
        #[cfg(feature="retained-app")]
        let call=if update && s.removal.armed {
            retained::hold(&mut s, call);
            return;
        } else {call};
        #[cfg(feature="n06-hot")]
        let call=if update && s.hot.armed {
            n06_hot::hold_update(&mut s, call);
            return;
        } else {call};
        #[cfg(feature="cross")]
        let call=if update && s.build==1 {
            let Some(real)=s.barrier.intercept(call) else{return};
            real
        } else {call};
        let data=serde_json::to_vec(call.data()).unwrap();let ids=["adult1".into(),"adult2".into(),"child".into()];
        if update && option_env!("PAWKO_REVOKE_AFTER_FIRST")==Some("1") && s.writes==1 {
            let prior=s.last_inputs.clone().unwrap();let db_path=s.trust_dir.parent().unwrap().join("state.sqlite");
            s.h.execute(|service|service.revoke(&scope("draft.write"))).unwrap();
            let State{h,read,write,calc,..}=&mut *s;
            assert!(page::dispatch_json(h,call.name(),call.is_post(),read,write,calc,APP,"Synthetic","test-only",&ids,&data).is_err());
            let db=rusqlite::Connection::open_with_flags(db_path,rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
            let stored:String=db.query_row("SELECT inputs FROM drafts WHERE user=?1 AND app=?2",["synthetic",APP],|row|row.get(0)).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(),prior);
            s.active=false;log::warn!("SYNTHETIC_INFLIGHT_REVOKE_DENIED_SAVED_UNCHANGED run={RUN_ID}");
            call.reject("revoked");return;
        }
        let result={let State{h,read,write,calc,..}=&mut *s;
            page::dispatch_json(h,call.name(),call.is_post(),read,write,calc,APP,"Synthetic","test-only",&ids,&data)};
        match result {
            Ok(bytes)=>{
                let value:Value=serde_json::from_slice(&bytes).unwrap();
                #[cfg(feature="equal")]
                offline::check_receipt(&mut s, &value);
                if update {
                    let State{h,read,..}=&mut *s;
                    let saved=h.execute(|service|service.open_draft(read,APP)).unwrap().unwrap();
                    let saved:Value=serde_json::from_str(&saved.2).unwrap();assert_eq!(saved,value["inputs"]);
                    s.writes+=1;s.last_inputs=Some(saved);
                    log::warn!("SYNTHETIC_UPDATE_READBACK count={} weights={} amounts={} run={RUN_ID}",s.writes,value["inputs"]["weights"],value["amounts"]);
                }
                #[cfg(feature="cross")]
                if s.build==2 {
                    let base=s.trust_dir.parent().unwrap();
                    if update {
                        assert_eq!(s.writes,1);
                        assert_eq!(value["inputs"]["weights"],json!([4,10,10]));
                        assert_eq!(value["amounts"],json!([5000,12500,12500]));
                        cross::audit(base,2,&[1,2],json!([4,10,10]));
                        log::warn!("CROSS_8_V2_UPDATED_ONCE_READBACK run={RUN_ID}");
                    } else {
                        assert_eq!(value["inputs"]["weights"],json!([6,10,10]));
                        cross::audit(base,2,&[1],json!([6,10,10]));
                        log::warn!("CROSS_7_V2_OPEN_INHERITED run={RUN_ID}");
                    }
                }
                #[cfg(feature="travel")]
                travel::receipt(&s, update, &value);
                #[cfg(feature="offline")]
                offline::caption(&mut s);
                call.resolve(value);
            }
            Err(err)=>call.reject(err),
        }
    });}
 }
 fn load_split(context:&ComponentContext,app:&AppView,bundle:Bundle,state:&Arc<Mutex<State>>)->Option<health::HealthMonitor> {
    let monitor=if matches!(option_env!("PAWKO_HEALTH_MODE"),Some("observe" | "revoke" | "badpixel")) {
        match health::HealthMonitor::new(context,app,state.clone()) {Ok(monitor)=>Some(monitor),Err(err)=>{log::warn!("SYNTHETIC_HEALTH_SETUP_DENIED: {err}");None}}
    } else {None};
    #[cfg(feature="n04")]
    log::warn!("N04_APPVIEW_LOAD run={RUN_ID}");
    #[cfg(feature="n06")]
    log::warn!("N06_APPVIEW_LOAD run={RUN_ID}");
    app.load(bundle);
    #[cfg(feature="protected-first")]
    log::warn!("N01_PROTECTED_APPVIEW_LOAD run={RUN_ID}");
    monitor
 }
 fn mount(context:&ComponentContext,bundle:Bundle,state:Arc<Mutex<State>>)->Self {
    let options=SurfaceOptions::default();
    Self::bind_split(&options.host,&state);
    let app=context.with_env(|env|AppView::new(env,context.android_context().as_obj(),options)).unwrap();
    let monitor=Self::load_split(context,&app,bundle,&state);
    Self{app,state:Some(state),_health:monitor,
        #[cfg(feature="protected-first")] first_context:None,
        #[cfg(feature="n06")] blocked_context:None,
        #[cfg(feature="retained-app")] retained:retained::Controller::new(context),
    }
 }
}
impl Drop for MiniApp {fn drop(&mut self){if let Some(state)=&self.state {if let Ok(mut s)=state.lock(){s.active=false;}}}}
impl NativeComponent for MiniApp {
 fn view(&self)->&GlobalRef {self.app.view()}
 fn set_prop(&mut self,_:&mut JNIEnv<'_>,_name:&str,_value:Option<&JsonValue>){
    #[cfg(feature="offline")]
    if _name=="action" {
        #[cfg(feature="retained-app")]
        if let Some(action)=_value.and_then(JsonValue::as_str) {
            if retained::control(self, action) {return;}
        }
        #[cfg(feature="protected-management")]
        if let (Some(state),Some(action))=(&self.state,_value.and_then(JsonValue::as_str)) {
            if first::management::live_control(&self.app, state, action) { return; }
        }
        #[cfg(feature="n06-hot")]
        if let (Some(state),Some(action))=(&self.state,_value.and_then(JsonValue::as_str)) {
            if n06_hot::control(&self.app, state, action) { return; }
        }
        #[cfg(feature="protected-first")]
        if let Some(action)=_value.and_then(JsonValue::as_str).filter(|action|!action.is_empty()) {
            if let Some(context)=self.first_context.clone() {
                #[cfg(feature="protected-management")]
                if action.starts_with("manage-") {
                    first::management::cold_control(self, &context, action);
                    return;
                }
                first::control_uninstalled(&context, action);
            } else if let Some(state)=&self.state {
                first::control_installed(&mut state.lock().unwrap(), action);
            }
            return;
        }
        #[cfg(feature="n06")]
        if let Some(context)=&self.blocked_context {
            if _value.and_then(JsonValue::as_str)==Some("status") {
                context.emit("caption",json!("旧版已吊销，分账页保持停用，原草稿保留"));
            }
            return;
        }
        if let (Some(state),Some(action))=(&self.state,_value.and_then(JsonValue::as_str)) {
            #[cfg(not(feature="travel"))]
            offline::control(&mut state.lock().unwrap(),action);
            #[cfg(all(feature="travel", not(any(feature="n04",feature="n06"))))]
            travel::control(&mut state.lock().unwrap(),action);
            #[cfg(feature="n04")]
            n04::control(&mut state.lock().unwrap(),action);
            #[cfg(feature="n06")]
            n06::control(&mut state.lock().unwrap(),action);
        }
    }
    #[cfg(feature="cross")]
    if _name=="phase" {
        if let (Some(state),Some(next))=(&self.state,_value.and_then(JsonValue::as_u64)) {
            cross::advance(&mut state.lock().unwrap(),next);
        }
    }
 }
 #[cfg(feature="cross")]
 fn destroy(&mut self,_:&mut JNIEnv<'_>){
    if let Some(state)=&self.state {
        let mut s=state.lock().unwrap();
        s.active=false;
        if s.build==1 {cross::retire(&mut s);}
    }
    self._health.take();
    self.app.host().remove_handler("pawko.split.open");
    self.app.host().remove_handler("pawko.split.update");
 }
}
nsh::components!(|components:&Components| {components.register("test.mini-app",Rc::new(|context:ComponentContext|->Box<dyn NativeComponent>{Box::new(MiniApp::new(&context))}));
    #[cfg(feature="cross")]
    components.register("test.next-app",Rc::new(|context:ComponentContext|->Box<dyn NativeComponent>{Box::new(cross::next(&context))}));
});
