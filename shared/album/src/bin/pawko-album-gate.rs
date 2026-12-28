//! Trusted-host pipe adapter. Pages never call this executable directly.
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::MetadataExt;
use std::ffi::CString;
use base64::{engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD}, Engine as _};
use sha2::{Digest, Sha256};
use pawko_album::{authorize_write, decide, Decision, Intent, Snapshot};
use pawko_album::policy::{Policy, Scope};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireScope { user:String, device:String, page:String, action:String, task:String, resource:String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyData { directory:String, device:u64, inode:u64, name:String, data:String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(default)] exporter:Option<String>,
    #[serde(default)] exporter_version:Option<u32>,
    #[serde(default)] exporter_package_version:Option<String>,
    allowed:bool, scope:WireScope, snapshot:Snapshot, intent:Option<Intent>,
    expected_term:u64, expected_revision:u64, expected_view:String, copy:Option<CopyData>,
}

// Open the approved directory by descriptor; never follow a replacement or overwrite a file.
fn copy_verified(copy: CopyData, task: &str, resource: &str, digest: &str) -> &'static str {
    if task.len()!=36 || !task.bytes().all(|c| c.is_ascii_hexdigit() || c==b'-') || copy.name != format!("Pawko-{task}.html") { return "deny"; }
    let material=format!("{}\0{}\0{}",copy.directory,copy.device,copy.inode);
    if format!("dir-{}",URL_SAFE_NO_PAD.encode(Sha256::digest(material.as_bytes()))) != resource { return "deny"; }
    let bytes=match STANDARD.decode(&copy.data) { Ok(v) if v.len()<=16*1024*1024 => v, _=>return "deny" };
    if URL_SAFE_NO_PAD.encode(Sha256::digest(&bytes)) != digest { return "deny"; }
    let path=match CString::new(copy.directory) { Ok(v)=>v, Err(_)=>return "deny" };
    let name=match CString::new(copy.name) { Ok(v)=>v, Err(_)=>return "deny" };
    let fd=unsafe { libc::open(path.as_ptr(),libc::O_RDONLY|libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC) };
    if fd<0 { return "deny"; }
    let dir=unsafe { std::fs::File::from_raw_fd(fd) };
    match dir.metadata() { Ok(m) if m.dev()==copy.device && m.ino()==copy.inode => {}, _=>return "deny" }
    let file=unsafe { libc::openat(dir.as_raw_fd(),name.as_ptr(),libc::O_RDWR|libc::O_CREAT|libc::O_EXCL|libc::O_NOFOLLOW|libc::O_CLOEXEC,0o600) };
    if file<0 { return "deny"; }
    let mut file=unsafe { std::fs::File::from_raw_fd(file) };
    if file.write_all(&bytes).and_then(|_|file.sync_all()).and_then(|_|file.seek(SeekFrom::Start(0)).map(|_|())).is_err() { return "unverified"; }
    let mut readback=Vec::new();
    if file.read_to_end(&mut readback).is_err() || readback!=bytes { return "unverified"; }
    let own=match file.metadata() { Ok(m)=>m, Err(_)=>return "unverified" };
    let mut entry=std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe { libc::fstatat(dir.as_raw_fd(),name.as_ptr(),entry.as_mut_ptr(),libc::AT_SYMLINK_NOFOLLOW) }!=0 { return "unverified"; }
    let entry=unsafe { entry.assume_init() };
    if entry.st_dev as u64!=own.dev() || entry.st_ino as u64!=own.ino() { return "unverified"; }
    let current=unsafe { libc::open(path.as_ptr(),libc::O_RDONLY|libc::O_DIRECTORY|libc::O_NOFOLLOW|libc::O_CLOEXEC) };
    if current<0 { return "unverified"; }
    let current=unsafe { std::fs::File::from_raw_fd(current) };
    match current.metadata() {
        Ok(m) if m.dev()==copy.device && m.ino()==copy.inode => "written",
        _ => "unverified",
    }
}
fn main() -> io::Result<()> {
    let mut out=io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let response=match line.ok().filter(|s|s.len()<=24*1024*1024).and_then(|line| serde_json::from_str::<Request>(&line).ok()) {
            Some(r) => {
                let s=r.scope;
                let scope=Scope { user:s.user,device:s.device,page:s.page,action:s.action,task:s.task,resource:s.resource };
                let mut policy=Policy::default();
                if !r.allowed || !policy.grant(scope.clone()) { "deny" }
                else if let Some(intent)=r.intent {
                    if r.copy.is_some() { "deny" } else {
                        match decide(&policy,&scope,&r.snapshot,&intent) {
                            Ok(Decision::Apply(a)) if a.recheck(&policy,&r.snapshot).is_ok() => "apply",
                            Ok(Decision::AlreadyAccepted)|Ok(Decision::AlreadyComplete(_)) => "duplicate",
                            _ => "deny",
                        }
                    }
                } else if r.expected_term!=r.snapshot.term || r.expected_revision!=r.snapshot.revision || r.expected_view!=r.snapshot.view_id { "deny" }
                else if scope.action=="export.write" && !matches!((&r.exporter, r.exporter_version, &r.exporter_package_version), (Some(name),Some(version),Some(package_version)) if pawko_album::services::album_exporter(name).is_some_and(|binding| binding.interface_version == version && binding.package_version == *package_version)) { "deny" }
                else if authorize_write(&policy,&scope,&r.snapshot).and_then(|a|a.recheck(&policy,&r.snapshot)).is_err() { "deny" }
                else if scope.action=="export.copy" {
                    match (r.copy,r.snapshot.receipt.as_ref()) {
                        (Some(copy),Some(receipt))=>copy_verified(copy,&scope.task,&scope.resource,&receipt.digest),
                        _=>"deny",
                    }
                } else if r.copy.is_none() { "apply" } else { "deny" }
            }
            None => "deny",
        };
        writeln!(out,"{response}")?;out.flush()?;
    }
    Ok(())
}
