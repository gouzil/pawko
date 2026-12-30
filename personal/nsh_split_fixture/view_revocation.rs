//! Trusted NSH host adapter for a visible signed split page.
use nsh_engine::HostChannel;
use pawko_personal_shared::exclusive::PackageRevocation;

/// Use the verified package identity and the channel retained at startup.
/// The host has already blocked callbacks. Release its lock before replacing
/// the guest so a callback waiting on that lock cannot block guest teardown.
pub fn stop_revoked_split_view(
    accepted: &PackageRevocation,
    identity: &str,
    channel: &HostChannel,
    show_stopped: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if accepted.stops(identity) {
        channel.remove_handler("pawko.split.open");
        channel.remove_handler("pawko.split.update");
        show_stopped()?;
    }
    Ok(())
}
