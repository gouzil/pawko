//! Trusted-host pipe adapter. Pages never call this executable directly.
use std::io::{self, BufRead, Write};
use pawko_album::{authorize_write, decide, Decision, Intent, Snapshot};
use pawko_album::policy::{Policy, Scope};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireScope { user:String, device:String, page:String, action:String, task:String, resource:String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request { allowed:bool, scope:WireScope, snapshot:Snapshot, intent:Option<Intent> }
fn main() -> io::Result<()> {
    let mut out=io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response=match line.ok().and_then(|line| serde_json::from_str::<Request>(&line).ok()) {
            Some(r) => {
                let s=r.scope;
                let scope=Scope { user:s.user,device:s.device,page:s.page,action:s.action,task:s.task,resource:s.resource };
                let mut policy=Policy::default();
                if !r.allowed || !policy.grant(scope.clone()) { "deny" }
                else if let Some(intent)=r.intent {
                    match decide(&policy,&scope,&r.snapshot,&intent) {
                        Ok(Decision::Apply(a)) if a.recheck(&policy,&r.snapshot).is_ok() => "apply",
                        Ok(Decision::AlreadyAccepted)|Ok(Decision::AlreadyComplete(_)) => "duplicate",
                        _ => "deny",
                    }
                } else if authorize_write(&policy,&scope,&r.snapshot).and_then(|a|a.recheck(&policy,&r.snapshot)).is_ok() { "apply" }
                else { "deny" }
            }
            None => "deny",
        };
        writeln!(out,"{response}")?;out.flush()?;
    }
    Ok(())
}
