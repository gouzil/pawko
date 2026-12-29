//! Test-only NSH host. The APK contains the unmodified debug phone example as a PIE.
use nsh::{
    AppView, ComponentContext, Components, NativeComponent, SurfaceOptions,
    jni::{
        JNIEnv,
        objects::{GlobalRef, JString},
    },
};
use nsh_core::JsonValue;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Command, Stdio},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

struct Run {
    bin: PathBuf,
    dir: PathBuf,
    install: String,
    phase: &'static str,
    offer: Value,
}

impl Run {
    fn new(context: &ComponentContext) -> Self {
        let (lib, path): (String, String) = context
            .with_env(|env| {
                let ctx = context.android_context().as_obj();
                let info = env
                    .call_method(
                        ctx,
                        "getApplicationInfo",
                        "()Landroid/content/pm/ApplicationInfo;",
                        &[],
                    )?
                    .l()?;
                let lib = JString::from(
                    env.get_field(info, "nativeLibraryDir", "Ljava/lang/String;")?
                        .l()?,
                );
                let files = env
                    .call_method(ctx, "getFilesDir", "()Ljava/io/File;", &[])?
                    .l()?;
                let path = JString::from(
                    env.call_method(files, "getAbsolutePath", "()Ljava/lang/String;", &[])?
                        .l()?,
                );
                Ok((env.get_string(&lib)?.into(), env.get_string(&path)?.into()))
            })
            .unwrap();
        let mut bytes = [0u8; 16];
        fs::File::open("/dev/urandom")
            .unwrap()
            .read_exact(&mut bytes)
            .unwrap();
        let install = format!("{:032x}", u128::from_be_bytes(bytes));
        let dir = PathBuf::from(path).join(&install);
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self {
            bin: PathBuf::from(lib).join("libphone.so"),
            dir,
            install,
            phase: "start",
            offer: Value::Null,
        }
    }

    fn phone(&self, request: Value) -> io::Result<Value> {
        let mut child = Command::new(&self.bin)
            .args(["phone", &self.install])
            .env("TMPDIR", &self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        writeln!(child.stdin.take().unwrap(), "{request}")?;
        let reply = child.wait_with_output()?;
        if !reply.status.success() || reply.stdout.len() > 4096 {
            return Err(io::Error::other("fixture refused"));
        }
        Ok(serde_json::from_slice(&reply.stdout)?)
    }

    // Only this disposable debug installation's run-as relay can see the synthetic envelopes.
    fn transfer(&self, step: &str, result: &Value) -> io::Result<Value> {
        let tmp = self.dir.join("out.tmp");
        fs::write(&tmp, serde_json::to_vec(result)?)?;
        fs::rename(tmp, self.dir.join(step))?;
        let reply = self.dir.join(format!("{step}.reply"));
        for _ in 0..450 {
            if reply.try_exists()? {
                let bytes = fs::read(&reply)?;
                fs::remove_file(&reply)?;
                fs::remove_file(self.dir.join(step))?;
                if bytes.len() > 4096 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                return Ok(serde_json::from_slice(&bytes)?);
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    fn act(&mut self, action: &str) -> io::Result<Value> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let result = self.phone(json!({"action":action}))?;

        let (phase, status) = match (action, result["status"].as_str()) {
            ("inspect", Some("offer"))
                if result["installed_locally"] == false
                    && result["executor"] == "fixture-mac"
                    && result["interface"] == 1
                    && result["version"] == "1.0.0"
                    && result["required"] == json!(["red.png", "blue.png"])
                    && result["cover"] == 2 =>
            {
                let details = format!(
                    "{} · {} · 仅在 Mac 执行",
                    result["package"].as_str().ok_or_else(invalid)?,
                    result["executor"].as_str().ok_or_else(invalid)?
                );
                let files = format!(
                    "仅发送 {} 和 {}，第 {} 张为封面",
                    result["required"][0].as_str().ok_or_else(invalid)?,
                    result["required"][1].as_str().ok_or_else(invalid)?,
                    result["cover"]
                );
                self.offer = result;
                self.phase = "offer";
                return Ok(json!({"stage":"offer","status":files,"details":details}));
            }
            ("deny" | "revoked", Some("denied"))
                if result["payload_bytes"] == 0
                    && result["submissions"] == 0
                    && result.get("frame").is_none() =>
            {
                fs::write(self.dir.join("blocked"), serde_json::to_vec(&result)?)?;
                (
                    "done",
                    if action == "deny" {
                        "已拒绝，未发送素材"
                    } else {
                        "授权已撤销，未发送素材"
                    },
                )
            }
            ("send", Some("submitted"))
                if result["submissions"] == 1 && result["payload_bytes"] == 138 =>
            {
                let reply = self.transfer("submitted", &result)?;
                if reply["status"] != "review"
                    || reply["write_calls"] != 0
                    || !["executor", "task", "operation", "required", "cover"]
                        .iter()
                        .all(|k| reply[*k] == self.offer[*k])
                {
                    return Err(invalid());
                }
                ("review", "已提交两张，等待 Mac 独立确认")
            }
            ("recover", Some("pending"))
                if result["submissions"] == 0 && result["payload_bytes"] == 0 =>
            {
                let reply = self.transfer("pending", &result)?;
                if reply["status"] != "verified" || reply["cover"] != 2 || reply["write_calls"] != 0
                {
                    return Err(invalid());
                }
                let verified = self.phone(json!({"action":"accept","frame":reply["frame"]}))?;
                if verified["status"] != "verified"
                    || verified["frame"] != reply["frame"]
                    || verified["submissions"] != 0
                    || verified["payload_bytes"] != 0
                {
                    return Err(invalid());
                }
                ("done", "已核实唯一结果，封面为第 2 张")
            }
            _ => return Err(invalid()),
        };
        self.phase = phase;
        Ok(json!({"stage":phase,"status":status}))
    }
}

struct Host {
    view: AppView,
    context: ComponentContext,
    run: Arc<Mutex<Run>>,
}

impl NativeComponent for Host {
    fn view(&self) -> &GlobalRef {
        self.view.view()
    }

    fn set_prop(&mut self, _: &mut JNIEnv<'_>, key: &str, value: Option<&JsonValue>) {
        if key != "action" {
            return;
        }
        let Some(action) = value.and_then(JsonValue::as_str) else {
            return;
        };
        let Ok(mut state) = self.run.try_lock() else {
            return;
        };
        match (state.phase, action) {
            ("start", "inspect")
            | ("offer", "send" | "deny" | "revoked")
            | ("review", "recover") => (),
            _ => return,
        }
        state.phase = "stopped";
        drop(state);
        let action = action.to_owned();
        let run = self.run.clone();
        let context = self.context.clone();
        thread::spawn(move || {
            let event = run
                .lock()
                .unwrap()
                .act(&action)
                .unwrap_or_else(|_| json!({"stage":"stopped","status":"状态未知，已停止"}));
            context.emit("state", json!(event.to_string()));
        });
    }
}

nsh::components!(|components: &Components| {
    components.register(
        "test.p08",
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
            let run = Arc::new(Mutex::new(Run::new(&context)));
            Box::new(Host { view, context, run })
        }),
    );
});
