// Appended only to the private PawkoTest copy of the pinned supervisor.
use crate::services::{AlbumBinding, RuntimeAccess, CANDIDATE};

pub fn staged_album() -> AlbumBinding {
    let mut binding = album_exporter("画册").unwrap();
    binding.package_version = CANDIDATE.into();
    binding
}

impl AlbumSupervisor {
    pub fn staged_scope(&self) -> Scope {
        staged_album().extra_scope(&self.scope).unwrap()
    }

    pub fn start_staged(
        &mut self,
        policy: &Policy,
        store: &mut impl IsolationStore,
        init: impl FnOnce(&AlbumBinding) -> InitOutcome,
    ) -> Recovery {
        self.start_binding(policy, staged_album(), store, init)
    }

    pub fn fixture_access(&self) -> Result<RuntimeAccess<'_>, ()> {
        Ok(RuntimeAccess {
            runtime: &self.runtime,
            ticket: self.ticket.as_ref().ok_or(())?,
        })
    }

    pub fn fixture_runtime(&mut self) -> (&mut AlbumRuntime, &mut Option<AlbumTicket>) {
        (&mut self.runtime, &mut self.ticket)
    }
}
