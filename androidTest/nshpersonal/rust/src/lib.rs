use pawko_album::policy::{Permit, Policy, Scope};
use serde_json::Value;
use std::sync::Mutex;

struct Session { id:u64, scope:Scope, policy:Policy }
struct Pending { id:u64, session:u64, permit:Permit, scope:Scope }
struct State { next_session:u64, next_request:u64, session:Option<Session>, pending:Vec<Pending> }
static STATE:Mutex<State>=Mutex::new(State { next_session:0, next_request:0, session:None, pending:Vec::new() });
fn text<'a>(v:&'a Value,key:&str)->Option<&'a str>{v.get(key)?.as_str().filter(|s|!s.is_empty()&&!s.contains('\0'))}
fn run(op:i32,v:Value)->i64 {
    let Ok(mut state)=STATE.lock() else{return 0};
    if op==0 {
        let (Some(user),Some(device))=(text(&v,"user"),text(&v,"device")) else{return 0};
        let Some(next)=state.next_session.checked_add(1).filter(|x|*x<=i64::MAX as u64) else{return 0};
        state.next_session=next;
        let scope=Scope {user:user.into(),device:device.into(),page:"personal.test".into(),action:"fixture.write".into(),task:"test-task".into(),resource:"test-counter".into()};
        state.session=Some(Session{id:next,scope,policy:Policy::default()});
        return next as i64;
    }
    let Some(session_id)=v.get("session").and_then(Value::as_u64) else{return 0};
    let Some(session)=state.session.as_mut().filter(|s|s.id==session_id) else{return 0};
    match op {
        1 => session.policy.grant(session.scope.clone()) as i64,
        2 => {
            let scope=session.scope.clone();
            let Some(permit)=session.policy.authorize(&scope) else{return 0};
            let Some(next)=state.next_request.checked_add(1).filter(|x|*x<=i64::MAX as u64) else{return 0};
            state.next_request=next;state.pending.push(Pending{id:next,session:session_id,permit,scope});next as i64
        }
        3 => {session.policy.revoke(&session.scope);1}
        4 => {
            let Some(request)=v.get("request").and_then(Value::as_u64) else{return 0};
            let Some(user)=text(&v,"user") else{return 0};
            let Some(device)=text(&v,"device") else{return 0};
            let Some(action)=text(&v,"action") else{return 0};
            let session=state.session.as_ref().unwrap();
            let Some(p)=state.pending.iter().find(|p|p.id==request&&p.session==session_id) else{return 0};
            (p.scope.user==user&&p.scope.device==device&&p.scope.action==action&&session.policy.current(&p.permit,&p.scope)) as i64
        }
        _=>0,
    }
}
#[no_mangle]
pub unsafe extern "C" fn personal_probe_invoke(op:i32,data:*const u8,len:usize)->i64 {
    if data.is_null()||len>100000{return 0;}
    match serde_json::from_slice(std::slice::from_raw_parts(data,len)){Ok(v)=>run(op,v),Err(_)=>0}
}
