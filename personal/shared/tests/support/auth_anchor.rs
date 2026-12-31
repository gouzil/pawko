//! Test fixture only: separate file, not rollback-resistant protected storage.
use pawko_personal_shared::auth_replay::{AnchorState, PriorRequest, ReplayAnchor};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Clone)]
pub struct FileAnchor {
    path: PathBuf,
}
impl FileAnchor {
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
        }
    }
    pub fn seed(&self, state: &AnchorState) {
        assert!(!self.path.exists());
        self.save(state).unwrap();
    }
    fn save(&self, state: &AnchorState) -> Result<(), String> {
        let value = match state {
            AnchorState::Legacy(rows) => {
                json!({"legacy":rows.iter().map(|r|json!([r.user,r.app,r.request])).collect::<Vec<_>>()})
            }
            AnchorState::Active(digest) => json!({"active":digest}),
        };
        let temporary = self.path.with_extension("tmp");
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(value.to_string().as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(temporary, &self.path).map_err(|e| e.to_string())?;
        fs::File::open(self.path.parent().unwrap())
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())
    }
}
impl ReplayAnchor for FileAnchor {
    fn read(&mut self) -> Result<AnchorState, String> {
        let bytes = fs::read(&self.path).map_err(|e| e.to_string())?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if let Some(digest) = value.get("active").and_then(Value::as_str) {
            return Ok(AnchorState::Active(digest.into()));
        }
        let rows = value
            .get("legacy")
            .and_then(Value::as_array)
            .ok_or("bad anchor")?;
        let mut result = Vec::new();
        for row in rows {
            let row = row.as_array().ok_or("bad row")?;
            if row.len() != 3 {
                return Err("bad row".into());
            };
            result.push(PriorRequest {
                user: row[0].as_str().ok_or("bad user")?.into(),
                app: row[1].as_str().ok_or("bad app")?.into(),
                request: row[2].as_str().ok_or("bad request")?.into(),
            });
        }
        Ok(AnchorState::Legacy(result))
    }
    fn advance(&mut self, expected: &AnchorState, next: &AnchorState) -> Result<(), String> {
        if &self.read()? != expected {
            return Err("anchor changed".into());
        }
        self.save(next)
    }
}
