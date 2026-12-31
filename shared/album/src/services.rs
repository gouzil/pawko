//! Built-in service selection contract. Hosts retain control of all side effects.
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Capability { pub name: String, pub version: u32 }

#[derive(Clone, Debug)]
pub struct Service {
    pub package: String,
    pub capability: Capability,
    pub required: Vec<Capability>,
    pub optional: Vec<Capability>,
}

#[derive(Default)]
pub struct Registry { services: HashMap<(String, Capability), Service> }

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError { Missing(Capability), Cycle(Capability), Duplicate }

impl Registry {
    /// Registration describes a built-in; it does not start code or grant permissions.
    pub fn register(&mut self, service: Service) -> Result<(), ResolveError> {
        let key = (service.package.clone(), service.capability.clone());
        if self.services.contains_key(&key) { return Err(ResolveError::Duplicate); }
        self.services.insert(key, service);
        Ok(())
    }
    pub fn unregister(&mut self, package: &str, capability: &Capability) -> bool {
        self.services.remove(&(package.to_owned(), capability.clone())).is_some()
    }
    /// Bind each capability explicitly; missing optional services never block resolution.
    pub fn resolve(&self, capability: &Capability, bindings: &HashMap<Capability, String>) -> Result<Vec<Service>, ResolveError> {
        fn visit(registry: &Registry, capability: &Capability, bindings: &HashMap<Capability, String>, visiting: &mut HashSet<Capability>, done: &mut HashSet<Capability>, result: &mut Vec<Service>) -> Result<(), ResolveError> {
            if done.contains(capability) { return Ok(()); }
            if !visiting.insert(capability.clone()) { return Err(ResolveError::Cycle(capability.clone())); }
            let package = bindings.get(capability).ok_or_else(|| ResolveError::Missing(capability.clone()))?;
            let service = registry.services.get(&(package.clone(), capability.clone())).ok_or_else(|| ResolveError::Missing(capability.clone()))?;
            for dependency in &service.required { visit(registry, dependency, bindings, visiting, done, result)?; }
            visiting.remove(capability);
            done.insert(capability.clone());
            result.push(service.clone());
            Ok(())
        }
        let mut result = Vec::new();
        visit(self, capability, bindings, &mut HashSet::new(), &mut HashSet::new(), &mut result)?;
        Ok(result)
    }
}

/// Trusted built-in declaration. Interface and package versions have different meanings.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlbumBinding { pub package: String, pub package_version: String, pub interface_version: u32 }
pub fn album_exporter(package: &str) -> Option<AlbumBinding> {
    let capability = Capability { name: "album.export".into(), version: 1 };
    let mut registry = Registry::default();
    for id in ["画册", "紧凑"] {
        registry.register(Service { package: id.into(), capability: capability.clone(), required: vec![], optional: vec![] }).expect("distinct built-ins");
    }
    let bindings = HashMap::from([(capability.clone(), package.to_owned())]);
    let service = registry.resolve(&capability, &bindings).ok()?.pop()?;
    Some(AlbumBinding { package: service.package, package_version: "1.0.0".into(), interface_version: service.capability.version })
}

// The candidate is a statically compiled test build of the same package and API.
#[cfg(test)]
pub(crate) const CANDIDATE:&str="1.1.0";
impl AlbumBinding {
    pub(crate) fn supported(&self)->bool {
        #[cfg(test)]
        if self.package=="画册" && self.package_version==CANDIDATE && self.interface_version==1 {return true;}
        album_exporter(&self.package).as_ref()==Some(self)
    }
    // A new privilege is scoped to this build and the original task, device and source.
    pub(crate) fn extra_scope(&self,_source:&crate::policy::Scope)->Option<crate::policy::Scope> {
        #[cfg(test)]
        if self.package_version==CANDIDATE {
            return Some(crate::policy::Scope {
                action:format!("network.{}@{}",self.package,self.package_version),
                .._source.clone()
            });
        }
        None
    }
}

/// Trusted manifest and runtime observations; querying these never starts a service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location { Local, Remote(String) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Availability { Disabled, Incompatible, Remote, Available }
#[derive(Clone, Debug)]
pub struct Declaration {
    pub service: Service,
    pub package_version: String,
    pub source: String,
    pub location: Location,
    pub enabled: bool,
    pub compatible: bool,
}
#[derive(Clone, Debug)]
pub struct ServiceStatus {
    pub declaration: Declaration,
    pub selected: bool,
    /// None means no trusted observation; Some(false) means observed not locally effective.
    pub effective: Option<bool>,
    pub availability: Availability,
}
pub fn inspect(declarations:&[Declaration],selected:&HashMap<Capability,String>,effective:&HashMap<Capability,String>)->Vec<ServiceStatus> {
    declarations.iter().map(|d| {
        let availability=if !d.compatible {Availability::Incompatible} else if !d.enabled {Availability::Disabled}
            else if matches!(d.location,Location::Remote(_)) {Availability::Remote} else {Availability::Available};
        ServiceStatus {declaration:d.clone(),selected:selected.get(&d.service.capability)==Some(&d.service.package),
            effective:effective.get(&d.service.capability).map(|observed|availability==Availability::Available && observed==&d.service.package),availability}
    }).collect()
}
/// Metadata for the two actual built-in renderers, without running them.
pub fn built_in_album_declarations()->Vec<Declaration> {
    ["画册","紧凑"].into_iter().map(|name| {
        let binding=album_exporter(name).expect("built-in declaration");
        Declaration {service:Service{package:binding.package,capability:Capability{name:"album.export".into(),version:binding.interface_version},required:vec![],optional:vec![]},
            package_version:binding.package_version,source:"built-in".into(),location:Location::Local,enabled:true,compatible:true}
    }).collect()
}

/// A process-local guard for calls and listener delivery by an activated built-in.
/// The host owns serialization and supplies the current trusted policy on every call.
pub struct AlbumRuntime { instance:u64, generation:u64, active:Option<AlbumBinding>, listeners:HashSet<u64> }
pub struct AlbumTicket { instance:u64, generation:u64, binding:AlbumBinding, scope:crate::policy::Scope, permit:crate::policy::Permit, extra:Option<(crate::policy::Scope,crate::policy::Permit)> }
pub struct RuntimeAccess<'a> { pub runtime:&'a AlbumRuntime, pub ticket:&'a AlbumTicket }
impl RuntimeAccess<'_> {
    pub(crate) fn stamp(&self)->(u64,u64) {(self.ticket.instance,self.ticket.generation)}
    pub(crate) fn permits(&self,policy:&crate::policy::Policy,task:&crate::task::AlbumTask,binding:Option<&AlbumBinding>)->bool {
        let scope=&self.ticket.scope;let state=task.snapshot();
        self.runtime.current(self.ticket,policy) && scope.action=="album.read" && scope.user==state.owner_id && scope.device==state.executing_device && scope.task==state.task_id &&
            task.plan().is_some_and(|plan|plan.scope_matches(scope)) && binding.map_or(true,|b|b==&self.ticket.binding)
    }
    pub(crate) fn permits_recovery(&self,policy:&crate::policy::Policy,task:&crate::task::AlbumTask)->bool {
        let scope=&self.ticket.scope;let state=task.snapshot();
        self.runtime.current(self.ticket,policy) && scope.page=="album" && scope.action=="export.reconcile" &&
            scope.user==state.owner_id && scope.device==state.executing_device && scope.task==state.task_id && scope.resource==task.resource()
    }
}
impl AlbumRuntime {
    pub fn new()->Option<Self> {
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let instance=NEXT.try_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|n|n.checked_add(1)).ok()?;
        Some(Self{instance,generation:0,active:None,listeners:HashSet::new()})
    }
    /// Only compiled-in providers may be activated; no activation grants rights.
    pub fn activate(&mut self,package:&str,policy:&crate::policy::Policy,scope:&crate::policy::Scope)->Option<AlbumTicket> {
        self.activate_binding(album_exporter(package)?,policy,scope)
    }
    /// Recovery checks an independently granted private-result scope, never source files.
    pub fn activate_recovery(&mut self,package:&str,policy:&crate::policy::Policy,scope:&crate::policy::Scope)->Option<AlbumTicket> {
        if scope.action!="export.reconcile" || scope.resource!="private-album" {return None;}
        self.activate_scoped(album_exporter(package)?,policy,scope)
    }
    pub(crate) fn activate_binding(&mut self,binding:AlbumBinding,policy:&crate::policy::Policy,scope:&crate::policy::Scope)->Option<AlbumTicket> {
        if scope.action!="album.read" {return None;}
        self.activate_scoped(binding,policy,scope)
    }
    fn activate_scoped(&mut self,binding:AlbumBinding,policy:&crate::policy::Policy,scope:&crate::policy::Scope)->Option<AlbumTicket> {
        if scope.page!="album" || [&scope.user,&scope.device,&scope.task,&scope.resource].iter().any(|s|s.is_empty()) || !binding.supported() {return None;}
        let permit=policy.authorize(scope)?;
        let extra=match binding.extra_scope(scope) {
            Some(required)=>{
                let consent=policy.authorize(&required)?;
                Some((required,consent))
            },
            None=>None,
        };
        let generation=self.generation.checked_add(1)?;self.generation=generation;self.active=Some(binding.clone());self.listeners.clear();
        Some(AlbumTicket{instance:self.instance,generation,binding,scope:scope.clone(),permit,extra})
    }
    pub fn disable(&mut self) {self.active=None;self.listeners.clear();}
    /// The same guard applies to an event/listener callback before its effects.
    pub fn current(&self,ticket:&AlbumTicket,policy:&crate::policy::Policy)->bool {
        self.instance==ticket.instance && self.generation==ticket.generation && self.active.as_ref()==Some(&ticket.binding) && policy.current(&ticket.permit,&ticket.scope) &&
            ticket.extra.as_ref().map_or(true,|(scope,permit)|policy.current(permit,scope))
    }
    pub(crate) fn current_scope(&self,ticket:&AlbumTicket,policy:&crate::policy::Policy,scope:&crate::policy::Scope)->bool {
        &ticket.scope==scope && self.current(ticket,policy)
    }
    pub fn effective<'a>(&'a self,ticket:&AlbumTicket,policy:&crate::policy::Policy)->Option<&'a AlbumBinding> {
        self.current(ticket,policy).then_some(self.active.as_ref()).flatten()
    }
    pub fn listen(&mut self,ticket:&AlbumTicket,policy:&crate::policy::Policy,id:u64)->bool {
        ticket.scope.action=="album.read" && self.current(ticket,policy) && self.listeners.insert(id)
    }
    pub fn dispatch(&self,ticket:&AlbumTicket,policy:&crate::policy::Policy,id:u64,callback:impl FnOnce())->bool {
        if ticket.scope.action!="album.read" || !self.current(ticket,policy) || !self.listeners.contains(&id) {return false;} callback();true
    }
    pub fn render(&self,ticket:&AlbumTicket,policy:&crate::policy::Policy,photos:&[&[u8]],cover:usize)->Result<Vec<u8>,crate::render::RenderError> {
        if ticket.scope.action!="album.read" || !self.current(ticket,policy) {return Err(crate::render::RenderError::NotAuthorized);}
        crate::render::render_album(photos,cover,&ticket.binding)
    }
}
/// Trusted manifest comparison only. Denial never changes the active provider.
pub fn upgrade_permissions_allowed(current:&[String],requested:&[String],approved:&[String])->bool {
    requested.iter().all(|p|!p.is_empty() && (current.contains(p) || approved.contains(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cap(name: &str) -> Capability { Capability { name: name.into(), version: 1 } }
    fn service(package: &str, name: &str, required: Vec<Capability>) -> Service {
        Service { package: package.into(), capability: cap(name), required, optional: vec![cap("optional")] }
    }
    #[test]
    fn real_album_implementations_require_the_supported_interface() {
        for name in ["画册", "紧凑"] {
            let binding=album_exporter(name).unwrap();
            assert_eq!(binding.package, name);
            assert_eq!(binding.interface_version, 1);
            assert_eq!(binding.package_version, "1.0.0");
        }
        assert!(album_exporter("停用").is_none());
    }
    #[test]
    fn explicit_binding_missing_cycle_and_removal() {
        let mut registry = Registry::default();
        let a = service("bundle", "agent", vec![cap("export")]);
        registry.register(a.clone()).unwrap();
        assert_eq!(registry.register(a), Err(ResolveError::Duplicate));
        let mut bindings = HashMap::from([(cap("agent"), "bundle".into()), (cap("export"), "bundle".into())]);
        assert_eq!(registry.resolve(&cap("agent"), &bindings).unwrap_err(), ResolveError::Missing(cap("export")));
        registry.register(service("bundle", "export", vec![cap("agent")])).unwrap();
        assert_eq!(registry.resolve(&cap("agent"), &bindings).unwrap_err(), ResolveError::Cycle(cap("agent")));
        assert!(registry.unregister("bundle", &cap("export")));
        registry.register(service("bundle", "export", vec![])).unwrap();
        assert_eq!(registry.resolve(&cap("agent"), &bindings).unwrap().len(), 2);
        bindings.insert(cap("export"), "other".into());
        assert_eq!(registry.resolve(&cap("agent"), &bindings).unwrap_err(), ResolveError::Missing(cap("export")));
    }
    #[test]
    fn inventory_does_not_treat_choice_or_remote_as_running() {
        let mut items=built_in_album_declarations();let cap=items[0].service.capability.clone();
        items[1].enabled=false;
        let mut remote=items[0].clone();remote.service.package="remote-only".into();remote.location=Location::Remote("mac".into());items.push(remote);
        let mut incompatible=items[0].clone();incompatible.service.package="unsupported".into();incompatible.compatible=false;items.push(incompatible);
        let selected=HashMap::from([(cap.clone(),"画册".into())]);let none=HashMap::new();
        let status=inspect(&items,&selected,&none);
        assert!(status[0].selected);assert_eq!(status[0].effective,None);assert_eq!(status[1].availability,Availability::Disabled);
        assert_eq!(status[2].availability,Availability::Remote);assert_eq!(status[3].availability,Availability::Incompatible);
        let effective=HashMap::from([(cap.clone(),String::new())]);assert_eq!(inspect(&items,&selected,&effective)[0].effective,Some(false));
        let effective=HashMap::from([(cap.clone(),"画册".into())]);assert_eq!(inspect(&items,&selected,&effective)[0].effective,Some(true));assert_eq!(inspect(&items,&selected,&effective)[1].effective,Some(false));
        let effective=HashMap::from([(cap,"remote-only".into())]);assert_eq!(inspect(&items,&selected,&effective)[2].effective,Some(false));
    }
    #[test]
    fn guarded_provider_and_listener_cannot_survive_disable_or_restart() {
        use crate::policy::{Policy,Scope};
        let scope=Scope{user:"u".into(),device:"d".into(),page:"album".into(),action:"album.read".into(),task:"t".into(),resource:"synthetic".into()};
        let mut policy=Policy::default();policy.grant(scope.clone());let mut runtime=AlbumRuntime::new().unwrap();
        let old=runtime.activate("画册",&policy,&scope).unwrap();let photo=b"\x89PNG\r\n\x1a\nfixture";
        let mut events=0;assert!(runtime.listen(&old,&policy,1));assert!(!runtime.listen(&old,&policy,1));
        assert!(runtime.dispatch(&old,&policy,1,||events+=1));
        assert!(String::from_utf8(runtime.render(&old,&policy,&[photo],1).unwrap()).unwrap().contains("<figcaption>"));
        assert!(runtime.activate("missing",&policy,&scope).is_none());assert!(runtime.effective(&old,&policy).is_some());
        assert!(!upgrade_permissions_allowed(&["album.read".into()],&["album.read".into(),"network".into()],&[]));
        assert!(runtime.current(&old,&policy));runtime.disable();assert!(!runtime.current(&old,&policy));
        assert!(!runtime.dispatch(&old,&policy,1,||events+=1));assert_eq!(events,1);assert!(runtime.listeners.is_empty());
        assert!(runtime.render(&old,&policy,&[photo],1).is_err());
        let next=runtime.activate("紧凑",&policy,&scope).unwrap();assert!(!runtime.current(&old,&policy));
        assert!(!runtime.dispatch(&next,&policy,1,||events+=1));assert!(runtime.listen(&next,&policy,1));
        assert!(!runtime.dispatch(&old,&policy,1,||events+=1));assert_eq!(events,1);
        assert!(String::from_utf8(runtime.render(&next,&policy,&[photo],1).unwrap()).unwrap().contains("<small>"));
        policy.revoke(&scope);assert!(!runtime.current(&next,&policy));policy.grant(scope.clone());assert!(!runtime.current(&next,&policy));
        let mut restarted=AlbumRuntime::new().unwrap();assert!(!restarted.current(&next,&policy));
        assert!(restarted.activate("missing",&policy,&scope).is_none());assert!(restarted.active.is_none());
    }
    #[test]
    fn dependency_recovery_is_idempotent_and_cycle_is_local() {
        let mut registry=Registry::default();
        let mut bindings=HashMap::new();
        for (package,name,required) in [("a","agent",vec![cap("export")]),("x","cycle-x",vec![cap("cycle-y")]),("y","cycle-y",vec![cap("cycle-x")]),("ok","independent",vec![])] {
            registry.register(service(package,name,required)).unwrap();bindings.insert(cap(name),package.into());
        }
        bindings.insert(cap("export"),"album".into());
        assert_eq!(registry.resolve(&cap("agent"),&bindings).unwrap_err(),ResolveError::Missing(cap("export")));
        registry.register(service("album","export",vec![])).unwrap();
        assert_eq!(registry.register(service("album","export",vec![])),Err(ResolveError::Duplicate));
        assert_eq!(registry.resolve(&cap("agent"),&bindings).unwrap().len(),2);
        assert_eq!(registry.resolve(&cap("cycle-x"),&bindings).unwrap_err(),ResolveError::Cycle(cap("cycle-x")));
        assert_eq!(registry.resolve(&cap("independent"),&bindings).unwrap().len(),1);
        assert_eq!(registry.resolve(&cap("agent"),&bindings).unwrap().len(),2);
    }
    #[test]
    fn restart_does_not_redispatch_unknown_or_change_saved_choice() {
        use crate::handoff::{Lease,Error};
        let saved_choice="画册".to_string();let mut task=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();
        let token=task.token();task.submit(&token,"op".into(),"a".repeat(43)).unwrap();
        let saved=serde_json::to_vec(&(saved_choice,&task)).unwrap();let _failed=AlbumRuntime::new().unwrap();
        let (saved_choice,mut restored):(String,Lease)=serde_json::from_slice(&saved).unwrap();
        assert_eq!(restored.submit(&restored.token(),"op".into(),"a".repeat(43)),Err(Error::Pending));
        assert_eq!(saved_choice,"画册");assert!(matches!(restored.write(),crate::handoff::Write::Submitted{..}));
        assert!(AlbumRuntime::new().unwrap().active.is_none());
    }
    #[test]
    fn injected_repeated_initialization_failure_isolates_one_builtin() {
        use crate::handoff::{Error,Lease};use crate::policy::{Policy,Scope};
        let read=Scope{user:"u".into(),device:"d".into(),page:"album".into(),action:"album.read".into(),task:"task".into(),resource:"source".into()};
        let mut policy=Policy::default();policy.grant(read.clone());
        let mut failed=AlbumRuntime::new().unwrap();let failed_ticket=failed.activate("画册",&policy,&read).unwrap();
        let mut healthy=AlbumRuntime::new().unwrap();let healthy_ticket=healthy.activate("紧凑",&policy,&read).unwrap();
        let mut pending=Lease::new("task".into(),"original-first".into(),"round-robin".into()).unwrap();let token=pending.token();
        pending.submit(&token,"op".into(),"a".repeat(43)).unwrap();let saved=serde_json::to_vec(&("画册",&pending)).unwrap();
        assert_eq!(failed.render(&failed_ticket,&policy,&[b"bad"],1),Err(crate::render::RenderError::InvalidPhoto));
        failed.disable();let mut failures=0;
        for _ in 0..2 {
            // The fixture injects initialization failure before activation.
            let start:Result<(),()>=Err(());if start.is_err(){failures+=1;failed.disable();}
            assert!(!failed.current(&failed_ticket,&policy));
            assert_eq!(failed.render(&failed_ticket,&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1),Err(crate::render::RenderError::NotAuthorized));
            let bytes=healthy.render(&healthy_ticket,&policy,&[b"\x89PNG\r\n\x1a\nfixture"],1).unwrap();
            assert!(std::str::from_utf8(&bytes).unwrap().contains("<small>"));
        }
        assert_eq!(failures,2);let (choice,mut restored):(String,Lease)=serde_json::from_slice(&saved).unwrap();
        assert_eq!(choice,"画册");assert_eq!(restored.submit(&restored.token(),"op".into(),"a".repeat(43)),Err(Error::Pending));
        assert!(matches!(restored.write(),crate::handoff::Write::Submitted{..}));
    }
}
