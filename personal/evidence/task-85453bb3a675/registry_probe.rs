//! Independent consumer of the exact read-only 408a834 service snapshot.
mod services;
mod policy;
use services::{Capability,Registry,ResolveError,Service};
use policy::{Policy,Scope};
use std::collections::HashMap;
fn cap(name:&str,version:u32)->Capability {Capability{name:name.into(),version}}
fn service(pkg:&str,capability:Capability,required:Vec<Capability>,optional:Vec<Capability>)->Service {Service{package:pkg.into(),capability,required,optional}}
#[test]
fn selected_personal_service_waits_for_exact_model_without_granting_authority(){
    // Names are synthetic interface probes, not declared product capabilities.
    let personal=cap("test.personal.generate",1);let model=cap("test.model.infer",1);let memory=cap("test.memory.read",1);
    let mut registry=Registry::default();
    registry.register(service("test-personal",personal.clone(),vec![model.clone()],vec![memory.clone()])).unwrap();
    let mut selection=HashMap::from([(personal.clone(),"test-personal".into()),(model.clone(),"test-model".into())]);
    assert!(matches!(registry.resolve(&personal,&selection),Err(ResolveError::Missing(x)) if x==model));
    registry.register(service("test-model",cap("test.model.infer",2),vec![],vec![])).unwrap();
    assert!(matches!(registry.resolve(&personal,&selection),Err(ResolveError::Missing(x)) if x==model));
    registry.register(service("test-model",model.clone(),vec![],vec![])).unwrap();
    let resolved=registry.resolve(&personal,&selection).unwrap();assert_eq!(resolved.iter().map(|x|x.capability.clone()).collect::<Vec<_>>(),vec![model.clone(),personal.clone()]);assert_eq!(resolved[1].optional,vec![memory]);
    let permission=Scope{user:"test-user".into(),device:"test-device".into(),page:"test-page".into(),action:"conversation.generate".into(),task:"test-request".into(),resource:"test-app".into()};
    let mut policy=Policy::default();assert!(policy.authorize(&permission).is_none());
    assert!(policy.grant(permission.clone()));assert!(policy.authorize(&permission).is_some());
    policy.revoke(&permission);assert!(policy.authorize(&permission).is_none());
    assert!(registry.unregister("test-model",&model));
    assert!(matches!(registry.resolve(&personal,&selection),Err(ResolveError::Missing(x)) if x==model));
    selection.remove(&model);assert!(matches!(registry.resolve(&personal,&selection),Err(ResolveError::Missing(x)) if x==model));
}
