//! Historical completion receipts for the personal experimental copy host.
//! Callers serialize this path with the installation lock and current policy.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use pawko_album::{
    WriteAuthorized, authorize_write,
    handoff::Write,
    policy::{Policy, Scope},
    task::AlbumTask,
};
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Receipt {
    pub request: i64,
    pub resource: String,
    pub name: String,
    pub digest: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    NotSubmitted,
    Pending,
    Denied,
    Mismatch,
    Duplicate,
    Confirmed(Receipt),
}

pub struct Preview {
    scope: Scope,
    directory: PathBuf,
    device: u64,
    inode: u64,
    permit: WriteAuthorized,
}

pub fn initialize(store: &Connection) -> Result<(), String> {
    store
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS album_copy_requests (
             request INTEGER PRIMARY KEY,
             user TEXT NOT NULL, device TEXT NOT NULL, task TEXT NOT NULL, resource TEXT NOT NULL,
             term INTEGER NOT NULL, revision INTEGER NOT NULL, view TEXT NOT NULL,
             operation TEXT NOT NULL, digest TEXT NOT NULL, name TEXT NOT NULL,
             confirmed INTEGER NOT NULL DEFAULT 0 CHECK(confirmed IN (0,1)),
             UNIQUE(user,device,task,resource))",
        )
        .map_err(|e| e.to_string())
}

impl Preview {
    /// The trusted selector supplies the directory identity from the copy approval.
    pub fn new(
        policy: &Policy,
        task: &AlbumTask,
        scope: Scope,
        directory: PathBuf,
        device: u64,
        inode: u64,
    ) -> Result<Self, String> {
        let path = directory.to_str().ok_or("invalid directory path")?;
        let material = format!("{path}\0{device}\0{inode}");
        if !task.session_live()
            || scope.action != "export.copy"
            || scope.resource != format!("dir-{}", digest(material.as_bytes()))
        {
            return Err("copy target differs from approval".into());
        }
        let permit = authorize_write(policy, &scope, task.snapshot())
            .map_err(|e| format!("copy is not authorized: {e:?}"))?;
        Ok(Self {
            scope,
            directory,
            device,
            inode,
            permit,
        })
    }

    pub fn submit(
        self,
        store: &Connection,
        policy: &Policy,
        task: &AlbumTask,
        bytes: &[u8],
        adapter: &Path,
    ) -> Result<Outcome, String> {
        let state = task.snapshot();
        if !task.session_live() || self.permit.recheck(policy, state).is_err() {
            return Ok(Outcome::Denied);
        }
        let (operation, expected) =
            verified_source(task).ok_or("verified private result required")?;
        if bytes.len() > 16 * 1024 * 1024 || digest(bytes) != expected {
            return Ok(Outcome::Mismatch);
        }
        let name = format!("Pawko-{}.html", state.task_id);
        let s = &self.scope;
        store
            .pragma_update(None, "synchronous", "FULL")
            .map_err(|e| e.to_string())?;
        // Committing the submission first makes a missing completion fail closed after restart.
        if store.execute(
            "INSERT INTO album_copy_requests (user,device,task,resource,term,revision,view,operation,digest,name)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT(user,device,task,resource) DO NOTHING",
            params![s.user, s.device, s.task, s.resource, state.term, state.revision, state.view_id, operation, expected, name],
        ).map_err(|e| e.to_string())? == 0 {
            return Ok(Outcome::Duplicate);
        }
        let request = store.last_insert_rowid();
        if self.permit.recheck(policy, state).is_err() {
            return Ok(Outcome::Pending);
        }
        let payload = json!({
            "allowed":true,
            "scope":{"user":s.user,"device":s.device,"page":s.page,"action":s.action,
                     "task":s.task,"resource":s.resource},
            "snapshot":state, "intent":null, "expected_term":state.term,
            "expected_revision":state.revision, "expected_view":state.view_id,
            "copy":{"directory":self.directory,"device":self.device,"inode":self.inode,
                    "name":name,"data":STANDARD.encode(bytes)},
        });
        if !copy_with_gate(adapter, &payload, request)
            || self.permit.recheck(policy, state).is_err()
        {
            return Ok(Outcome::Pending);
        }
        match store.execute(
            "UPDATE album_copy_requests SET confirmed=1 WHERE request=?1 AND confirmed=0",
            [request],
        ) {
            Ok(1) => Ok(Outcome::Confirmed(Receipt {
                request,
                resource: s.resource.clone(),
                name,
                digest: expected.into(),
            })),
            _ => Ok(Outcome::Pending),
        }
    }
}

/// Report what the adapter confirmed at submission time. The directory is not opened here.
pub fn inspect(store: &Connection, policy: &Policy, task: &AlbumTask) -> Result<Outcome, String> {
    let state = task.snapshot();
    if !task.session_live() {
        return Ok(Outcome::Denied);
    }
    let exists: bool = store.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='album_copy_requests')",
        [], |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    if !exists {
        return Ok(Outcome::NotSubmitted);
    }
    let mut stmt = store
        .prepare(
            "SELECT request,resource,name,digest,operation,term,revision,confirmed
         FROM album_copy_requests WHERE user=?1 AND device=?2 AND task=?3 LIMIT 2",
        )
        .map_err(|e| e.to_string())?;
    let mut rows = stmt
        .query(params![
            state.owner_id,
            state.executing_device,
            state.task_id
        ])
        .map_err(|e| e.to_string())?;
    let Some(row) = rows.next().map_err(|e| e.to_string())? else {
        return Ok(Outcome::NotSubmitted);
    };
    let receipt = Receipt {
        request: read(row, 0)?,
        resource: read(row, 1)?,
        name: read(row, 2)?,
        digest: read(row, 3)?,
    };
    let operation: String = read(row, 4)?;
    let term: u64 = read(row, 5)?;
    let revision: u64 = read(row, 6)?;
    let confirmed: bool = read(row, 7)?;
    if rows.next().map_err(|e| e.to_string())?.is_some() {
        return Ok(Outcome::Mismatch);
    }
    let scope = Scope {
        user: state.owner_id.clone(),
        device: state.executing_device.clone(),
        page: "album".into(),
        action: "export.copy".into(),
        task: state.task_id.clone(),
        resource: receipt.resource.clone(),
    };
    if authorize_write(policy, &scope, state)
        .and_then(|permit| permit.recheck(policy, state))
        .is_err()
    {
        return Ok(Outcome::Denied);
    }
    if verified_source(task) != Some((operation.as_str(), receipt.digest.as_str()))
        || state.term != term
        || state.revision < revision
        || receipt.name != format!("Pawko-{}.html", state.task_id)
    {
        return Ok(Outcome::Mismatch);
    }
    Ok(if confirmed {
        Outcome::Confirmed(receipt)
    } else {
        Outcome::Pending
    })
}

fn read<T: rusqlite::types::FromSql>(row: &rusqlite::Row<'_>, column: usize) -> Result<T, String> {
    row.get(column).map_err(|e| e.to_string())
}

fn verified_source(task: &AlbumTask) -> Option<(&str, &str)> {
    let Write::Verified { operation, digest } = task.lease().write() else {
        return None;
    };
    let receipt = task.snapshot().receipt.as_ref()?;
    (&receipt.digest == digest).then_some((operation.as_str(), digest.as_str()))
}

fn digest(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}

fn copy_with_gate(adapter: &Path, payload: &serde_json::Value, request: i64) -> bool {
    let Ok(mut child) = Command::new(adapter)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let pid = child.id();
    let sent = child.stdin.take().is_some_and(|mut input| {
        serde_json::to_writer(&mut input, payload).is_ok() && input.write_all(b"\n").is_ok()
    });
    let written = child
        .wait_with_output()
        .is_ok_and(|output| sent && output.status.success() && output.stdout == b"written\n");
    println!("ALBUM_COPY_ADAPTER request={request} pid={pid} confirmed_readback={written}");
    written
}
