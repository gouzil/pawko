//! In-process authorization primitive. Hosts must authenticate identities, serialize
//! access and enforce view teardown; this module does not implement those controls.
use std::collections::{HashMap,HashSet};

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
    instance: u64,
}

pub struct Policy {
    grants: HashSet<Scope>,
    generations: HashMap<Scope,u64>,
    instance: u64,
}
impl Default for Policy {
    fn default()->Self {
        static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
        let instance=NEXT.try_update(std::sync::atomic::Ordering::Relaxed,std::sync::atomic::Ordering::Relaxed,|n|n.checked_add(1)).expect("policy instance exhausted");
        Self{grants:HashSet::new(),generations:HashMap::new(),instance}
    }
}

impl Policy {
    /// The caller must establish user consent and system permission before granting.
    pub fn grant(&mut self, scope: Scope) -> bool {
        if [&scope.user, &scope.device, &scope.page, &scope.action, &scope.task, &scope.resource]
            .iter().any(|s| s.is_empty()) { return false; }
        self.grants.insert(scope)
    }

    /// Revocation invalidates permits for this scope, including in-flight confirmations.
    pub fn revoke(&mut self, scope: &Scope) {
        self.grants.remove(scope);
        let generation=self.generations.entry(scope.clone()).or_default();
        *generation=generation.checked_add(1).expect("policy generation exhausted");
    }

    /// Explicit global stop invalidates every currently granted scope.
    pub fn revoke_all(&mut self) {
        for scope in std::mem::take(&mut self.grants) {
            let generation=self.generations.entry(scope).or_default();
            *generation=generation.checked_add(1).expect("policy generation exhausted");
        }
    }

    pub fn authorize(&self, scope: &Scope) -> Option<Permit> {
        self.grants.contains(scope).then(|| Permit { scope: scope.clone(), generation: *self.generations.get(scope).unwrap_or(&0),instance:self.instance })
    }

    /// Recheck immediately before a sensitive commit and before accepting its result.
    pub fn current(&self, permit: &Permit, scope: &Scope) -> bool {
        permit.instance==self.instance && permit.generation==*self.generations.get(scope).unwrap_or(&0) && &permit.scope == scope && self.grants.contains(scope)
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
    #[test]
    fn revoked_scope_does_not_invalidate_unrelated_permit_or_cross_policy() {
        let mut policy=Policy::default();let a=scope();let mut b=a.clone();b.action="other".into();
        policy.grant(a.clone());policy.grant(b.clone());let old=policy.authorize(&a).unwrap();let other=policy.authorize(&b).unwrap();
        policy.revoke(&a);assert!(!policy.current(&old,&a));assert!(policy.current(&other,&b));
        policy.grant(a.clone());assert!(!policy.current(&old,&a));
        let mut replacement=Policy::default();replacement.grant(b.clone());assert!(!replacement.current(&other,&b));
        let fresh=policy.authorize(&a).unwrap();policy.revoke_all();assert!(!policy.current(&fresh,&a));assert!(!policy.current(&other,&b));
        policy.grant(a.clone());policy.grant(b.clone());assert!(!policy.current(&fresh,&a));assert!(!policy.current(&other,&b));
    }
}
