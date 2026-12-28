//! Host-side adapter; callers bind scopes and source from the trusted view, not JSON.
use crate::{Service, Ticket};
use serde_json::{json, Value};

fn inputs(value: &Value) -> Result<(u64, Vec<String>, Vec<u64>), String> {
    let obj=value.as_object().ok_or("invalid input")?;
    if obj.len()!=3 { return Err("invalid input fields".into()); }
    let total=obj.get("total").and_then(Value::as_u64).ok_or("invalid total")?;
    let ids: Vec<String>=obj.get("ids").and_then(Value::as_array).ok_or("invalid ids")?.iter().map(|x|x.as_str().map(str::to_owned).ok_or("invalid id".to_owned())).collect::<Result<_,_>>()?;
    let weights: Vec<u64>=obj.get("weights").and_then(Value::as_array).ok_or("invalid weights")?.iter().map(|x|x.as_u64().ok_or("invalid weight".to_owned())).collect::<Result<_,_>>()?;
    let mut unique=std::collections::HashSet::new();
    if ids.is_empty() || ids.len()>12 || ids.len()!=weights.len() || ids.iter().any(|x|x.is_empty() || x.len()>24 || !x.bytes().all(|b|b.is_ascii_alphanumeric()) || !unique.insert(x)) { return Err("invalid ids".into()); }
    Ok((total,ids,weights))
}

/// The host passes currently authorized tickets, stable app and its own title/source.
/// It must serialize the call with session changes and revocations across all instances.
pub fn handle(service: &mut Service, read: &Ticket, write: &Ticket, calc: &Ticket, app: &str, title: &str, source: &str, expected_ids: &[String], request: &Value, update: bool) -> Result<Value,String> {
    let (_, ids, _)=inputs(request)?;
    if ids != expected_ids { return Err("untrusted member ids".into()); }
    let current=service.open_draft(read,app)?;
    let selected=if update { request.clone() } else if let Some((_,_,saved))=&current { serde_json::from_str(saved).map_err(|_|"invalid stored inputs")? } else { request.clone() };
    let (chosen_total, chosen_ids, chosen_weights)=inputs(&selected)?;
    if chosen_ids != ids { return Err("member ids changed".into()); }
    if update { if let Some((_,_,saved))=&current { let v:Value=serde_json::from_str(saved).map_err(|_|"invalid stored inputs")?; if inputs(&v)?.1 != ids { return Err("member ids changed".into()); } } }
    let amounts=service.calculate(calc,app,chosen_total,0,&chosen_weights)?;
    if update { service.save_draft(write,app,title,source,&selected.to_string())?; }
    Ok(json!({"inputs":selected,"amounts":amounts}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Scope;
    #[test]
    fn host_adapter_persists_inputs_and_rejects_revoked_writes() {
        let dir=std::env::temp_dir().join(format!("pawko-page-test-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut s=Service::open(&dir.join("state.sqlite"),"alice","test-device").unwrap();
        let scope=|action:&str|Scope{user:"alice".into(),device:"test-device".into(),page:"test-view".into(),action:action.into(),task:"test-task".into(),resource:"test-app".into()};
        let mut issue=|action|{let p=scope(action);s.grant(p.clone());s.authorize(p).unwrap()};
        let read=issue("draft.read");let write=issue("draft.write");let calc=issue("split.calculate");
        let ids=vec!["alice".to_owned(),"bob".to_owned(),"child".to_owned()];
        let a=json!({"total":30000,"ids":["alice","bob","child"],"weights":[2,2,1]});
        let r=handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&a,true).unwrap();
        assert_eq!(r["amounts"],json!([12000,12000,6000]));
        let defaults=json!({"total":30000,"ids":["alice","bob","child"],"weights":[1,1,1]});
        assert_eq!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&defaults,false).unwrap()["inputs"],a);
        let wrong=json!({"total":30000,"ids":["alice","bob","other"],"weights":[1,1,1]});
        assert!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&wrong,true).is_err());
        s.revoke(&scope("draft.write"));
        assert!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&defaults,true).is_err());
        drop(s);std::fs::remove_dir_all(dir).unwrap();
    }
}
