//! Experimental rollback-anchor boundary for the isolated P03/P04 fixture.
//!
//! The trait is the trusted-host contract: a real platform adapter must provide an
//! authenticated, monotonically protected compare-and-swap store outside this vault
//! (for example a platform monotonic counter or protected keystore record).
//! `SimulatedFileAnchor` only demonstrates the call sequence and fail-closed checks.
//! It lives in the same user-writable temporary directory as the fixture, so the same
//! OS user can roll it back together with the vault. It is not whole-store rollback
//! protection and must not be used for personal data.

use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write as _};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const LIMIT: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnchorState {
    pub(crate) install: String,
    pub(crate) task: String,
    pub(crate) revision: u64,
    pub(crate) checkpoints: u64,
    pub(crate) exports: u64,
    pub(crate) task_digest: String,
    #[serde(default)]
    pub(crate) handoff: Option<String>,
    // Independent host floor. Legacy review fixtures never enroll a submitted writer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) writer: Option<host::HandoffBinding>,
}

fn valid_digest(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn valid_handoff(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl AnchorState {
    fn valid(&self, install: &str) -> bool {
        self.install == install
            && self.task == ID
            && self.revision > 0
            && self.revision <= 9_007_199_254_740_991
            && self.checkpoints > 0
            && self.exports <= self.checkpoints
            && valid_digest(&self.task_digest)
            && self.handoff.as_deref().map_or(true, valid_handoff)
            && self.writer.as_ref().map_or(true, host::valid_binding)
    }
}

/// Trusted host boundary for independent checkpoint/count rollback evidence.
pub(crate) trait RollbackAnchor {
    fn load(&self) -> io::Result<Option<AnchorState>>;
    /// Compare-and-swap the expected current state. An error is ambiguous and must block.
    fn advance(&self, expected: Option<&AnchorState>, next: &AnchorState) -> io::Result<()>;
}

/// Simulated file anchor for the isolated fixture. Not production anti-rollback.
pub(crate) struct SimulatedFileAnchor {
    install: String,
    path: PathBuf,
}

pub(super) fn base_dir() -> io::Result<PathBuf> {
    // The simulated host injects a private, common root for replicas. The
    // revision-3 probes keep their existing independent TMPDIR records.
    let base = PathBuf::from(
        std::env::var_os("P034_HOST_ROOT")
            .or_else(|| std::env::var_os("TMPDIR"))
            .ok_or_else(invalid)?,
    );
    if !base.is_absolute() {
        return Err(invalid());
    }
    let metadata = fs::symlink_metadata(&base)?;
    if !metadata.is_dir()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o777 != 0o700
    {
        return Err(invalid());
    }
    Ok(base)
}

/// The mock host serializes all executor directories for this installation.
/// Lock a stable sibling: advancing the anchor replaces its inode.
pub(super) fn lock_executor(install: &str) -> io::Result<fs::File> {
    use std::os::fd::AsRawFd;
    let path = base_dir()?.join(format!("pawko-p08-writer-lock-{install}"));
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_CLOEXEC | libc::O_NOFOLLOW)
        .open(path)?;
    validate_file(&lock.metadata()?, 0)?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(lock)
}

fn validate_file(metadata: &fs::Metadata, limit: u64) -> io::Result<()> {
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
        || metadata.len() > limit
    {
        return Err(invalid());
    }
    Ok(())
}

fn open_read(path: &Path) -> io::Result<Option<fs::File>> {
    match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
    {
        Ok(file) => Ok(Some(file)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn sync_dir(path: &Path) -> io::Result<()> {
    fs::File::open(path).and_then(|dir| dir.sync_all())
}

impl SimulatedFileAnchor {
    /// Returns `None` outside the explicit isolated fixture run.
    pub(crate) fn for_vault(v: &NativeVault) -> io::Result<Option<Self>> {
        let Some(install) = v.isolated_run.clone() else {
            return Ok(None);
        };
        let path = base_dir()?.join(format!("pawko-p08-anchor-{}-{install}", v.device));
        Ok(Some(Self { install, path }))
    }

    pub(crate) fn install(&self) -> &str {
        &self.install
    }
}

impl RollbackAnchor for SimulatedFileAnchor {
    fn load(&self) -> io::Result<Option<AnchorState>> {
        let Some(mut file) = open_read(&self.path)? else {
            return Ok(None);
        };
        validate_file(&file.metadata()?, LIMIT as u64)?;
        let mut bytes = Vec::new();
        Read::by_ref(&mut file)
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > LIMIT {
            return Err(invalid());
        }
        let state: AnchorState = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if !state.valid(&self.install) {
            return Err(invalid());
        }
        Ok(Some(state))
    }

    fn advance(&self, expected: Option<&AnchorState>, next: &AnchorState) -> io::Result<()> {
        if expected
            .and_then(|old| old.writer.as_ref())
            .is_some_and(|old| {
                next.writer.as_ref().is_none_or(|new| {
                    new.revocation_epoch < old.revocation_epoch
                        || (new.revocation_epoch == old.revocation_epoch && new != old)
                })
            })
            || !next.valid(&self.install)
        {
            return Err(invalid());
        }
        let current = self.load()?;
        if current.as_ref() != expected {
            return Err(invalid());
        }
        let bytes = serde_json::to_vec(next).map_err(|_| invalid())?;
        if bytes.len() > LIMIT {
            return Err(invalid());
        }
        if expected.is_none() {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .mode(0o600)
                .open(&self.path)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
            return sync_dir(self.path.parent().ok_or_else(invalid)?);
        }
        let parent = self.path.parent().ok_or_else(invalid)?;
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|_| invalid())?;
        let temporary = parent.join(format!(
            "tmp_anchor_{}",
            random
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        if let Err(e) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(e);
        }
        sync_dir(parent)
    }
}

/// Digest used by the fixture to bind an anchor to one serialized task checkpoint.
pub(crate) fn task_digest(task: &AlbumTask) -> io::Result<String> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    let bytes = serde_json::to_vec(task).map_err(|_| invalid())?;
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn state(revision: u64, checkpoints: u64, exports: u64, handoff: Option<&str>) -> AnchorState {
        AnchorState {
            install: "0123456789abcdef0123456789abcdef".into(),
            task: ID.into(),
            revision,
            checkpoints,
            exports,
            task_digest: "a".repeat(43),
            handoff: handoff.map(str::to_owned),
            writer: None,
        }
    }

    #[test]
    fn simulated_anchor_cas_rejects_rollback_and_tampering() {
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "pawko-anchor-test-{}-{:032x}",
            std::process::id(),
            u128::from_be_bytes(nonce)
        ));
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let path = dir.join("anchor");
        let anchor = SimulatedFileAnchor {
            install: "0123456789abcdef0123456789abcdef".into(),
            path: path.clone(),
        };
        assert_eq!(anchor.load().unwrap(), None);
        let first = state(2, 1, 0, None);
        anchor.advance(None, &first).unwrap();
        assert_eq!(anchor.load().unwrap(), Some(first.clone()));
        let second = state(4, 3, 0, Some(&"0".repeat(64)));
        anchor.advance(Some(&first), &second).unwrap();
        // A stale expected state cannot roll the anchor back.
        assert!(anchor.advance(Some(&first), &state(2, 1, 0, None)).is_err());
        assert!(anchor.advance(None, &first).is_err());
        assert_eq!(anchor.load().unwrap(), Some(second.clone()));
        // Wrong installation and invalid states fail closed.
        let other = SimulatedFileAnchor {
            install: "f".repeat(32),
            path: path.clone(),
        };
        assert!(other.load().is_err());
        assert!(anchor.advance(Some(&second), &state(0, 0, 0, None)).is_err());
        // Permissions and bytes are validated on load.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(anchor.load().is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let good = fs::read(&path).unwrap();
        fs::write(&path, b"not-json").unwrap();
        assert!(anchor.load().is_err());
        fs::write(&path, &good).unwrap();
        assert_eq!(anchor.load().unwrap(), Some(second.clone()));

        let mut owner = second.clone();
        owner.writer = Some(host::HandoffBinding {
            handoff_id: "a".repeat(64),
            material_scope: host::MATERIAL_SCOPE.into(),
            material_digest: EXPECTED.into(),
            revocation_epoch: 2,
        });
        anchor.advance(Some(&second), &owner).unwrap();
        assert!(anchor.advance(Some(&owner), &second).is_err());
        let mut stale = owner.clone();
        stale.writer.as_mut().unwrap().revocation_epoch = 1;
        assert!(anchor.advance(Some(&owner), &stale).is_err());
        let mut peer = owner.clone();
        peer.writer.as_mut().unwrap().handoff_id = "b".repeat(64);
        assert!(anchor.advance(Some(&owner), &peer).is_err());
        assert_eq!(anchor.load().unwrap(), Some(owner));
        fs::remove_dir_all(dir).unwrap();
    }
}
