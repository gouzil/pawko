//! Platform-independent validation for the built-in task page.
use serde_json::Value;
pub fn valid(value:&Value)->bool {
    let Some(generation)=value.get("generation").and_then(Value::as_str) else{return false};
    let Some(cards)=value.get("cards").and_then(Value::as_array) else{return false};
    let Some(selected)=value.get("selected").and_then(Value::as_u64) else{return false};
    matches!(value.get("mode").and_then(Value::as_str),Some("list"|"detail"))&&
    !generation.is_empty()&&generation.len()<=20&&generation.bytes().all(|c|c.is_ascii_digit())&&cards.len()<=512&&
    (cards.is_empty()&&selected==0||selected<cards.len() as u64)&&cards.iter().all(|c|
        ["id","title","group","body"].iter().all(|key|c.get(*key).and_then(Value::as_str).is_some_and(|s|s.len()<=65536))&&
        c.get("actions").and_then(Value::as_array).is_some_and(|a|a.len()<=64&&a.iter().all(|x|x.as_str().is_some_and(|s|s.len()<=512))))
}
pub fn selected(input:&Value,state:&Value,action:bool)->Option<String> {
    if state.get("mode")?.as_str()?!=if action {"detail"}else{"list"}{return None;}
    let generation=state.get("generation")?.as_str()?;
    if input.get("generation")?.as_str()?!=generation{return None;}
    let index=input.get("index")?.as_u64()? as usize;
    let card=state.get("cards")?.as_array()?.get(index)?;
    if input.get("id")?.as_str()?!=card.get("id")?.as_str()?{return None;}
    if action {
        if state.get("selected")?.as_u64()? as usize != index{return None;}
        let action=input.get("action")?.as_u64()? as usize;
        card.get("actions")?.as_array()?.get(action)?.as_str()?;
        Some(format!("action,{generation},{index},{action}"))
    } else {Some(format!("select,{generation},{index}"))}
}
#[cfg(test)] mod tests {use super::*; use serde_json::json;
#[test] fn rejects_stale_or_wrong_selection(){let mut s=json!({"generation":"5","mode":"list","selected":0,"cards":[{"id":"a","title":"A","group":"","body":"B","actions":["go"]}]});assert!(valid(&s));assert!(selected(&json!({"generation":"5","index":0,"id":"a"}),&s,false).is_some());assert!(selected(&json!({"generation":"4","index":0,"id":"a"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"b"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":0}),&s,true).is_none());s["mode"]=json!("detail");assert!(selected(&json!({"generation":"5","index":0,"id":"a"}),&s,false).is_none());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":0}),&s,true).is_some());assert!(selected(&json!({"generation":"5","index":0,"id":"a","action":1}),&s,true).is_none());}}
