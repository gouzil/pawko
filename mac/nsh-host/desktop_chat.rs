//! Main-thread editor bridge. Only the isolated app can provision a session and vault.
use std::ffi::c_char;

#[cfg(not(feature = "desktop-view-test"))]
pub fn invalidate() {}

#[cfg(not(feature = "desktop-view-test"))]
#[no_mangle]
pub extern "C" fn pawko_desktop_chat(
    _: *const c_char,
    _: u64,
    _: *const c_char,
    _: *mut u8,
    _: usize,
) -> usize {
    // No trusted platform login, key custody or independent publication anchor yet.
    0
}

#[cfg(feature = "desktop-view-test")]
#[path = "desktop_chat_fixture.rs"]
mod fixture;

#[cfg(feature = "desktop-view-test")]
pub use fixture::invalidate;
#[cfg(feature = "desktop-view-test")]
pub(crate) use fixture::{interview_read, InterviewWorker, INTERVIEW_TASK};
