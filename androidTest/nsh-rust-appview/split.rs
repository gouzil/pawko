#![cfg(target_os = "android")]
use std::{rc::Rc, path::PathBuf, sync::{Arc,Mutex}, time::{SystemTime,UNIX_EPOCH}};
use nsh::{AppView,Bundle,ComponentContext,Components,NativeComponent,SurfaceOptions,jni::{JNIEnv,objects::{GlobalRef,JString}}};
use nsh_core::JsonValue;
use pawko_personal_shared::{Service,Ticket,exclusive::ExclusiveHost,page,policy::Scope,recovery::{TrustInput,StartupLease,StartupState}};
use pawko_personal_trust::{StoreAccess,accept,open_store};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
const APP:&str="com.example.chat-split";
const EXPECTED_PACKAGE:&str=env!("PAWKO_FIXTURE_PACKAGE");
const EXPECTED_SOURCE:&str=env!("PAWKO_FIXTURE_SOURCE");
const EXPECTED_BUILD:&str=env!("PAWKO_FIXTURE_BUILD");
const PACKAGE:&[u8]=include_bytes!("../v1.nshpkg");
const ROOT:&str=include_str!("../root.pub");
const VERIFIED:&[u8]=include_bytes!("../verified-1.js");
fn digest(b:&[u8])->String {format!("{:x}",Sha256::digest(b))}
fn scope(action:&str)->Scope {Scope{user:"synthetic".into(),device:"device".into(),page:"page".into(),action:action.into(),task:"install".into(),resource:APP.into()}}
fn issue(h:&mut ExclusiveHost,action:&str)->Ticket {h.execute(|s|{let p=scope(action);s.grant(p.clone())?;s.authorize(p)}).unwrap()}
struct State { h:ExclusiveHost, read:Ticket, write:Ticket, calc:Ticket, status:Ticket, _lease:StartupLease, active:bool }
struct MiniApp {app:AppView, state:Option<Arc<Mutex<State>>>}
fn storage_dir(context:&ComponentContext)->PathBuf {
    context.with_env(|env| {
        let file=env.call_method(context.android_context().as_obj(),"getFilesDir","()Ljava/io/File;",&[])?.l()?;
        let path=env.call_method(file,"getAbsolutePath","()Ljava/lang/String;",&[])?.l()?;
        let path=JString::from(path); let path:String=env.get_string(&path)?.into();Ok(PathBuf::from(path))
    }).unwrap().join("split-isolated-fixture")
}
fn setup(context:&ComponentContext)->(Bundle,Arc<Mutex<State>>) {
    assert_eq!(digest(ROOT.as_bytes()),"bccb3b5293f840b3482bb855cb595e57dac2aadcfcb73d297dcd1a19cffd6306");
    assert_eq!(digest(VERIFIED),EXPECTED_SOURCE);
    assert_eq!(digest(PACKAGE),EXPECTED_PACKAGE);
    let approved=Some(json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}));
    let root=nsh_package::PublicKey::from_base64(ROOT.trim()).unwrap();
    let mut trust=nsh_package::TrustStore::new();trust.add_root(root.clone());
    let verified=pawko_personal_trust::verify(&trust,PACKAGE,"",APP,&nsh_package::HostProfile::new("0.11.1"),&approved).unwrap();
    assert_eq!(verified.app.build,EXPECTED_BUILD.parse::<u64>().unwrap());assert_eq!(verified.source.as_bytes(),VERIFIED);
    let base=storage_dir(context);
    std::fs::create_dir(&base).unwrap(); std::fs::write(base.join("authority.lock"),b"").unwrap();
    drop(Service::initialize(&base.join("state.sqlite"),"synthetic","device").unwrap());
    let trust_dir=base.join("trust");
    let input=TrustInput{directory:&trust_dir,root:&root,approved:&approved,runtime:"0.11.1"};
    let seed_root=nsh_package::SecretKey::generate().unwrap();let seed_key=nsh_package::SecretKey::generate().unwrap();
    let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let cert=nsh_package::certify(&seed_root,&seed_key.public(),&["com.example.bootstrap".into()],now-60,now+3600);
    let seed=nsh_package::build(&nsh_package::Contents::new(nsh_package::App{id:"com.example.bootstrap".into(),name:"Synthetic".into(),version:"1".into(),build:1},""),&seed_key,&cert).unwrap();
    let mut store=open_store(&trust_dir,StoreAccess::AuthorizedFirstInitialization).unwrap();store.add_root(seed_root.public());
    accept(&mut store,&seed,"","com.example.bootstrap",&nsh_package::HostProfile::new("0.11.1"),&None).unwrap();drop(store);
    let mut h=ExclusiveHost::acquire(&base,"synthetic","device").unwrap();h.recover().unwrap();
    let queue=issue(&mut h,"conversation.queue");let version=issue(&mut h,"version.open");
    let request=pawko_personal_shared::conversation::Request{prompt:"Synthetic split test".into(),base:None};
    assert!(pawko_personal_shared::conversation::enqueue(&mut h,&queue,&version,APP,"install",&request,&input).unwrap());
    let preview=issue(&mut h,"version.preview");h.execute(|s|s.preview_candidate(&preview,APP,"install",PACKAGE,&digest(PACKAGE),&input)).unwrap();
    let enable=issue(&mut h,"version.enable");h.execute(|s|s.prepare_recovery(&enable,APP,"install",&digest(PACKAGE),&input)).unwrap();
    assert!(h.execute(|s|s.resume_recovery(&enable,APP,"install",&digest(PACKAGE),&input)).unwrap());
    let start=issue(&mut h,"version.start");let open=issue(&mut h,"version.open");
    let prepared=h.execute(|s|s.begin_start(&start,&open,APP,&digest(PACKAGE),"window-attempt",&input)).unwrap();
    assert_eq!(prepared.package,PACKAGE);
    let mut engine_trust=nsh_engine::package::TrustStore::new();engine_trust.add_root(nsh_engine::package::PublicKey::from_base64(ROOT.trim()).unwrap());
    let engine_package=engine_trust.verify(&prepared.package,"").unwrap();assert_eq!(engine_package.source.as_bytes(),VERIFIED);
    let mut bundle=Bundle::from_package(&engine_package).unwrap();bundle.policy.granted=Some(nsh::Capabilities::from_json(approved.as_ref().unwrap()).unwrap());
    let read=issue(&mut h,"draft.read");let write=issue(&mut h,"draft.write");let calc=issue(&mut h,"split.calculate");let status=issue(&mut h,"version.status");
    assert_eq!(h.execute(|s|s.startup_state(&status,APP)).unwrap(),Some(StartupState::Unconfirmed));
    (bundle,Arc::new(Mutex::new(State{h,read,write,calc,status,_lease:prepared.lease,active:true})))
}
impl MiniApp {
 fn new(context:&ComponentContext)->Self {
    if storage_dir(context).exists() {
        log::warn!("SYNTHETIC_EXISTING_INSTALL_START_DENIED");
        let app=context.with_env(|env|AppView::new(env,context.android_context().as_obj(),SurfaceOptions::default())).unwrap();
        return Self{app,state:None};
    }
    let (bundle,state)=setup(context);let options=SurfaceOptions::default();
    for name in ["pawko.split.open","pawko.split.update"] {let state=state.clone();options.host.handle(name,move |call| {
        let mut s=state.lock().unwrap();
        if !s.active || call.is_post() {call.reject("inactive or post");return;}
        if call.name()=="pawko.split.update" {
            let State{h,read,status,..}=&mut *s;
            assert_eq!(h.execute(|service|service.startup_state(status,APP)).unwrap(),Some(StartupState::Unconfirmed));
            assert!(h.execute(|service|service.open_draft(read,APP)).unwrap().is_none());
            log::warn!("SYNTHETIC_UNCONFIRMED_UPDATE_REJECTED_NO_DRAFT");
            call.reject("unconfirmed");return;
        }
        let State{h,read,write,calc,..}=&mut *s;
        let data=serde_json::to_vec(call.data()).unwrap();let ids=["adult1".into(),"adult2".into(),"child".into()];
        match page::dispatch_json(h,call.name(),call.is_post(),read,write,calc,APP,"Synthetic","test-only",&ids,&data){
            Ok(bytes)=>{let value:Value=serde_json::from_slice(&bytes).unwrap();call.resolve(value);}
            Err(err)=>call.reject(err),
        }
    });}
    let app=context.with_env(|env|AppView::new(env,context.android_context().as_obj(),options)).unwrap();
    app.load(bundle);Self{app,state:Some(state)}
 }
}
impl Drop for MiniApp {fn drop(&mut self){if let Some(state)=&self.state {if let Ok(mut s)=state.lock(){s.active=false;}}}}
impl NativeComponent for MiniApp {
 fn view(&self)->&GlobalRef {self.app.view()}
 fn set_prop(&mut self,_:&mut JNIEnv<'_>,_:&str,_:Option<&JsonValue>){}
}
nsh::components!(|components:&Components| {components.register("test.mini-app",Rc::new(|context:ComponentContext|->Box<dyn NativeComponent>{Box::new(MiniApp::new(&context))}));});
