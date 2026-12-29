//! Read-only task projection. The platform provider remains locked until it can
//! authenticate an unlocked session, consent and a protected metadata index.
use std::{ptr,sync::{Mutex,OnceLock}};
use pawko_album::{policy::{Policy,Scope},session::Evidence,task_view::{Access,Host,ReadPermit,ResultView,StoredTask,View}};
use serde_json::{json,Value};

struct NativeHost;
impl Host for NativeHost {
    fn current_scope(&mut self)->Result<Scope,Access> {Err(Access::Locked)}
    fn evidence(&mut self,_:&Scope)->Result<Evidence,Access> {Err(Access::Locked)}
    fn read(&mut self,_:ReadPermit<'_>)->Result<StoredTask,()> {Err(())}
}
struct Desktop {policy:Policy,host:Box<dyn Host+Send>,view:Option<View>}
impl Desktop {
    fn new()->Self {Self{policy:Policy::default(),host:Box::new(NativeHost),view:None}}
    fn read(&mut self)->Value {
        // The caller serializes this check and presentation on the native UI thread.
        struct Adapter<'a>(&'a mut (dyn Host+Send));
        impl Host for Adapter<'_> {
            fn current_scope(&mut self)->Result<Scope,Access>{self.0.current_scope()}
            fn evidence(&mut self,s:&Scope)->Result<Evidence,Access>{self.0.evidence(s)}
            fn read(&mut self,p:ReadPermit<'_>)->Result<StoredTask,()>{self.0.read(p)}
        }
        let mut host=Adapter(self.host.as_mut());
        let result=if let Some(v)=&self.view {v.read(&self.policy,&mut host)} else {
            match View::bind(&self.policy,&mut host) {Ok(v)=>{let result=v.read(&self.policy,&mut host);self.view=Some(v);result},Err(e)=>e.into()}
        };
        let value=match result {
            ResultView::Locked=>json!({"state":"locked"}),
            ResultView::Denied=>json!({"state":"denied"}),
            ResultView::Unavailable=>json!({"state":"unavailable"}),
            ResultView::Empty=>json!({"state":"empty"}),
            ResultView::Present(s)=>json!({"state":"present","id":s.task_id,"term":s.term,"revision":s.revision,"status":s.status,"progress":s.progress,"cover":s.cover,"count":s.count}),
        };
        if value.get("state").and_then(Value::as_str)!=Some("present") {self.view=None;}
        value
    }
}
static DESKTOP:OnceLock<Mutex<Desktop>>=OnceLock::new();
fn desktop()->&'static Mutex<Desktop>{DESKTOP.get_or_init(||Mutex::new(Desktop::new()))}
/// Synchronous, bounded JSON copied to a caller buffer; no pointer is retained.
#[no_mangle] pub unsafe extern "C" fn pawko_desktop_task_read(out:*mut u8,capacity:usize)->usize {
    if out.is_null() || capacity==0 {return 0;}
    let value=desktop().lock().map(|mut d|d.read()).unwrap_or_else(|_|json!({"state":"unavailable"}));
    let Ok(bytes)=serde_json::to_vec(&value) else{return 0;};if bytes.len()>capacity{return 0;}
    unsafe{ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());}bytes.len()
}
#[no_mangle] pub extern "C" fn pawko_desktop_task_invalidate(){crate::desktop_chat::invalidate();if let Ok(mut d)=desktop().lock(){d.view=None;d.policy.revoke_all();d.host=Box::new(NativeHost);}}

#[cfg(feature="desktop-view-test")]
#[path="desktop_fixture.rs"]
mod fixture;
