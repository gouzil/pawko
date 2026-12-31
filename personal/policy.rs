//! In-process authorization primitive. Hosts must authenticate identities, serialize
//! access and enforce view teardown; this module does not implement those controls.
use std::collections::HashSet;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Scope {
    pub user: String,
    pub device: String,
    pub page: String,
    pub action: String,
    pub task: String,
    pub resource: String,
}

#[derive(Clone, Debug)]
pub struct Permit {
    scope: Scope,
    generation: u64,
}

#[derive(Default)]
pub struct Policy {
    grants: HashSet<Scope>,
    generation: u64,
}

impl Policy {
    /// The caller must establish user consent and system permission before granting.
    pub fn grant(&mut self, scope: Scope) -> bool {
        if [&scope.user, &scope.device, &scope.page, &scope.action, &scope.task, &scope.resource]
            .iter().any(|s| s.is_empty()) { return false; }
        self.grants.insert(scope)
    }

    /// Revocation invalidates outstanding permits, including in-flight confirmations.
    pub fn revoke(&mut self, scope: &Scope) {
        self.grants.remove(scope);
        self.generation = self.generation.checked_add(1).expect("policy generation exhausted");
    }

    pub fn authorize(&self, scope: &Scope) -> Option<Permit> {
        self.grants.contains(scope).then(|| Permit { scope: scope.clone(), generation: self.generation })
    }

    /// Recheck immediately before a sensitive commit and before accepting its result.
    pub fn current(&self, permit: &Permit, scope: &Scope) -> bool {
        permit.generation == self.generation && &permit.scope == scope && self.grants.contains(scope)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope { user: "alice".into(), device: "mac".into(), page: "album".into(), action: "write".into(), task: "t1".into(), resource: "test-dir".into() }
    }
    #[test]
    fn scope_and_revocation_are_checked_on_every_use() {
        let mut policy = Policy::default();
        let s = scope();
        assert!(policy.authorize(&s).is_none());
        assert!(policy.grant(s.clone()));
        let permit = policy.authorize(&s).unwrap();
        assert!(policy.current(&permit, &s));
        let mut other = s.clone();
        other.user = "bob".into();
        assert!(!policy.current(&permit, &other));
        other = s.clone(); other.resource.clear();
        assert!(!policy.grant(other));
        policy.revoke(&s);
        assert!(!policy.current(&permit, &s));
        assert!(policy.authorize(&s).is_none());
        policy.grant(s.clone());
        assert!(!policy.current(&permit, &s));
    }
}
