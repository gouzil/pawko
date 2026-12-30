use nsh::{
    AppView, ComponentContext, Components, NativeComponent, SurfaceOptions,
    jni::{JNIEnv, objects::GlobalRef},
};
use nsh_core::JsonValue;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};
const ROOT: &str = "/data/user/0/com.example.pawkom05map/files";
const HASH: &str = "131fc3a96dec7a8fe510d6f9d641133dbad7de3d74d1e01a17d884e69f096989";

fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}

fn publish(dir: &Path, name: &str, body: &str) -> std::io::Result<()> {
    let tmp = dir.join("next");
    fs::write(&tmp, body)?;
    fs::rename(tmp, dir.join(name))
}

// Android initiates each read. The offline relay can only supply the pinned seven-byte ranges.
fn fetch(dir: &Path, job: &str) -> std::io::Result<()> {
    let partial = dir.join("map.part");
    let mut output = fs::File::create_new(&partial)?;
    for seq in 0..8 {
        let offset = seq * 7;
        publish(dir, &format!("request-{seq}"), &format!("{job} {offset} 7"))?;
        let response = dir.join(format!("request-{seq}.reply"));
        let end = Instant::now() + Duration::from_secs(50);
        while !response.is_file() {
            if Instant::now() >= end {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut block = Vec::new();
        fs::File::open(response)?.take(8).read_to_end(&mut block)?;
        assert_eq!(block.len(), 7);
        output.write_all(&block)?;
        output.sync_all()?;
        let bytes = fs::read(&partial)?;
        assert_eq!(bytes.len(), offset + 7);
        assert_eq!(bytes[offset..], block);
        let hash = digest(&bytes);
        if seq == 7 {
            assert_eq!(hash, HASH);
            fs::rename(&partial, dir.join("map.offline"))?;
            fs::File::open(dir)?.sync_all()?;
        }
        let record = json!({"task":job,"pid":std::process::id(),"seq":seq,"bytes":bytes.len(),"digest":hash,
                "block":digest(&block),"done":seq==7,"utc_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()});
        publish(dir, &format!("saved-{seq}"), &record.to_string())?;
    }
    Ok(())
}

fn handle(action: &str) -> std::io::Result<String> {
    let dir = Path::new(ROOT);
    if action == "start" {
        fs::create_dir_all(dir)?;
        let mut id = [0u8; 16];
        fs::File::open("/dev/urandom")?.read_exact(&mut id)?;
        let job = format!("map-{:032x}", u128::from_le_bytes(id));
        fs::File::create_new(dir.join("task"))?.write_all(job.as_bytes())?;
        std::thread::spawn(move || {
            if std::panic::catch_unwind(|| fetch(dir, &job)).map_or(true, |r| r.is_err()) {
                let _ = fs::write(dir.join("failed"), "fixture failed");
            }
        });
        return Ok("下载中 · 地图 0/56".into());
    }
    if action != "inspect" || dir.join("failed").exists() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    if dir.join("map.offline").is_file() {
        let bytes = fs::read(dir.join("map.offline"))?;
        assert!(bytes.len() == 56 && digest(&bytes) == HASH);
        return Ok("地图 56/56 · 本机回读通过".into());
    }
    let size = fs::metadata(dir.join("map.part"))?.len();
    Ok(format!("下载中 · 地图 {size}/56"))
}

struct Host {
    view: AppView,
    context: ComponentContext,
}

impl NativeComponent for Host {
    fn view(&self) -> &GlobalRef {
        self.view.view()
    }
    fn set_prop(&mut self, _: &mut JNIEnv<'_>, key: &str, value: Option<&JsonValue>) {
        if key != "action" {
            return;
        }
        let Some(command) = value.and_then(JsonValue::as_str) else {
            return;
        };
        let Some((_, action)) = command.split_once('|') else {
            return;
        };
        let value = handle(action).unwrap_or_else(|_| "下载中止 · 校验失败".into());
        self.context.emit("state", json!(value));
    }
}
nsh::components!(|components: &Components| {
    components.register(
        "test.m05",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            let view = context
                .with_env(|env| {
                    AppView::new(
                        env,
                        context.android_context().as_obj(),
                        SurfaceOptions::default(),
                    )
                })
                .unwrap();
            Box::new(Host { view, context })
        }),
    );
});
