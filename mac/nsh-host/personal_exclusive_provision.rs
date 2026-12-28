//! Isolated test first-install provisioning, never linked into the host.
use pawko_personal_shared::Service;
use std::{fs::{self,OpenOptions},path::PathBuf};
fn main() {
    let path=PathBuf::from(std::env::args_os().nth(1).expect("new test directory"));
    fs::create_dir(&path).expect("new directory required");
    OpenOptions::new().write(true).create_new(true).open(path.join("authority.lock")).expect("new lock");
    Service::initialize(&path.join("state.sqlite"),"alice","test-device").expect("new database");
}
