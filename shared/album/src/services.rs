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
}
