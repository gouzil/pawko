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
    /// Runtime observations are supplied by the trusted host, not inferred from selection.
    pub effective: bool,
    pub availability: Availability,
}
pub fn inspect(declarations:&[Declaration],selected:&HashMap<Capability,String>,effective:&HashMap<Capability,String>)->Vec<ServiceStatus> {
    declarations.iter().map(|d| {
        let availability=if !d.compatible {Availability::Incompatible} else if !d.enabled {Availability::Disabled}
            else if matches!(d.location,Location::Remote(_)) {Availability::Remote} else {Availability::Available};
        ServiceStatus {declaration:d.clone(),selected:selected.get(&d.service.capability)==Some(&d.service.package),
            effective:availability==Availability::Available && effective.get(&d.service.capability)==Some(&d.service.package),availability}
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
        assert!(status[0].selected && !status[0].effective);assert_eq!(status[1].availability,Availability::Disabled);
        assert_eq!(status[2].availability,Availability::Remote);assert_eq!(status[3].availability,Availability::Incompatible);
        let effective=HashMap::from([(cap,"remote-only".into())]);assert!(!inspect(&items,&selected,&effective)[2].effective);
    }
}
