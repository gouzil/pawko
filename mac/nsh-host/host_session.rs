//! Test build only. A revocable mock unlock session shared by the task
//! projection, conversation, interview and album host paths.
//!
//! It stands in for the platform authentication service that production does
//! not have yet: nothing here authenticates a real person and the module is
//! compiled only with the `desktop-view-test` feature. Production keeps the
//! native source locked and exports no symbol from this file.
use pawko_album::{
    policy::Scope,
    session::Evidence,
    task_view::Access,
};
use std::sync::{Mutex, OnceLock};

/// Inactive means the legacy isolated fixture selectors are in use and this
/// gate is not consulted; the evidence driver activates it explicitly.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Inactive,
    Unlocked,
    Locked,
    Revoked,
    Expired,
    StorageUnavailable,
    OtherUser,
}

const TASK_USER: &str = "fixture-user";
const TASK_DEVICE: &str = "fixture-device";
const CHAT_USER: &str = "synthetic-chat-user";
const CHAT_DEVICE: &str = "isolated-mac";
const SOURCE: &str = "mock-auth-host";
const NOW: u64 = 10;
const EXPIRES: u64 = 20;
const EXPIRED_AT: u64 = 1;

struct State {
    mode: Mode,
    generation: u64,
    user: String,
    device: String,
}

impl State {
    fn new() -> Self {
        // `PAWKO_HOST_SESSION` activates the mock unlock session at launch in
        // the locked state, so a fresh process starts fail-closed until the
        // evidence driver explicitly unlocks it.
        let mut mode = match std::env::var("PAWKO_HOST_SESSION") {
            Ok(value) if !value.is_empty() => Mode::Locked,
            _ => Mode::Inactive,
        };
        let mut generation = 1;
        // A worker child spawned by the unlocked host inherits the host's
        // unlocked session generation through a one-way token. Without the
        // token a fresh process stays locked, so a directly launched helper
        // cannot open the session on its own.
        if mode != Mode::Inactive {
            if let Ok(value) = std::env::var("PAWKO_HOST_SESSION_INHERIT") {
                if let Ok(inherited) = value.parse::<u64>() {
                    if inherited > 0 {
                        mode = Mode::Unlocked;
                        generation = inherited;
                    }
                }
            }
        }
        Self {
            mode,
            generation,
            user: TASK_USER.into(),
            device: TASK_DEVICE.into(),
        }
    }
}

static SESSION: OnceLock<Mutex<State>> = OnceLock::new();
fn session() -> &'static Mutex<State> {
    SESSION.get_or_init(|| Mutex::new(State::new()))
}

/// Fail closed if the session lock is poisoned.
fn read_state<R>(f: impl FnOnce(&State) -> R, locked: R) -> R {
    match session().lock() {
        Ok(state) => f(&state),
        Err(_) => locked,
    }
}

fn update<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    session().lock().ok().map(|mut state| f(&mut state))
}

/// The evidence driver has explicitly activated the mock unlock session.
pub fn active() -> bool {
    read_state(|state| state.mode != Mode::Inactive, true)
}

/// The mock session is currently unlocked and every dependent path may read.
pub fn unlocked() -> bool {
    read_state(|state| state.mode == Mode::Unlocked, false)
}

/// Generation of the currently unlocked session, if any. Used only to hand
/// the unlocked session to a worker child the host itself spawned.
pub fn generation() -> Option<u64> {
    read_state(
        |state| (state.mode == Mode::Unlocked).then_some(state.generation),
        None,
    )
}

fn access(state: &State) -> Result<(), Access> {
    match state.mode {
        Mode::Inactive | Mode::Unlocked => Ok(()),
        Mode::Locked => Err(Access::Locked),
        Mode::Revoked | Mode::OtherUser | Mode::Expired => Err(Access::Denied),
        Mode::StorageUnavailable => Err(Access::Unavailable),
    }
}

/// Gate for discovery and metadata-index access in the task projection.
pub fn gate_discover() -> Result<(), Access> {
    read_state(access, Err(Access::Unavailable))
}

/// Evidence for a task-view scope bound to the current authenticated checkpoint.
/// Locked, revoked, expired, other-user and unavailable storage all refuse.
pub fn evidence(scope: &Scope, checkpoint_version: u64) -> Result<Evidence, Access> {
    let state = session().lock().map_err(|_| Access::Unavailable)?;
    access(&state)?;
    if scope.user != state.user || scope.device != state.device {
        return Err(Access::Denied);
    }
    let expires_at = if state.mode == Mode::Expired {
        EXPIRED_AT
    } else {
        EXPIRES
    };
    Ok(Evidence {
        scope: scope.clone(),
        session_id: format!("host-session-{}", state.generation),
        grant_id: format!("host-grant-{}", state.generation),
        grant_source: SOURCE.into(),
        grant_generation: state.generation,
        expires_at,
        now: NOW,
        checkpoint_version,
        trusted_version: checkpoint_version,
    })
}

/// Authority::current for the conversation and interview scopes. Returns None
/// whenever the session is not unlocked, and an expired evidence record in
/// Expired mode so Session::validate reports expiry rather than absence.
pub fn chat_evidence(scope: &Scope) -> Option<Evidence> {
    let state = session().lock().ok()?;
    match state.mode {
        Mode::Inactive | Mode::Locked | Mode::Revoked | Mode::StorageUnavailable | Mode::OtherUser => {
            None
        }
        Mode::Unlocked | Mode::Expired => {
            if scope.user != CHAT_USER || scope.device != CHAT_DEVICE {
                return None;
            }
            Some(Evidence {
                scope: scope.clone(),
                session_id: format!("host-session-{}", state.generation),
                grant_id: format!("host-grant-{}", state.generation),
                grant_source: SOURCE.into(),
                grant_generation: state.generation,
                expires_at: if state.mode == Mode::Expired {
                    EXPIRED_AT
                } else {
                    EXPIRES
                },
                now: NOW,
                checkpoint_version: 1,
                trusted_version: 1,
            })
        }
    }
}

/// Drop every live binding that depends on the revoked generation: the active
/// chat, pending approvals and reviews, and the open album task.
fn invalidate_dependents() {
    crate::desktop_chat::invalidate();
    crate::desktop_view::fixture::invalidate_session();
}

/// Lock the session (screen lock / sessionDidResignActive). A later unlock
/// advances the generation so old callbacks and evidence stay stale.
pub fn invalidate() {
    let changed = update(|state| {
        if state.mode == Mode::Inactive {
            return false;
        }
        state.mode = Mode::Locked;
        state.generation = state.generation.saturating_add(1);
        true
    });
    if changed == Some(true) {
        invalidate_dependents();
    }
}

fn unlock(state: &mut State) {
    state.mode = Mode::Unlocked;
    state.generation = state.generation.saturating_add(1);
    state.user = TASK_USER.into();
    state.device = TASK_DEVICE.into();
}

/// Test/evidence control surface for the mock unlock session.
/// 0 activate-locked, 1 unlock, 2 lock, 3 revoke, 4 expire,
/// 5 storage-unavailable, 6 storage-available, 7 other-user,
/// 8 user-back, 9 deactivate.
pub fn control(op: u32) -> bool {
    let changed = update(|state| match op {
        0 => {
            state.mode = Mode::Locked;
            state.generation = state.generation.saturating_add(1);
            state.user = TASK_USER.into();
            state.device = TASK_DEVICE.into();
            true
        }
        1 | 6 | 8 => {
            unlock(state);
            false
        }
        2 => {
            state.mode = Mode::Locked;
            state.generation = state.generation.saturating_add(1);
            true
        }
        3 => {
            state.mode = Mode::Revoked;
            state.generation = state.generation.saturating_add(1);
            true
        }
        4 => {
            state.mode = Mode::Expired;
            state.generation = state.generation.saturating_add(1);
            true
        }
        5 => {
            state.mode = Mode::StorageUnavailable;
            state.generation = state.generation.saturating_add(1);
            true
        }
        7 => {
            state.mode = Mode::OtherUser;
            state.generation = state.generation.saturating_add(1);
            state.user = "other-fixture-user".into();
            true
        }
        9 => {
            state.mode = Mode::Inactive;
            state.generation = state.generation.saturating_add(1);
            state.user = TASK_USER.into();
            state.device = TASK_DEVICE.into();
            true
        }
        _ => return false,
    });
    if changed == Some(true) {
        invalidate_dependents();
    }
    changed.is_some()
}

/// Synchronous test control copied from the shell's `test-host-session` hook.
/// Only compiled into the isolated test static library.
#[no_mangle]
pub extern "C" fn pawko_desktop_session_control(op: u32) -> bool {
    control(op)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pawko_album::session::{Authority, Session};

    fn task_scope() -> Scope {
        Scope {
            user: TASK_USER.into(),
            device: TASK_DEVICE.into(),
            page: "task".into(),
            action: "task.read".into(),
            task: "task".into(),
            resource: "resource".into(),
        }
    }

    fn chat_scope() -> Scope {
        Scope {
            user: CHAT_USER.into(),
            device: CHAT_DEVICE.into(),
            page: "conversation".into(),
            action: "conversation.read".into(),
            task: "main".into(),
            resource: "isolated-chat-main".into(),
        }
    }

    /// Authority that re-reads the mock unlock session on every call, as the
    /// host's task-view and conversation authorities do.
    struct HostAuthority(Scope, u64);
    impl Authority for HostAuthority {
        fn current(&mut self, _: &Scope) -> Option<Evidence> {
            evidence(&self.0, self.1).ok()
        }
    }

    #[test]
    fn session_gate_refuses_lock_revoke_expire_and_storage_loss() {
        // A single-threaded unit test: restore the inactive default afterwards.
        assert!(control(9));
        assert!(!active());
        assert!(control(1));
        assert!(active() && unlocked());
        let scope = task_scope();
        let first = evidence(&scope, 3).unwrap();
        let mut authority = HostAuthority(scope.clone(), 3);
        let bound = Session::bind(&mut authority, &scope).unwrap();
        assert_eq!(bound.recheck(&mut authority, &scope), Ok(()));
        for (op, expected) in [
            (2, Access::Locked),
            (3, Access::Denied),
            (4, Access::Denied),
            (5, Access::Unavailable),
            (7, Access::Denied),
        ] {
            assert!(control(op));
            assert!(!unlocked());
            assert_eq!(evidence(&scope, 3).unwrap_err(), expected);
            assert!(bound.recheck(&mut authority, &scope).is_err());
            match chat_evidence(&chat_scope()) {
                None => assert_ne!(op, 4, "expired chat evidence is reported as expired"),
                Some(expired) => {
                    assert_eq!(op, 4, "chat authority must be absent unless expired");
                    assert!(expired.expires_at <= expired.now, "expired grant");
                }
            }
            // Unlocking advances the generation, so the old binding stays stale.
            assert!(control(1));
            let fresh = evidence(&scope, 3).unwrap();
            assert_ne!(fresh.grant_generation, first.grant_generation);
            assert_ne!(fresh.session_id, first.session_id);
            assert_eq!(
                bound.recheck(&mut authority, &scope),
                Err(pawko_album::session::Denied::Stale)
            );
        }
        assert!(control(9));
    }
}
