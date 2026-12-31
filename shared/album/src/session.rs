//! Native host contract. Implementations are trusted platform code, never page input.
use crate::policy::Scope;

/// All fields must come from the unlocked session, system grant and independent
/// rollback-resistant state, respectively; none is a credential by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub scope: Scope,
    pub session_id: String,
    pub grant_id: String,
    pub grant_source: String,
    /// A trusted, non-reused grant epoch, advanced on revocation and re-grant.
    pub grant_generation: u64,
    pub expires_at: u64,
    pub now: u64,
    pub checkpoint_version: u64,
    pub trusted_version: u64,
}

/// Must re-read active session, consent, expiry and independent version on each call.
/// Missing, revoked, inaccessible or unverifiable evidence returns None.
pub trait Authority {
    fn current(&mut self, scope: &Scope) -> Option<Evidence>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Denied { Unavailable, Scope, Expired, Stale }

/// Opaque freshness binding, not a write permit. Keep under the task lock.
pub struct Session { evidence: Evidence }
impl Session {
    #[cfg(any(test,feature="experimental-native-vault"))]
    pub(crate) fn same_login(&self,other:&Self)->bool {
        self.evidence.session_id==other.evidence.session_id && self.evidence.scope.user==other.evidence.scope.user && self.evidence.scope.device==other.evidence.scope.device
    }
    pub fn bind(authority: &mut impl Authority, scope: &Scope) -> Result<Self, Denied> {
        let evidence = authority.current(scope).ok_or(Denied::Unavailable)?;
        Self::validate(&evidence, scope)?;
        Ok(Self { evidence })
    }
    pub fn recheck(&self, authority: &mut impl Authority, scope: &Scope) -> Result<(), Denied> {
        let current = authority.current(scope).ok_or(Denied::Unavailable)?;
        Self::validate(&current, scope)?;
        if current.scope != self.evidence.scope || current.session_id != self.evidence.session_id ||
            current.grant_id != self.evidence.grant_id || current.grant_source != self.evidence.grant_source ||
            current.grant_generation != self.evidence.grant_generation ||
            current.expires_at != self.evidence.expires_at || current.trusted_version != self.evidence.trusted_version {
            return Err(Denied::Stale);
        }
        Ok(())
    }
    fn validate(e: &Evidence, scope: &Scope) -> Result<(), Denied> {
        if &e.scope != scope || [&scope.user,&scope.device,&scope.page,&scope.action,&scope.task,&scope.resource].iter().any(|v|v.is_empty()) { return Err(Denied::Scope); }
        if e.session_id.is_empty() || e.grant_id.is_empty() || e.grant_source.is_empty() || e.grant_generation == 0 || e.now == 0 || e.expires_at <= e.now { return Err(Denied::Expired); }
        if e.checkpoint_version == 0 || e.trusted_version == 0 || e.checkpoint_version != e.trusted_version { return Err(Denied::Stale); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestAuthority(Option<Evidence>);
    impl Authority for TestAuthority { fn current(&mut self, _: &Scope)->Option<Evidence> { self.0.clone() } }
    #[test]
    fn rejects_revocation_expiry_and_old_checkpoint() {
        let scope=Scope {user:"u".into(),device:"d".into(),page:"album".into(),action:"export.write".into(),task:"t".into(),resource:"private-album".into()};
        let evidence=Evidence {scope:scope.clone(),session_id:"s".into(),grant_id:"g".into(),grant_source:"test".into(),grant_generation:1,expires_at:20,now:10,checkpoint_version:2,trusted_version:2};
        let mut auth=TestAuthority(Some(evidence.clone()));
        let session=Session::bind(&mut auth,&scope).unwrap();
        assert_eq!(session.recheck(&mut auth,&scope),Ok(()));
        auth.0=None; assert_eq!(session.recheck(&mut auth,&scope),Err(Denied::Unavailable));
        auth.0=Some(Evidence {grant_generation:2,..evidence.clone()}); assert_eq!(session.recheck(&mut auth,&scope),Err(Denied::Stale));
        auth.0=Some(Evidence {now:20,..evidence.clone()}); assert_eq!(session.recheck(&mut auth,&scope),Err(Denied::Expired));
        auth.0=Some(Evidence {checkpoint_version:1,..evidence}); assert_eq!(session.recheck(&mut auth,&scope),Err(Denied::Stale));
    }
}
