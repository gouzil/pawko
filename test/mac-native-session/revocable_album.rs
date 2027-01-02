// Minimal `pawko_album` crate surface for the standalone revocable-session
// contract test: the real shared/album policy and session modules plus the
// Access enum from task_view.rs. Compiled with plain rustc, no cargo.
#[path = "policy.rs"]
pub mod policy;
#[path = "session.rs"]
pub mod session;

pub mod task_view {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Access {
        Locked,
        Denied,
        Unavailable,
    }
}
