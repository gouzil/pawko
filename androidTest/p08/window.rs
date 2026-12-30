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

const SCOPE: bool = option_env!("P08_SCOPE_UI").is_some();

struct Run {
    bin: PathBuf,
    dir: PathBuf,
    install: String,
    phase: &'static str,
    offer: Value,
    resume: PathBuf,
    review_state: Value,
}

impl Run {
    fn new(context: &ComponentContext) -> io::Result<Self> {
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
            .map_err(|_| io::Error::other("unavailable test paths"))?;
        // Keep only a locator. The shared phone vault owns the dispatch and checks its receipt.
        let base = PathBuf::from(path);
        let resume = base.join("pending-install");
        let (install, dir) = if resume.try_exists()? {
            let id = fs::read_to_string(&resume)?;
            if id.len() != 32
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let dir = base.join(&id);
            if !dir.symlink_metadata()?.is_dir() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            (id, dir)
        } else {
            let mut bytes = [0u8; 16];
            fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
            let id = format!("{:032x}", u128::from_be_bytes(bytes));
            let dir = base.join(&id);
            fs::DirBuilder::new().mode(0o700).create(&dir)?;
            (id, dir)
        };
        Ok(Self {
            bin: PathBuf::from(lib).join("libphone.so"),
            dir,
            install,
            phase: "start",
            offer: Value::Null,
            resume,
            review_state: Value::Null,
        })
    }

    fn phone(&self, request: Value) -> io::Result<Value> {
        let mut child = Command::new(&self.bin)
            .args(["phone", &self.install])
            .env("TMPDIR", &self.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        writeln!(child.stdin.take().unwrap(), "{request}")?;
        let reply = child.wait_with_output()?;
        if request["action"] == "accept"
            && reply.status.code() == Some(2)
            && reply.stdout.is_empty()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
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

    fn verify_result(&self, result: &Value) -> io::Result<&'static str> {
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        let reply = self.transfer("pending", result)?;
        if reply["status"] == "rejected" && reply["write_calls"] == 0 {
            let frame = &reply["frame"];
            if frame.as_object().is_none_or(|o| o.len() != 8)
                || ![
                    "install",
                    "task",
                    "operation",
                    "executor",
                    "preview_digest",
                    "decision",
                    "revision",
                    "proof",
                ]
                .iter()
                .all(|key| frame.get(*key).is_some())
            {
                return Err(invalid());
            }
            // Only the shared phone role can bind a receiver decision to its sealed dispatch.
            let request = json!({"action":"accept","frame":reply["frame"]});
            let rejected = json!({"status":"rejected","submissions":0,"payload_bytes":0});
            if self.phone(request.clone())? != rejected || self.phone(request)? != rejected {
                return Err(invalid());
            }
            return Ok("已核实 Mac 拒绝导出，已发送两张");
        }
        if reply["status"] != "verified" || reply["cover"] != 2 || reply["write_calls"] != 0 {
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
        Ok("已核实唯一结果，封面为第 2 张")
    }

    fn act(&mut self, action: &str) -> io::Result<Value> {
        fn summary(view: &Value) -> io::Result<String> {
            let agent = match view["agent"].as_str() {
                Some("original-first") => "原序优先",
                Some("date-first") => "日期优先",
                _ => return Err(io::ErrorKind::InvalidData.into()),
            };
            let draft = view["draft"].as_str().ok_or(io::ErrorKind::InvalidData)?;
            Ok(format!(
                "{agent} · {draft} · 进度 {}/2 · 封面第 {} 张",
                view["progress"], view["cover"]
            ))
        }
        let invalid = || io::Error::from(io::ErrorKind::InvalidData);
        if action == "location" {
            if self.phone(json!({"action":"inspect"}))? != self.offer {
                return Err(invalid());
            }
            self.phase = "offer";
            return Ok(
                json!({"stage":"offer","status":"仅发送 red.png 和 blue.png 到 fixture-mac，第 2 张为封面"}),
            );
        }
        let request = match action {
            "agent" | "recovery" | "scheduler" => json!({"action":"request","change":action}),
            "send" | "decline" | "deny" | "revoked" if SCOPE || action == "send" => {
                // Reserve before dispatch. An interrupted launch may query, never repeat consent.
                let mut marker = fs::File::create_new(&self.resume)?;
                marker.write_all(self.install.as_bytes())?;
                marker.sync_all()?;
                fs::File::open(self.dir.parent().ok_or_else(invalid)?)?.sync_all()?;
                if action != "send" {
                    fs::File::create_new(self.dir.join("stopped"))?.sync_all()?;
                }
                if action == "decline" {
                    self.phase = "done";
                    return Ok(json!({"stage":"done","status":"已拒绝 Mac 执行，未发送素材"}));
                }
                json!({"action":action})
            }
            _ => json!({"action":action}),
        };
        let result = self.phone(request)?;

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
                if SCOPE && self.dir.join("stopped").try_exists()? {
                    self.phase = "done";
                    return Ok(
                        json!({"stage":"done","status":"已重开，原任务已停止，未发送素材","details":details}),
                    );
                }
                if self.resume.try_exists()? {
                    self.phase = "resume";
                    return Ok(
                        json!({"stage":"resume","status":"已重开，仅查询原任务","details":details}),
                    );
                }
                self.phase = if SCOPE { "location" } else { "offer" };
                return Ok(json!({"stage":self.phase,"status":files,"details":details}));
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
                if reply.get("review").is_some()
                    || reply["status"] != "review"
                    || reply["write_calls"] != 0
                    || !["executor", "task", "operation", "required", "cover"]
                        .iter()
                        .all(|k| reply[*k] == self.offer[*k])
                {
                    return Err(invalid());
                }
                let snapshot = &reply["snapshot"];
                if snapshot["task"] != self.offer["task"]
                    || snapshot["cover"] != self.offer["cover"]
                    || snapshot["state"] != "ready"
                    || snapshot["confirmed"] != false
                    || snapshot["exports"] != 0
                    || snapshot["progress"] != 2
                    || snapshot["agent"] != "original-first"
                    || snapshot["scheduler"] != "round-robin"
                    || snapshot["draft"].as_str().is_none_or(str::is_empty)
                {
                    return Err(invalid());
                }
                self.review_state = snapshot.clone();
                self.phase = if option_env!("P034_WRITER_UI") == Some("1") {
                    "writer"
                } else {
                    "review"
                };
                return Ok(
                    json!({"stage":self.phase,"status":"已提交两张，等待 Mac 独立确认",
                    "summary":summary(snapshot)?}),
                );
            }
            ("agent" | "recovery" | "scheduler", Some("request"))
                if result["submissions"] == 0 && result["payload_bytes"] == 0 =>
            {
                let update = self.transfer(action, &result)?;
                if action == "agent" && update == json!({"status":"denied","write_calls":0}) {
                    self.phase = "resume";
                    return Ok(json!({"stage":"resume","status":"变更未核实，仅可再次查询"}));
                }
                if ![
                    "task",
                    "draft",
                    "progress",
                    "cover",
                    "received_scope",
                    "resource",
                    "preview",
                ]
                .iter()
                .all(|key| update[*key] == self.review_state[*key])
                    || update["cover"] != self.offer["cover"]
                    || update["progress"] != 2
                    || update["agent"] != "date-first"
                    || update.get("review").is_some()
                {
                    return Err(invalid());
                }
                if action == "recovery" {
                    if update["scheduler"] != "round-robin"
                        || update["state"] != "submitted"
                        || update["status"] != "pending"
                        || update["write_calls"] != 0
                        || update["dispatch"] != "blocked"
                        || update["confirmed"] != true
                        || update["exports"] != 1
                    {
                        return Err(invalid());
                    }
                    self.phase = "changed";
                    return Ok(json!({"stage":"changed","summary":summary(&update)?,
                        "status":"日期优先 · 结果待核对，禁止再派发"}));
                }
                if action == "agent" {
                    if update["state"] != "ready"
                        || update["status"] != "review"
                        || update["confirmed"] != false
                        || update["exports"] != 0
                        || update["old_token"] != "stale"
                        || update["extra_permissions"] != false
                        || update["scheduler"] != "round-robin"
                        || update["before"] == update["after"]
                    {
                        return Err(invalid());
                    }
                    let draft = update["draft"].as_str().ok_or_else(invalid)?;
                    if draft.is_empty()
                        || !update["after"]
                            .as_str()
                            .ok_or_else(invalid)?
                            .contains(draft)
                    {
                        return Err(invalid());
                    }
                    self.phase = "changed";
                    return Ok(
                        json!({"stage":"changed","summary":summary(&update)?,"status":"等待 Mac 重新确认，旧凭据已失效"}),
                    );
                }
                if update["status"] != "pending"
                    || update["operation"] != self.offer["operation"]
                    || update["executor"] != self.offer["executor"]
                    || update["scheduler"] != "priority"
                    || update["state"] != "submitted"
                    || update["dispatch"] != "blocked"
                    || update["old_dispatch"] != "stale"
                    || update["old_execute"] != "denied"
                    || update["confirmed"] != true
                    || update["exports"] != 1
                {
                    return Err(invalid());
                }
                ("resume", "优先级调度 · 结果待核对，禁止再派发")
            }
            ("recover", Some("pending"))
                if result["submissions"] == 0 && result["payload_bytes"] == 0 =>
            {
                // A local reject event or an unbound reply is not a receiver receipt.
                // The sealed phone dispatch stays pending until the pinned CLI accepts it.
                match self.verify_result(&result) {
                    Ok(label) => ("done", label),
                    Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                        ("resume", "核验未通过（2），仅可再次查询")
                    }
                    Err(_) => ("resume", "未取得可验证回执，仅可再次查询"),
                }
            }
            ("recover", Some("verified"))
                if result["submissions"] == 0
                    && result["payload_bytes"] == 0
                    && result["frame"]["install"] == self.install
                    && result["frame"]["task"] == self.offer["task"]
                    && result["frame"]["operation"] == self.offer["operation"]
                    && result["frame"]["executor"] == self.offer["executor"]
                    && result["frame"]["digest"]
                        .as_str()
                        .is_some_and(|s| s.len() == 43) =>
            {
                // Recheck the stored receipt with the same pinned verifier in a fresh child.
                if self.phone(json!({"action":"accept","frame":result["frame"]}))? != result {
                    return Err(invalid());
                }
                ("done", "重开已核实唯一结果，未再传送素材")
            }
            ("recover", Some("rejected"))
                if result == json!({"status":"rejected","submissions":0,"payload_bytes":0}) =>
            {
                // Test-only negative control after a fresh process recovered the terminal decision.
                if self.phone(json!({"action":"send"}))? != result {
                    return Err(invalid());
                }
                ("done", "重开已核实拒绝，未再传送素材")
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
    run: Arc<Mutex<io::Result<Run>>>,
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
        let Ok(mut guard) = self.run.try_lock() else {
            return;
        };
        let Ok(state) = guard.as_mut() else {
            self.context.emit(
                "state",
                json!(json!({"stage":"stopped","status":"原任务不可用，已停止"}).to_string()),
            );
            return;
        };
        match (state.phase, action) {
            ("start", "inspect")
            | ("location", "location" | "decline")
            | ("offer", "send" | "deny" | "revoked")
            | ("review", "recover" | "agent")
            | ("writer", "recover" | "recovery")
            | ("changed", "scheduler")
            | ("resume", "recover") => (),
            _ => return,
        }
        state.phase = "stopped";
        drop(guard);
        let action = action.to_owned();
        let run = self.run.clone();
        let context = self.context.clone();
        thread::spawn(move || {
            let event = run
                .lock()
                .unwrap()
                .as_mut()
                .map_err(|_| io::Error::other("unavailable session"))
                .and_then(|state| state.act(&action))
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
