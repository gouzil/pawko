//! Controlled, signed test page: real NSH engine and Rust callback, no platform view.
use nsh_engine::{Bundle,Capabilities,Engine,EngineConfig,HostChannel,MountSink};
use nsh_core::{MountBatch,MountItem,ApproxTextEngine};
use nsh_engine::package::{HostProfile,PublicKey,TrustStore};
use pawko_personal_shared::{Service,Ticket,exclusive::ExclusiveHost,page,policy::Scope};
use serde_json::{json,Value};
use std::{path::Path,sync::{Arc,Mutex,mpsc},time::Duration};
const APP:&str="com.example.pawko.planexperiment";
struct State { h:ExclusiveHost,read:Ticket,write:Ticket,calc:Ticket }
fn scope(action:&str)->Scope {Scope{user:"synthetic".into(),device:"device".into(),page:"page".into(),action:action.into(),task:"task".into(),resource:APP.into()}}
fn issue(h:&mut ExclusiveHost,action:&str)->Ticket {h.execute(|s|{let p=scope(action);s.grant(p.clone())?;s.authorize(p)}).unwrap()}
struct Sink(mpsc::Sender<String>);
impl MountSink for Sink {
    fn submit(&self,batch:MountBatch) { for item in batch.items { if let MountItem::Text{text,..}=item { let _=self.0.send(text.text.clone()); } } }
    fn report_error(&self,message:&str){eprintln!("ENGINE_ERROR {message}");}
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
fn main(){
    #[cfg(target_os="android")] deny_network_for_test_process();
    let args:Vec<_>=std::env::args().collect();assert_eq!(args.len(),5);
    let revoke=args[4]=="revoke";let expired=args[4]=="expired-control";assert!(revoke || expired || args[4]=="allow");
    let root_text=std::fs::read_to_string(&args[2]).unwrap();
    let root=PublicKey::from_base64(root_text.trim()).unwrap();
    let mut trust=TrustStore::new();trust.add_root(root);
    let approved=json!({"network":{"hosts":[],"http":[]},"process":{"execute":[],"exit":false,"env":[]},"fs":{"read":[],"write":[]},"statusBar":false,"clipboard":false,"picker":false,"host":["pawko.split.open","pawko.split.update"],"openUrl":false});
    let bytes=std::fs::read(&args[1]).unwrap();
    let mut shared_trust=nsh_package::TrustStore::new();shared_trust.add_root(nsh_package::PublicKey::from_base64(root_text.trim()).unwrap());
    let checked=pawko_personal_trust::verify(&shared_trust,&bytes,"",APP,&nsh_package::HostProfile::new("0.11.1"),&Some(approved.clone()));
    if expired {
        assert!(trust.verify(&bytes,"").is_ok());
        assert_eq!(checked.unwrap_err(),"certificate not currently valid");
        println!("OFFICIAL_SIGNATURE_ACCEPTED_SHARED_CERT_EXPIRED_BEFORE_START");
        return;
    }
    let shared=checked.expect("package not currently valid");
    let package=trust.verify(&bytes,"").unwrap();
    assert_eq!(package.app.id,APP);assert_eq!(package.capabilities,Some(approved.clone()));
    HostProfile::new("0.11.1").check(&package.requirements).unwrap();
    assert_eq!(package.source,shared.source);assert_eq!(package.app.build,1);
    let mut bundle=Bundle::from_package(&package).unwrap();
    bundle.policy.granted=Some(Capabilities::from_json(&approved).unwrap());
    let dir=Path::new(&args[3]);std::fs::create_dir(dir).unwrap();std::fs::write(dir.join("authority.lock"),b"").unwrap();
    drop(Service::initialize(&dir.join("state.sqlite"),"synthetic","device").unwrap());
    let mut h=ExclusiveHost::acquire(dir,"synthetic","device").unwrap();h.recover().unwrap();
    let read=issue(&mut h,"draft.read");let write=issue(&mut h,"draft.write");let calc=issue(&mut h,"split.calculate");
    let state=Arc::new(Mutex::new(State{h,read,write,calc}));let (tx,rx)=mpsc::channel();let channel=HostChannel::new();
    for name in ["pawko.split.open","pawko.split.update"] {let state=state.clone();let tx=tx.clone();channel.handle(name,move |call|{
        let mut state=state.lock().unwrap();let State{h,read,write,calc}= &mut *state;
        if revoke && call.name()=="pawko.split.open" { h.execute(|s|s.revoke(&scope("draft.read"))).unwrap(); }
        let data=serde_json::to_vec(call.data()).unwrap();let ids=["alice".into(),"bob".into(),"child".into()];
        match page::dispatch_json(h,call.name(),call.is_post(),read,write,calc,APP,"Synthetic","test-only",&ids,&data){
            Ok(bytes)=>{let result:Value=serde_json::from_slice(&bytes).unwrap();tx.send((call.name().to_string(),result.clone())).unwrap();call.resolve(result);}
            Err(err)=>{tx.send(("denied".into(),Value::Null)).unwrap();call.reject(err);}
        }
    });}
    let mut config=EngineConfig::new(bundle);config.ui_sets=vec![nsh_base::registry()];config.host=channel;
    config.limits.memory_bytes=64<<20;config.limits.max_nodes=5000;config.limits.max_op_values=100_000;config.limits.max_canvas_ops=10_000;
    let (text_tx,text_rx)=mpsc::channel();
    let _engine=Engine::start(config,||ApproxTextEngine,Sink(text_tx)).unwrap();
    let (name,result)=rx.recv_timeout(Duration::from_secs(20)).expect("page callback missing");
    let deadline=std::time::Instant::now()+Duration::from_secs(20);
    if revoke {
        assert_eq!(name,"denied");assert!(result.is_null());
        loop {let text=text_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())).expect("denied text missing"); if text=="Open denied" {break;} assert_ne!(text,"Ready");}
        let db=rusqlite::Connection::open_with_flags(dir.join("state.sqlite"),rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let count:i64=db.query_row("SELECT COUNT(*) FROM drafts",[],|row|row.get(0)).unwrap();assert_eq!(count,0);
        println!("REVOKED_OPEN_NO_DATA_NO_DRAFT_OK");
    } else {
        assert_eq!(name,"pawko.split.open");assert_eq!(result["amounts"],json!([10000,10000,10000]));
        let mut seen=std::collections::HashSet::new();
        while seen.len()<4 {
            let text=text_rx.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())).expect("rendered text missing");
            if ["Ready","Alice 100.00","Bob 100.00","Child 100.00"].contains(&text.as_str()){seen.insert(text);}
        }
        println!("OPEN_REAL_PAGE_RUST_REPLY_AND_MOUNT_TEXT_OK");
    }
}
