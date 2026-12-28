use pawko_personal_shared::{Service,Ticket,page,policy::Scope,exclusive::ExclusiveHost};
use serde_json::{Value,json};
use std::{ffi::{CStr,CString,c_char},path::Path,sync::Mutex,fs::OpenOptions,os::unix::fs::OpenOptionsExt};
const APP:&str="com.example.pawko.planexperiment";
struct Tickets { read:Ticket, write:Ticket, calc:Ticket, queue:Ticket }
struct Host { owner:ExclusiveHost, user:String, tickets:Option<Tickets>, third_id:String }
static HOST:Mutex<Option<Host>>=Mutex::new(None);
static STALE:Mutex<Option<Tickets>>=Mutex::new(None);
fn scope(user:&str,action:&str)->Scope {Scope{user:user.into(),device:"test-device".into(),page:"test-view".into(),action:action.into(),task:"test-task".into(),resource:APP.into()}}
fn issue(owner:&mut ExclusiveHost,user:&str)->Result<Tickets,String>{
    let mut one=|action|owner.execute(|s|{let p=scope(user,action);s.grant(p.clone())?;s.authorize(p)});
    Ok(Tickets{read:one("draft.read")?,write:one("draft.write")?,calc:one("split.calculate")?,queue:one("draft.enqueue")?})
}
fn run(op:i32,v:Value)->Result<Value,String>{
    let mut guard=HOST.lock().map_err(|_|"host lock")?;
    if op==10 {
        // Explicit isolated first-install provisioning, never used as a missing-state fallback.
        let dir=v.get("path").and_then(Value::as_str).ok_or("missing path")?;let dir=Path::new(dir);
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(dir.join("authority.lock")).map_err(|e|e.to_string())?;
        drop(Service::initialize(&dir.join("state.sqlite"),"alice","test-device")?);return Ok(json!(true));
    }
    if op==0 {
        let dir=v.get("path").and_then(Value::as_str).ok_or("missing path")?;
        let third=v.get("third_id").and_then(Value::as_str).unwrap_or("child");if third!="child"&&third!="charlie"{return Err("invalid fixture".into());}
        let owner=ExclusiveHost::acquire(Path::new(dir),"alice","test-device")?;
        *guard=Some(Host{owner,user:"alice".into(),tickets:None,third_id:third.into()});return Ok(json!(true));
    }
    let h=guard.as_mut().ok_or("no host")?;
    match op {
        11=>{h.owner.recover()?;Ok(json!(true))},
        12=>h.owner.execute(|_|Ok(json!(true))),
        5=>{h.tickets=Some(issue(&mut h.owner,&h.user)?);Ok(json!(true))},
        2|3=>{let ids=vec!["alice".into(),"bob".into(),h.third_id.clone()];let t=h.tickets.as_ref().ok_or("no tickets")?;
            page::dispatch(&mut h.owner,if op==3{"pawko.split.update"}else{"pawko.split.open"},&t.read,&t.write,&t.calc,APP,"synthetic","trusted test source",&ids,&v)},
        15=>{let ids=vec!["alice".into(),"bob".into(),h.third_id.clone()];let t=h.tickets.as_ref().ok_or("no tickets")?;page::dispatch(&mut h.owner,"pawko.split.unapproved",&t.read,&t.write,&t.calc,APP,"synthetic","trusted test source",&ids,&v)},
        4=>{h.owner.execute(|s|s.revoke(&scope(&h.user,"draft.write")))?;Ok(json!(true))},
        6|13=>{let next=if op==6{"bob"}else{"alice"};h.owner.execute(|s|s.switch_identity(next,"test-device"))?;h.user=next.into();Ok(json!(true))},
        7=>{let t=h.tickets.as_ref().ok_or("no tickets")?;h.owner.execute(|s|s.enqueue(&t.queue,APP,"test-request").map(|x|json!(x)))},
        8=>{let t=h.tickets.as_ref().ok_or("no tickets")?;h.owner.execute(|s|s.pending(&t.read,APP).map(|x|json!(x.len())))},
        9=>{let old=guard.take().ok_or("no host")?;*STALE.lock().map_err(|_|"stale lock")?=old.tickets;drop(old.owner);Ok(json!(true))},
        14=>{let stale=STALE.lock().map_err(|_|"stale lock")?;let t=stale.as_ref().ok_or("no stale tickets")?;let ids=vec!["alice".into(),"bob".into(),h.third_id.clone()];
            page::dispatch(&mut h.owner,"pawko.split.update",&t.read,&t.write,&t.calc,APP,"synthetic","trusted test source",&ids,&v)},
        _=>Err("invalid operation".into()),
    }
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn service_probe_call(op:i32,p:*const c_char)->*mut c_char {
    if p.is_null(){return std::ptr::null_mut()};
    let value=unsafe{CStr::from_ptr(p)}.to_str().ok().and_then(|s|serde_json::from_str(s).ok());
    let response=match value {Some(v)=>match run(op,v){Ok(v)=>json!({"ok":true,"value":v}),Err(_)=>json!({"ok":false})},None=>json!({"ok":false})};
    CString::new(response.to_string()).unwrap().into_raw()
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn service_probe_free(p:*mut c_char){if !p.is_null(){drop(unsafe{CString::from_raw(p)});}}
