//! Controlled, signed test page: real NSH engine and Rust callback, no platform view.
use nsh_engine::{Bundle,Capabilities,Engine,EngineConfig,HostChannel,MountSink};
use nsh_core::{MountBatch,MountItem,ApproxTextEngine,AccessibilityRole,EventKind,EventPayload,PayloadValue};
use nsh_engine::package::{HostProfile,PublicKey,TrustStore};
use pawko_personal_shared::{Service,Ticket,exclusive::ExclusiveHost,page,policy::Scope,recovery::{TrustInput,StartupOutcome,StartupState}};
use pawko_personal_trust::{StoreAccess,accept,open_store};
use sha2::{Digest,Sha256};
use serde_json::{json,Value};
use std::{path::Path,sync::{Arc,Mutex,mpsc},time::Duration};
const APP:&str="com.example.chat-split";
struct State { h:ExclusiveHost,read:Ticket,write:Ticket,calc:Ticket }
fn scope(action:&str)->Scope {Scope{user:"synthetic".into(),device:"device".into(),page:"page".into(),action:action.into(),task:"install".into(),resource:APP.into()}}
fn issue(h:&mut ExclusiveHost,action:&str)->Ticket {h.execute(|s|{let p=scope(action);s.grant(p.clone())?;s.authorize(p)}).unwrap()}
#[derive(Default)] struct Node {label:Option<String>,adjustable:bool,enabled:bool,decrement:bool,width:Option<f32>}
type Nodes=Arc<Mutex<std::collections::HashMap<u32,Node>>>;
struct Sink(mpsc::Sender<String>,Nodes);
impl MountSink for Sink {
    fn submit(&self,batch:MountBatch) {
        let mut texts=Vec::new(); let mut nodes=self.1.lock().unwrap();
        for item in batch.items {match item {
            MountItem::Text{text,..}=>texts.push(text.text.clone()),
            MountItem::ViewProps{id,props}=>{let a=&props.accessibility;let node=nodes.entry(id).or_default();node.label=a.label.as_ref().map(|x|x.to_string());node.adjustable=a.role==AccessibilityRole::Adjustable;node.enabled=!a.state.disabled;node.decrement=a.actions.iter().any(|x|x.name.as_ref()=="decrement");},
            MountItem::AccessibilityLabel{id,label}=>nodes.entry(id).or_default().label=label.map(|x|x.to_string()),
            MountItem::Frame{id,frame}=>nodes.entry(id).or_default().width=Some(frame.size.width.0),
            MountItem::Delete{id}=>{nodes.remove(&id);},_=>{}
        }}drop(nodes);for text in texts {let _=self.0.send(text);}
    }
    fn report_error(&self,message:&str){eprintln!("ENGINE_ERROR {message}");}
}
fn node(nodes:&Nodes,label:&str,control:bool)->(u32,Option<f32>) {
    let nodes=nodes.lock().unwrap();let found:Vec<_>=nodes.iter().filter(|(_,n)|n.label.as_deref()==Some(label) && (!control || n.adjustable && n.enabled && n.decrement)).collect();
    assert_eq!(found.len(),1,"expected unique mounted control or graph: {label}");(*found[0].0,found[0].1.width)
}
#[cfg(target_os="android")]
fn deny_network_for_test_process() {
    use libc::{sock_filter,sock_fprog};
    for fd in 0..3 {
        let link=std::fs::read_link(format!("/proc/self/fd/{fd}")).unwrap();
        assert!(!link.to_string_lossy().starts_with("socket:"),"socket standard stream");
    }
    let descriptors:Vec<i32>=std::fs::read_dir("/proc/self/fd").unwrap().filter_map(|entry| {
        entry.ok()?.file_name().to_string_lossy().parse::<i32>().ok().filter(|fd|*fd>=3)
    }).collect();
    for fd in descriptors { unsafe { libc::close(fd); } }
    let mut filter=vec![sock_filter { code:0x20, jt:0, jf:0, k:0 }];
    for nr in [libc::SYS_socket,libc::SYS_socketpair,libc::SYS_connect,libc::SYS_bind,libc::SYS_listen,libc::SYS_accept,libc::SYS_accept4,libc::SYS_sendto,libc::SYS_sendmsg,libc::SYS_sendmmsg] {
        filter.push(sock_filter { code:0x15, jt:0, jf:1, k:nr as u32 });
        filter.push(sock_filter { code:0x06, jt:0, jf:0, k:0x00050000 | libc::EPERM as u32 });
    }
    filter.push(sock_filter { code:0x06, jt:0, jf:0, k:0x7fff0000 });
    let prog=sock_fprog { len:filter.len() as u16, filter:filter.as_mut_ptr() };
    unsafe {
        assert_eq!(libc::prctl(libc::PR_SET_NO_NEW_PRIVS,1,0,0,0),0);
        assert_eq!(libc::prctl(libc::PR_SET_SECCOMP,2,&prog as *const sock_fprog),0);
        assert_eq!(libc::socket(libc::AF_INET,libc::SOCK_STREAM,0),-1);
        assert_eq!(*libc::__errno(),libc::EPERM);
        println!("NETWORK_FILTER_ACTIVE");
    }
}
fn session(path:&Path)->ExclusiveHost {
    let mut h=ExclusiveHost::acquire(path,"synthetic","device").unwrap();h.recover().unwrap();h
}
fn digest(bytes:&[u8])->String {format!("{:x}",Sha256::digest(bytes))}
fn main(){
    #[cfg(target_os="android")] deny_network_for_test_process();
    let args:Vec<_>=std::env::args().collect();assert_eq!(args.len(),9);
    let mode=&args[4]; let build:u64=args[5].parse().unwrap(); let expected=args[6].as_str(); let revoke=args[7]=="revoke"; let control=args[7]=="control";
    assert!(["first","reopen"].contains(&mode.as_str()));
    let root_text=std::fs::read_to_string(&args[2]).unwrap();let package_bytes=std::fs::read(&args[1]).unwrap();
    assert_eq!(digest(&package_bytes),expected);
    let raw=std::fs::read(&args[3]).unwrap();
    let base=Path::new(&args[8]).join(format!("install-{build}-{}",if revoke {"revoked"}else if control {"control"}else{"normal"}));
    let root=nsh_package::PublicKey::from_base64(root_text.trim()).unwrap();
    let approved=Some(json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false}));
    let mut verify_trust=nsh_package::TrustStore::new();verify_trust.add_root(root.clone());
    let verified=pawko_personal_trust::verify(&verify_trust,&package_bytes,"",APP,&nsh_package::HostProfile::new("0.11.1"),&approved).unwrap();
    assert_eq!(verified.app.build,build);assert_eq!(verified.source.as_bytes(),raw);
    let trust_dir=base.join("trust");
    let trust_input=TrustInput{directory:&trust_dir,root:&root,approved:&approved,runtime:"0.11.1"};
    if mode=="reopen" {
        let mut h=session(&base);let status=issue(&mut h,"version.status");
        assert_eq!(h.execute(|s|s.startup_state(&status,APP)).unwrap(),Some(StartupState::Unconfirmed));
        for attempt in ["same-attempt","new-attempt"] {
            h.recover().unwrap();let start=issue(&mut h,"version.start");let open=issue(&mut h,"version.open");
            assert!(h.execute(|s|s.begin_start(&start,&open,APP,&digest(&package_bytes),attempt,&trust_input)).is_err());
        }
        println!("REOPEN_UNCONFIRMED_DUPLICATE_AND_NEW_ATTEMPT_DENIED");return;
    }
    std::fs::create_dir(&base).unwrap();std::fs::write(base.join("authority.lock"),b"").unwrap();
    drop(Service::initialize(&base.join("state.sqlite"),"synthetic","device").unwrap());
    // Separate synthetic seed initializes the isolated official trust store.
    let seed_root=nsh_package::SecretKey::generate().unwrap();let seed_key=nsh_package::SecretKey::generate().unwrap();
    let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let cert=nsh_package::certify(&seed_root,&seed_key.public(),&["com.example.bootstrap".into()],now-60,now+3600);
    let seed=nsh_package::build(&nsh_package::Contents::new(nsh_package::App{id:"com.example.bootstrap".into(),name:"Synthetic".into(),version:"1".into(),build:1},""),&seed_key,&cert).unwrap();
    let mut store=open_store(&trust_dir,StoreAccess::AuthorizedFirstInitialization).unwrap();store.add_root(seed_root.public());
    accept(&mut store,&seed,"","com.example.bootstrap",&nsh_package::HostProfile::new("0.11.1"),&None).unwrap();drop(store);
    let mut h=session(&base);
    let queue=issue(&mut h,"conversation.queue");let version=issue(&mut h,"version.open");
    let request=pawko_personal_shared::conversation::Request{prompt:"Synthetic split test".into(),base:None};
    assert!(pawko_personal_shared::conversation::enqueue(&mut h,&queue,&version,APP,"install",&request,&trust_input).unwrap());
    let preview=issue(&mut h,"version.preview");h.execute(|s|s.preview_candidate(&preview,APP,"install",&package_bytes,&digest(&package_bytes),&trust_input)).unwrap();
    let enable=issue(&mut h,"version.enable");h.execute(|s|s.prepare_recovery(&enable,APP,"install",&digest(&package_bytes),&trust_input)).unwrap();
    assert!(h.execute(|s|s.resume_recovery(&enable,APP,"install",&digest(&package_bytes),&trust_input)).unwrap());
    let start=issue(&mut h,"version.start");let open=issue(&mut h,"version.open");
    let prepared=h.execute(|s|s.begin_start(&start,&open,APP,&digest(&package_bytes),"same-attempt",&trust_input)).unwrap();
    assert_eq!(prepared.package,package_bytes);
    // Only after begin_start durably commits is the verified package passed to NSH.
    let mut engine_trust=TrustStore::new();engine_trust.add_root(PublicKey::from_base64(root_text.trim()).unwrap());
    let engine_package=engine_trust.verify(&prepared.package,"").unwrap();
    assert_eq!(engine_package.source.as_bytes(),raw);assert_eq!(engine_package.app.id,APP);assert_eq!(engine_package.capabilities,approved);
    HostProfile::new("0.11.1").check(&engine_package.requirements).unwrap();
    let mut bundle=Bundle::from_package(&engine_package).unwrap();bundle.policy.granted=Some(Capabilities::from_json(approved.as_ref().unwrap()).unwrap());
    let read=issue(&mut h,"draft.read");let write=issue(&mut h,"draft.write");let calc=issue(&mut h,"split.calculate");
    let state=Arc::new(Mutex::new(State{h,read,write,calc}));let (tx,rx)=mpsc::channel();let channel=HostChannel::new();
    for name in ["pawko.split.open","pawko.split.update"] {let state=state.clone();let tx=tx.clone();channel.handle(name,move |call|{
        let mut state=state.lock().unwrap();let State{h,read,write,calc}= &mut *state;
        if revoke && call.name()=="pawko.split.update" {h.execute(|s|s.revoke(&scope("draft.read"))).unwrap();}
        let data=serde_json::to_vec(call.data()).unwrap();let ids=["adult1".into(),"adult2".into(),"child".into()];
        match page::dispatch_json(h,call.name(),call.is_post(),read,write,calc,APP,"Synthetic","test-only",&ids,&data) {
            Ok(bytes)=>{let result:Value=serde_json::from_slice(&bytes).unwrap();tx.send((call.name().to_owned(),result.clone())).unwrap();call.resolve(result);}
            Err(err)=>{tx.send(("denied".into(),Value::Null)).unwrap();call.reject(err);}
        }
    });}
    let mut config=EngineConfig::new(bundle);config.ui_sets=vec![nsh_base::registry()];config.host=channel;
    config.limits.memory_bytes=64<<20;config.limits.max_nodes=5000;config.limits.max_op_values=100_000;config.limits.max_canvas_ops=10_000;
    let (text_tx,text_rx)=mpsc::channel();let nodes=Nodes::default();let engine=Engine::start(config,||ApproxTextEngine,Sink(text_tx,nodes.clone())).unwrap();
    let (name,result)=rx.recv_timeout(Duration::from_secs(20)).expect("page callback missing");
    let deadline=std::time::Instant::now()+Duration::from_secs(20);
    assert_eq!(name,"pawko.split.open");let amounts=if build==1 {json!([10000,10000,10000])} else {json!([12000,12000,6000])};assert_eq!(result["amounts"],amounts);
    let expected_text=if build==1 {["Ready","成人A 100.00","成人B 100.00","儿童 100.00"]} else {["Ready","成人A 120.00","成人B 120.00","儿童 60.00"]};
    let mut seen=std::collections::HashSet::new();while seen.len()<4 {let text=text_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())).unwrap();if expected_text.contains(&text.as_str()){seen.insert(text);}}
    println!("PAGE_OPEN_MOUNT_TEXT_OK_BUILD_{build}");
    if control || revoke {
        assert_eq!(build,1);
        for (person,steps) in [("成人A",5),("成人B",4),("儿童",3)] {
            let graph=format!("{person} graph");let before=node(&nodes,&graph,false).1.unwrap();
            let mut last_result=Value::Null;
            for _ in 0..steps {
                let id=node(&nodes,&format!("{person} weight"),true).0;
                engine.control().dispatch_event(id,EventKind::AccessibilityAction,EventPayload::Map(vec![("actionName",PayloadValue::Str("decrement".into()))]));
                let (name,result)=rx.recv_timeout(Duration::from_secs(20)).expect("control callback missing");
                if revoke {
                    assert_eq!(name,"denied");assert!(result.is_null());
                    loop {if text_rx.recv_timeout(Duration::from_secs(20)).unwrap()=="Update denied"{break;}}
                    let db=rusqlite::Connection::open_with_flags(base.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
                    let count:i64=db.query_row("SELECT COUNT(*) FROM drafts",[],|r|r.get(0)).unwrap();assert_eq!(count,0);
                    println!("REVOKED_CONTROL_UPDATE_NO_DATA_NO_DRAFT");break;
                }
                assert_eq!(name,"pawko.split.update");last_result=result.clone();
                let index=if person=="成人A" {0}else if person=="成人B" {1}else{2};
                let cents=result["amounts"][index].as_u64().unwrap();let text=format!("{person} {}.{:02}",cents/100,cents%100);
                loop {if text_rx.recv_timeout(Duration::from_secs(20)).unwrap()==text{break;}}
            }
            if revoke {break;}
            let after=node(&nodes,&graph,false).1.unwrap();assert_ne!(before,after);
            let (weights,amounts)=match person {"成人A"=>(json!([5,10,10]),json!([6000,12000,12000])),"成人B"=>(json!([5,6,10]),json!([7143,8571,14286])),_=>(json!([5,6,7]),json!([8333,10000,11667]))};
            assert_eq!(last_result["inputs"]["weights"],weights);assert_eq!(last_result["amounts"],amounts);
            println!("ACCESSIBILITY_CONTROL_{person} weights={weights} amounts={amounts} graph_width={before}->{after}");
        }
        if control {
            let mut s=state.lock().unwrap();let State{h,read,..}=&mut *s;let saved=h.execute(|service|service.open_draft(read,APP)).unwrap().unwrap();
            let saved:Value=serde_json::from_str(&saved.2).unwrap();assert_eq!(saved["weights"],json!([5,6,7]));
            println!("ACCESSIBILITY_CONTROL_SAVED_5_6_7");
        }
    }
    if !revoke {
        let mut state=state.lock().unwrap();
        let status=issue(&mut state.h,"version.status");
        assert_eq!(state.h.execute(|service|service.startup_state(&status,APP)).unwrap(),Some(StartupState::Unconfirmed));
        println!("MOUNT_WITHOUT_WINDOW_HEALTH_REMAINS_UNCONFIRMED");
    }
    drop(engine);drop(state);
    // A synthetic view was closed before a trusted health observation. No healthy receipt is issued.
    let mut h=session(&base);let stale=issue(&mut h,"version.start");
    assert!(h.execute(|s|s.finish_start(&stale,&prepared.lease,StartupOutcome::Failed,&trust_input)).is_err());
    println!("CLOSED_VIEW_LATE_DIFFERENT_SESSION_RECEIPT_DENIED");
}
