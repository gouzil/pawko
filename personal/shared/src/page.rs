//! Host-side adapter; callers bind scopes and source from the trusted view, not JSON.
use crate::{Service, Ticket};
use serde_json::{json, Value};

pub(crate) fn inputs(value: &Value) -> Result<(u64, Vec<String>, Vec<u64>), String> {
    let obj=value.as_object().ok_or("invalid input")?;
    if obj.len()!=3 { return Err("invalid input fields".into()); }
    let total=obj.get("total").and_then(Value::as_u64).ok_or("invalid total")?;
    let ids: Vec<String>=obj.get("ids").and_then(Value::as_array).ok_or("invalid ids")?.iter().map(|x|x.as_str().map(str::to_owned).ok_or("invalid id".to_owned())).collect::<Result<_,_>>()?;
    let weights: Vec<u64>=obj.get("weights").and_then(Value::as_array).ok_or("invalid weights")?.iter().map(|x|x.as_u64().ok_or("invalid weight".to_owned())).collect::<Result<_,_>>()?;
    let mut unique=std::collections::HashSet::new();
    if ids.is_empty() || ids.len()>12 || ids.len()!=weights.len() || ids.iter().any(|x|x.is_empty() || x.len()>24 || !x.bytes().all(|b|b.is_ascii_alphanumeric()) || !unique.insert(x)) { return Err("invalid ids".into()); }
    Ok((total,ids,weights))
}

fn local_fixed(value: &mut Value) -> Result<Option<u64>, String> {
    value
        .as_object_mut()
        .ok_or("invalid input")?
        .remove("fixed")
        .map(|fixed| fixed.as_u64().ok_or_else(|| "invalid fixed fare".into()))
        .transpose()
}

/// The host passes currently authorized tickets, stable app and its own title/source.
/// It must serialize the call with session changes and revocations across all instances.
pub fn handle(service: &mut Service, read: &Ticket, write: &Ticket, calc: &Ticket, app: &str, title: &str, source: &str, expected_ids: &[String], request: &Value, update: bool) -> Result<Value,String> {
    for t in [write, calc] {
        if t.scope.user != read.scope.user || t.scope.device != read.scope.device || t.scope.page != read.scope.page || t.scope.task != read.scope.task || t.scope.resource != read.scope.resource {
            return Err("view scope mismatch".into());
        }
    }
    service.check(read,"draft.read",app)?;
    service.check_with_pending(write,"draft.write",app,true)?;
    service.check(calc,"split.calculate",app)?;
    let mut local_request = request.clone();
    local_fixed(&mut local_request)?;
    let (_, ids, _)=inputs(&local_request)?;
    if ids != expected_ids { return Err("untrusted member ids".into()); }
    let current=service.open_draft(read,app)?;
    let mut selected=if update { request.clone() } else if let Some((_,_,saved))=&current { serde_json::from_str(saved).map_err(|_|"invalid stored inputs")? } else { request.clone() };
    let mut selected_core = selected.clone();
    let mut fixed = local_fixed(&mut selected_core)?;
    let (chosen_total, chosen_ids, chosen_weights)=inputs(&selected_core)?;
    if chosen_ids != ids { return Err("member ids changed".into()); }
    if let (true, Some((_, _, saved))) = (update, &current) {
        let mut prior: Value = serde_json::from_str(saved).map_err(|_| "invalid stored inputs")?;
        let prior_fixed = local_fixed(&mut prior)?;
        if inputs(&prior)?.1 != ids {
            return Err("member ids changed".into());
        }
        // A page using the earlier three-field request does not edit the saved fare.
        if let (None, Some(value)) = (fixed, prior_fixed) {
            fixed = Some(value);
            selected["fixed"] = json!(value);
        }
    }
    let amounts=service.calculate(calc,app,chosen_total,fixed.unwrap_or(0),&chosen_weights)?;
    if update { let local_title=current.as_ref().map(|(name,_,_)|name.as_str()).unwrap_or(title); service.save_draft(write,app,local_title,source,&selected.to_string())?; }
    Ok(json!({"inputs":selected,"amounts":amounts}))
}

/// Platform resolves authority and serializes lifecycle before invoking this entry.
/// An error leaves the exclusive host unready until explicit recovery.
pub fn dispatch(host: &mut crate::exclusive::ExclusiveHost, method: &str, read: &Ticket, write: &Ticket, calc: &Ticket, app: &str, title: &str, source: &str, expected_ids: &[String], request: &Value) -> Result<Value, String> {
    for ticket in [read, write, calc] {
        host.check_page_revocation(ticket)?;
    }
    host.execute(|service| {
        let update = match method {
            "pawko.split.open" => false,
            "pawko.split.update" => true,
            _ => return Err("unsupported personal host method".into()),
        };
        handle(service, read, write, calc, app, title, source, expected_ids, request, update)
    })
}

/// Adapter for native NSH host calls. Host must bind identity, tickets, view
/// lifecycle and startup verification independently; posts cannot mutate data.
pub fn dispatch_json(
    host: &mut crate::exclusive::ExclusiveHost,
    method: &str,
    is_post: bool,
    read: &Ticket,
    write: &Ticket,
    calc: &Ticket,
    app: &str,
    title: &str,
    source: &str,
    expected_ids: &[String],
    data: &[u8],
) -> Result<Vec<u8>, String> {
    if is_post {
        return Err("host posts are not permitted".into());
    }
    if method != "pawko.split.open" && method != "pawko.split.update" {
        return Err("unsupported personal host method".into());
    }
    if data.len() > 4096 {
        return Err("host request too large".into());
    }
    let request: Value = serde_json::from_slice(data).map_err(|_| "invalid host JSON")?;
    let result = dispatch(
        host,
        method,
        read,
        write,
        calc,
        app,
        title,
        source,
        expected_ids,
        &request,
    )?;
    serde_json::to_vec(&result).map_err(|_| "invalid host response".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Scope;
    #[test]
    fn host_adapter_persists_inputs_and_rejects_revoked_writes() {
        let dir=std::env::temp_dir().join(format!("pawko-page-test-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut s=Service::initialize(&dir.join("state.sqlite"),"alice","test-device").unwrap();
        let scope=|action:&str|Scope{user:"alice".into(),device:"test-device".into(),page:"test-view".into(),action:action.into(),task:"test-task".into(),resource:"test-app".into()};
        let mut issue=|action|{let p=scope(action);s.grant(p.clone()).unwrap();s.authorize(p).unwrap()};
        let read=issue("draft.read");let write=issue("draft.write");let calc=issue("split.calculate");
        let ids=vec!["alice".to_owned(),"bob".to_owned(),"child".to_owned()];
        let a=json!({"total":30000,"ids":["alice","bob","child"],"weights":[2,2,1]});
        let r=handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&a,true).unwrap();
        assert_eq!(r["amounts"],json!([12000,12000,6000]));
        let defaults=json!({"total":30000,"ids":["alice","bob","child"],"weights":[1,1,1]});
        assert_eq!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&defaults,false).unwrap()["inputs"],a);
        for weights in [vec![5,10,10],vec![5,5,10],vec![5,5,7]] {
            let drag=json!({"total":30001,"ids":["alice","bob","child"],"weights":weights});
            let receipt=handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&drag,true).unwrap();
            assert_eq!(receipt["amounts"].as_array().unwrap().iter().map(|x|x.as_u64().unwrap()).sum::<u64>(),30001);
        }
        let expected=json!({"total":30001,"ids":["alice","bob","child"],"weights":[5,5,7]});
        assert_eq!(handle(&mut s,&read,&write,&calc,"test-app","revised","trusted source 2",&ids,&defaults,false).unwrap()["inputs"],expected);
        let wrong=json!({"total":30000,"ids":["alice","bob","other"],"weights":[1,1,1]});
        assert!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&wrong,true).is_err());
        s.revoke(&scope("draft.write")).unwrap();
        assert!(handle(&mut s,&read,&write,&calc,"test-app","synthetic","trusted source",&ids,&defaults,true).is_err());
        let new_read={let p=scope("draft.read");s.authorize(p).unwrap()};
        let saved=s.open_draft(&new_read,"test-app").unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&saved.2).unwrap(),expected);
        assert_eq!(saved.1,"trusted source");
        drop(s);std::fs::remove_dir_all(dir).unwrap();
    }
}
