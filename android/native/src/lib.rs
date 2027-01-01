pub mod shell;

use nsh_core::prelude::*;

use crate::shell::{ShellSnapshot, ShellState};

/// The Pawko Android shell state exposed to NSH.
#[module]
pub struct Shell;

#[module]
impl Shell {
    /// The shell snapshot Rust owns.
    pub fn snapshot(_cx: &mut ModuleCx) -> Signal<ShellSnapshot> {
        global::<ShellSnapshot>()
    }

    /// Applies a shell action and publishes the new snapshot.
    pub fn dispatch(action: String, _cx: &mut ModuleCx) -> Result<(), String> {
        let state = global::<ShellState>();
        let mut next = state.get_untracked();
        next.apply(&action)?;
        let snapshot = next.snapshot();
        state.set(next);
        global::<ShellSnapshot>().set(snapshot);
        Ok(())
    }
}

#[native_module("pawko/android")]
fn native(registry: &mut Registry) {
    registry.module::<Shell>();
}
