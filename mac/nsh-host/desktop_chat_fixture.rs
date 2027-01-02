//! Isolated native controls only. The parent test process models platform custody.
use super::c_char;
use pawko_album::{
    policy::{Policy, Scope},
    session::{Authority, Evidence},
    vault::{
        conversation::{Change, Error, Head, HeadReader, HeadStore, Host, Speech, View},
        NativeVault,
    },
};

use serde_json::{json, Value};
use std::ffi::CStr;

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    os::unix::{fs::OpenOptionsExt, io::FromRawFd, net::UnixStream},
    sync::{Mutex, OnceLock},
};

const OWNER: &str = "synthetic-chat-user";
const DEVICE: &str = "isolated-mac";
const STORE: &str = "isolated-chat";
const THREADS: [&str; 3] = ["main", "sub-1", "sub-2"];

struct MockSession {
    current_user: String,
    active: bool,
    valid_until: u64,
}
impl Authority for MockSession {
    fn current(&mut self, scope: &Scope) -> Option<Evidence> {
        if !self.active || self.current_user != scope.user || scope.device != DEVICE {
            return None;
        }
        // When the evidence driver has activated the shared mock unlock session,
        // every conversation and interview read goes through that revocable
        // session instead of the isolated per-process authority.
        if crate::host_session::active() {
            return crate::host_session::chat_evidence(scope);
        }
        Some(Evidence {
            scope: scope.clone(),
            session_id: format!("isolated-{}", std::process::id()),
            grant_id: "chat-grant".into(),
            grant_source: "test-only".into(),
            grant_generation: 1,
            now: 1,
            expires_at: self.valid_until,
            checkpoint_version: 1,
            trusted_version: 1,
        })
    }
}

fn grant(phase: &str) -> Option<(MockSession, Policy)> {
    let mut policy = Policy::default();
    if phase == "task-only" {
        policy.grant(Scope {
            user: OWNER.into(),
            device: DEVICE.into(),
            task: "main".into(),
            page: "task".into(),
            action: "task.read".into(),
            resource: format!("{STORE}-main"),
        });
    } else {
        for id in THREADS {
            for action in [
                "conversation.read",
                "conversation.edit",
                "transcript.read",
                "transcript.write",
            ] {
                policy.grant(scope(id, action));
            }
        }
    }
    if phase == "no-transcript" {
        policy.revoke(&scope("sub-2", "transcript.read"));
    }
    if phase == "revoked" {
        policy.revoke_all();
    }
    let mut session = MockSession {
        current_user: if phase == "other-user" {
            "second-isolated-user"
        } else {
            OWNER
        }
        .into(),
        active: phase != "locked",
        valid_until: if phase == "expired" { 1 } else { 10 },
    };
    let gate = scope("main", "conversation.read");
    policy.authorize(&gate)?;
    pawko_album::session::Session::bind(&mut session, &gate).ok()?;
    Some((session, policy))
}

fn scope(task: &str, action: &str) -> Scope {
    Scope {
        user: OWNER.into(),
        device: DEVICE.into(),
        task: task.into(),
        resource: format!("{STORE}-{task}"),
        page: if action.starts_with("transcript.") {
            "interview"
        } else {
            "conversation"
        }
        .into(),
        action: action.into(),
    }
}

// Test-only IO: parent supplies the ephemeral key and independently compares the
// opaque head. No file on this installation can provision a key or create a head.
struct Anchor(Mutex<UnixStream>);
fn encode(head: Option<&Head>) -> [u8; 41] {
    let mut frame = [0; 41];
    if let Some(h) = head {
        let version = match h {
            Head::Pending { version } => {
                frame[0] = b'P';
                version
            }
            Head::Current { version, digest } => {
                frame[0] = b'V';
                frame[9..].copy_from_slice(digest);
                version
            }
        };
        frame[1..9].copy_from_slice(&version.to_be_bytes());
    }
    frame
}
fn anchor_scope() -> Scope {
    Scope {
        user: OWNER.into(),
        device: DEVICE.into(),
        page: "conversation".into(),
        action: "snapshot.head".into(),
        task: "workspace".into(),
        resource: "conversations_v1".into(),
    }
}
fn validate(scope: &Scope) -> Result<(), ()> {
    if scope != &anchor_scope() {
        return Err(());
    }
    Ok(())
}
impl HeadReader for Anchor {
    fn load(&self, scope: &Scope) -> Result<Option<Head>, ()> {
        validate(scope)?;
        let mut frame = [0; 41];
        let mut io = self.0.lock().map_err(|_| ())?;
        io.write_all(b"R").map_err(|_| ())?;
        accepted(&mut io)?;
        io.read_exact(&mut frame).map_err(|_| ())?;
        let version = u64::from_be_bytes(frame[1..9].try_into().map_err(|_| ())?);
        match frame[0] {
            0 if frame == [0; 41] => Ok(None),
            b'P' if version > 0 => Ok(Some(Head::Pending { version })),
            b'V' if version > 0 => Ok(Some(Head::Current {
                version,
                digest: frame[9..].try_into().map_err(|_| ())?,
            })),
            _ => Err(()),
        }
    }
}
impl HeadStore for Anchor {
    fn advance(&self, scope: &Scope, expected: Option<&Head>, next: &Head) -> Result<(), ()> {
        validate(scope)?;
        let mut io = self.0.lock().map_err(|_| ())?;
        io.write_all(b"C").map_err(|_| ())?;
        io.write_all(&encode(expected)).map_err(|_| ())?;
        io.write_all(&encode(Some(next))).map_err(|_| ())?;
        accepted(&mut io)
    }
}
fn accepted(io: &mut UnixStream) -> Result<(), ()> {
    let mut byte = [0];
    io.read_exact(&mut byte).map_err(|_| ())?;
    if &byte == b"=" {
        Ok(())
    } else {
        Err(())
    }
}

static BROKER: OnceLock<(Anchor, [u64; 2])> = OnceLock::new();
fn broker() -> Option<&'static (Anchor, [u64; 2])> {
    if let Some(b) = BROKER.get() {
        return Some(b);
    }
    // The supervisor passes one connected Unix socket. The standalone probe
    // inherits it as stdin; the real shell owns stdin for its text protocol,
    // so the evidence driver passes the socket as PAWKO_HOST_BROKER_FD instead.
    let source = std::env::var("PAWKO_HOST_BROKER_FD")
        .ok()
        .and_then(|value| value.parse::<libc::c_int>().ok())
        .filter(|fd| *fd > libc::STDERR_FILENO)
        .unwrap_or(libc::STDIN_FILENO);
    let fd = unsafe { libc::fcntl(source, libc::F_DUPFD_CLOEXEC, 3) };
    if fd < 0 {
        return None;
    }
    let mut io = unsafe { UnixStream::from_raw_fd(fd) };
    io.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .ok()?;
    io.set_write_timeout(Some(std::time::Duration::from_secs(5)))
        .ok()?;
    let mut old = [0; 16];
    io.read_exact(&mut old).ok()?;
    let callbacks = [
        u64::from_be_bytes(old[..8].try_into().ok()?),
        u64::from_be_bytes(old[8..].try_into().ok()?),
    ];
    BROKER.set((Anchor(Mutex::new(io)), callbacks)).ok()?;
    BROKER.get()
}
fn installation() -> Option<NativeVault> {
    let dir = std::env::temp_dir().join("m03-private-install");
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(dir)
        .ok()?;
    let (anchor, _) = broker()?;
    let mut io = anchor.0.lock().ok()?;
    io.write_all(b"K").ok()?;
    let mut key = [0; 32];
    let result = io
        .read_exact(&mut key)
        .and_then(|_| NativeVault::open(file, key, OWNER.into(), DEVICE.into()))
        .ok();
    unsafe { libc::memset_s(key.as_mut_ptr().cast(), key.len(), 0, key.len()) };
    result
}

// Tickets live only for this binding. A process-local sequence can repeat after relaunch.
fn ticket() -> u64 {
    let mut id = 0u64;
    while id == 0 {
        unsafe { libc::arc4random_buf((&mut id as *mut u64).cast(), 8) };
    }
    id
}

struct Chat {
    vault: Option<NativeVault>,
    policy: Policy,
    authority: MockSession,
    editors: Vec<View>,
    selected: usize,
    version: u64,
    generation: u64,
    recording: Option<(u64, View)>,
}

impl Chat {
    fn open(first: bool) -> Option<Self> {
        let phase = std::env::var("PAWKO_M03_PHASE").ok()?;
        let (mut authority, policy) = grant(&phase)?;
        let vault = installation()?;
        let mut host = Host {
            vault: &vault,
            policy: &policy,
            authority: &mut authority,
            heads: &broker()?.0,
        };
        let mut editors = Vec::new();
        let mut selected = None;
        for (i, id) in THREADS.iter().enumerate() {
            let view = View::bind(&mut host, scope(id, "conversation.edit")).ok()?;
            if i == 0
                && first
                && phase == "create"
                && host.heads.load(&anchor_scope()).ok()?.is_none()
            {
                view.initialize(&mut host).ok()?;
            }
            match view.read(&mut host) {
                Ok(page) => {
                    if page.active {
                        selected = Some((i, page.version));
                    }
                    editors.push(view);
                }
                Err(Error::Missing) if i > 0 => break,
                _ => return None,
            }
        }
        let (index, version) = selected?;
        let mut chat = Self {
            vault: Some(vault),
            policy,
            authority,
            editors,
            selected: index,
            version,
            generation: ticket(),
            recording: None,
        };
        chat.snapshot()?;
        Some(chat)
    }
    fn host(&mut self) -> Option<Host<'_, MockSession>> {
        Some(Host {
            vault: self.vault.as_ref()?,
            policy: &self.policy,
            authority: &mut self.authority,
            heads: &broker()?.0,
        })
    }
    fn begin(&mut self) -> Option<u64> {
        if self.recording.is_some() {
            return None;
        }
        let scope = scope(THREADS[self.selected], "transcript.write");
        let view = View::bind(&mut self.host()?, scope).ok()?;
        let token = ticket();
        self.recording = Some((token, view));
        Some(token)
    }
    fn finish(&mut self, token: u64) -> Option<()> {
        if self.recording.as_ref()?.0 != token {
            return None;
        }
        let (_, view) = self.recording.take()?;
        let version = self.version;
        self.version = view
            .record(
                &mut self.host()?,
                version,
                Speech::Append {
                    id: "speech-1",
                    stream: "synthetic",
                    source_order: 1,
                    text: "合成迟到转写",
                },
            )
            .ok()?;
        Some(())
    }
    fn accepts(&self, op: &str, generation: u64) -> bool {
        generation == self.generation || (op == "view" && generation == 0)
    }
    fn apply(&mut self, op: &str, value: &str) -> Option<Value> {
        let mut host = Host {
            vault: self.vault.as_ref()?,
            policy: &self.policy,
            authority: &mut self.authority,
            heads: &broker()?.0,
        };
        let current = &self.editors[self.selected];
        let page = current.read(&mut host).ok()?;
        if !page.active || page.version != self.version {
            return None;
        }
        match op {
            "view" => {}
            "draft" if value.len() <= 4096 => {
                self.version = current
                    .apply(&mut host, self.version, Change::Draft(value))
                    .ok()?;
            }
            "send" if value == page.draft && !value.trim().is_empty() => {
                let id = format!("message-{}", self.version);
                self.version = current
                    .apply(&mut host, self.version, Change::Send { message_id: &id })
                    .ok()?;
            }
            "select" => {
                let index = THREADS.iter().position(|id| *id == value)?;
                self.version = self
                    .editors
                    .get(index)?
                    .apply(&mut host, self.version, Change::Select)
                    .ok()?;
                self.selected = index;
            }
            "split"
                if self.selected == 0
                    && self.editors.len() < THREADS.len()
                    && page.messages.last()?.id == value =>
            {
                let index = self.editors.len();
                let child =
                    View::bind(&mut host, scope(THREADS[index], "conversation.edit")).ok()?;
                let version = child
                    .apply(
                        &mut host,
                        self.version,
                        Change::Create {
                            origin: Some((current, value)),
                        },
                    )
                    .ok()?;
                self.version = child.apply(&mut host, version, Change::Select).ok()?;
                self.editors.push(child);
                self.selected = index;
            }
            _ => return None,
        }
        if matches!(op, "send" | "select" | "split") {
            self.generation = ticket();
        }
        self.snapshot()
    }

    fn snapshot(&mut self) -> Option<Value> {
        let mut host = Host {
            vault: self.vault.as_ref()?,
            policy: &self.policy,
            authority: &mut self.authority,
            heads: &broker()?.0,
        };
        let id = THREADS[self.selected];
        let page = self.editors[self.selected].read(&mut host).ok()?;
        if !page.active || page.version != self.version {
            return None;
        }
        let mut lines = Vec::new();
        for reference in page.original_refs {
            let origin = View::bind(
                &mut host,
                scope(&reference.conversation, "conversation.read"),
            )
            .ok()?
            .read(&mut host)
            .ok()?;
            let source = origin
                .messages
                .iter()
                .find(|m| m.id == reference.message_id)?;
            lines.push(format!("主对话原话：{}", source.text));
        }
        lines.extend(page.messages.iter().map(|m| m.text.clone()));
        if let Some(text) = View::bind(&mut host, scope(id, "transcript.read"))
            .ok()?
            .transcript(&mut host)
            .ok()?
        {
            lines.extend(text.events().iter().map(|s| s.text.clone()));
        }
        let title = |i: usize| {
            if i == 0 {
                "主对话".into()
            } else {
                format!("子任务 {i}")
            }
        };
        let sessions: Vec<_> = (0..self.editors.len())
            .map(|i| json!({"id":THREADS[i],"title":title(i)}))
            .collect();
        let split = if self.selected == 0 && self.editors.len() < THREADS.len() {
            page.messages.last().map(|m| &m.id)
        } else {
            None
        };
        Some(
            json!({"generation":self.generation.to_string(),"current":id,"title":title(self.selected),
          "history":lines.join("\n"),"sessions":sessions,"draft":page.draft,"split":split}),
        )
    }
}
thread_local! {static ACTIVE: std::cell::RefCell<Option<Chat>> = const {std::cell::RefCell::new(None)};}
// The interview is a separate child conversation. Incoming voice stays on main.
pub(crate) const INTERVIEW_TASK: &str = THREADS[1];
pub(crate) fn interview_read() -> Option<State> {
    ACTIVE.with_borrow_mut(|state| {
        let chat = state.as_mut()?;
        if chat.selected != 0 { return None; }
        let mut host = chat.host()?;
        let reader = View::bind(&mut host, scope(INTERVIEW_TASK, "transcript.read")).ok()?;
        let data = reader.transcript(&mut host).ok()??;
        if chat_mode().starts_with("agent-") && data.phase() != pawko_album::interview::Phase::Accepting {
            return None;
        }
        let texts = ["合成访谈第一段", "合成访谈第二段", "合成访谈第三段"];
        for (i, event) in data.events().iter().enumerate() {
            let n = i as u64 + 1;
            if event.order != n || event.source_order != n || event.stream != "synthetic-interview"
                || event.id != format!("iv-{n}") || texts.get(i).copied() != Some(event.text.as_str()) { return None; }
        }
        Some((data.revision(), data.events().len(), data.phase() == pawko_album::interview::Phase::Paused))
    })
}

// NativeVault has a single-writer directory lock. Lend it for one synchronous
// command, then reopen and check the primary conversation under the original grant.
fn interview_turn<R>(call: impl FnOnce() -> Option<R>) -> Option<R> {
    ACTIVE.with_borrow_mut(|state| {
        let chat = state.as_mut()?;
        if chat.selected != 0 || chat.recording.is_some() { return None; }
        drop(chat.vault.take()?);
        let result = call();
        chat.vault = Some(installation()?);
        let mut host = chat.host()?;
        let main = View::bind(&mut host, scope(THREADS[0], "conversation.read")).ok()?.read(&mut host).ok()?;
        if !main.active || main.version <= chat.version { return None; }
        chat.version = main.version;
        result
    })
}

fn execute_input(chat: &mut Chat, segment: Option<(u64, &str)>) -> Option<State> {
    use pawko_album::interview::Phase;
    let version = chat.version;
    let mut host = chat.host()?;
    let id = INTERVIEW_TASK;
    let reader = View::bind(&mut host, scope(id, "transcript.read")).ok()?;
    let writer = View::bind(&mut host, scope(id, "transcript.write")).ok()?;
    let next = if matches!(segment, Some((1, _))) {
        View::bind(&mut host, scope(id, "conversation.edit")).ok()?
            .apply(&mut host, version, Change::Create { origin: None }).ok()?
    } else { version };
    let event_id;
    let input = if let Some((order, text)) = segment {
        event_id = format!("iv-{order}");
        Speech::Append { id: &event_id, stream: "synthetic-interview", source_order: order, text }
    } else { Speech::Phase(Phase::Paused) };
    let result = writer.record(&mut host, next, input);
    if matches!(segment, Some((3, _))) && chat_mode() == "voice-interview" {
        if result != Err(Error::Denied) { return None; }
    } else {
        result.ok()?;
    }
    let data = reader.transcript(&mut host).ok()??;
    Some((data.revision(), data.events().len(), data.phase() == Phase::Paused))
}

// Same signed test executable, headless role. The owner gives it only the
// synthetic authority socket and a private, ordered input/result channel.
use std::{
    net::Shutdown,
    os::fd::OwnedFd,
    process::{Child, Command, Stdio},
    time::Duration,
};

fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis()
}

type State = (u64, usize, bool);
type Receipt = (String, u64, State, u32);

fn send(io: &mut UnixStream, msg: &Value) -> Option<()> {
    let data = serde_json::to_vec(msg).ok()?;
    io.write_all(&u16::try_from(data.len()).ok()?.to_be_bytes()).ok()?;
    io.write_all(&data).ok()
}
fn receive(io: &mut UnixStream) -> Option<Value> {
    let mut header = [0; 2];
    io.read_exact(&mut header).ok()?;
    let mut frame = [0; 512];
    let slice = frame.get_mut(..usize::from(u16::from_be_bytes(header)))?;
    io.read_exact(slice).ok()?;
    serde_json::from_slice(slice).ok()
}

fn chat_mode() -> String {
    std::env::var("PAWKO_M02_PHASE").unwrap_or_default()
}

fn executor() -> Option<()> {
    let handoff = chat_mode() == "agent-switch";
    let segment_limit = if handoff { 3 } else { 2 };
    // fd 1 is the test controller's already initialized authority, not a log.
    let authority = unsafe { UnixStream::from_raw_fd(1) };
    let mut link = unsafe { UnixStream::from_raw_fd(0) };
    let timeout = Some(Duration::from_secs(10));
    link.set_read_timeout(timeout).ok()?;
    authority.peer_addr().ok()?;
    link.peer_addr().ok()?;
    BROKER.set((Anchor(Mutex::new(authority)), [0; 2])).ok()?;
    let pid = std::process::id();
    let mut expected = 0;
    loop {
        let request = receive(&mut link)?;
        let (op, task, version, text): (String, String, u64, String) = serde_json::from_value(request).ok()?;
        if task != INTERVIEW_TASK || version != expected { return None; }
        let result = {
            if op == "pause" {
                // The dispatcher can exercise other work while this fence is held.
                send(&mut link, &json!(["queued", &task, version]))?;
                if receive(&mut link)? != json!("drain") { return None; }
            }
            let mut chat = Chat::open(false)?;
            match op.as_str() {
                "segment" if expected < segment_limit => execute_input(&mut chat, Some((expected + 1, &text)))?,
                "pause" if !handoff && expected == 2 => {
                    // This FIFO is the only input. Close it before committing intent or reporting success.
                    link.shutdown(Shutdown::Read).ok()?;
                    let stopped = execute_input(&mut chat, None)?;
                    if stopped != (version + 1, 2, true) { return None; }
                    drop(chat);
                    if execute_input(&mut Chat::open(false)?, Some((3, "合成迟到转写")))? != stopped { return None; }
                    stopped
                }
                _ => return None,
            }
        };
        eprintln!("NATIVE_M05_WORKER {}", json!({"pid":pid, "parent":unsafe { libc::getppid() },
            "op":op, "task":task, "base":version, "result":result, "input_closed":op=="pause",
            "blocked":u8::from(op=="pause"), "unix_ms":stamp()}));
        send(&mut link, &json!((task, version, result, pid)))?;
        if op == "pause" || (handoff && result.0 == 3) { return Some(()); }
        expected = result.0;
    }
}

#[no_mangle]
pub extern "C" fn pawko_m05_executor() -> i32 {
    if matches!(chat_mode().as_str(), "voice-interview" | "agent-switch") && executor().is_some() { 0 } else { 2 }
}

pub(crate) struct InterviewWorker {
    process: Child,
    io: UnixStream,
    receipt: Option<Receipt>,
}

impl InterviewWorker {
    pub(crate) fn launch() -> Option<Self> {
        use std::os::fd::AsRawFd;
        let (io, input) = UnixStream::pair().ok()?;
        // A post-exit enqueue must report EPIPE, not signal the AppKit process.
        let one: libc::c_int = 1;
        if unsafe { libc::setsockopt(io.as_raw_fd(), libc::SOL_SOCKET, libc::SO_NOSIGPIPE,
            (&one as *const libc::c_int).cast(), std::mem::size_of_val(&one) as _) } != 0 { return None; }
        let limit = Some(Duration::from_secs(8));
        io.set_read_timeout(limit).ok()?;
        io.set_write_timeout(limit).ok()?;
        let (anchor, _) = broker()?;
        let authority = anchor.0.lock().ok()?.try_clone().ok()?;
        let mut command = Command::new(std::env::current_exe().ok()?);
        command.arg("--m05-executor")
            .stdin(Stdio::from(OwnedFd::from(input)))
            .stdout(Stdio::from(OwnedFd::from(authority)));
        // The worker child is a fresh process; when the host holds an unlocked
        // mock session it hands that unlocked generation to the child it
        // spawned. A directly launched helper gets no token and stays locked.
        if let Some(generation) = crate::host_session::generation() {
            command.env("PAWKO_HOST_SESSION_INHERIT", generation.to_string());
        }
        let process = command.spawn().ok()?;
        println!("NATIVE_M05_SPAWN parent={} child={} unix_ms={}", std::process::id(), process.id(), stamp());
        Some(Self { process, io, receipt: None })
    }

    pub(crate) fn request(&mut self, version: u64) -> Option<()> {
        send(&mut self.io, &json!(["pause", INTERVIEW_TASK, version, ""]))?;
        (receive(&mut self.io)? == json!(["queued", INTERVIEW_TASK, version])).then_some(())
    }

    pub(crate) fn turn(&mut self, version: u64, text: Option<&str>) -> Option<State> {
        let (id, prior, data, pid): Receipt = interview_turn(|| {
            let request = if let Some(text) = text { json!(["segment", INTERVIEW_TASK, version, text]) } else { json!("drain") };
            send(&mut self.io, &request)?;
            serde_json::from_value(receive(&mut self.io)?).ok()
        })?;
        if pid != self.process.id() || id != INTERVIEW_TASK || prior != version ||
            data != interview_read()? || data.0 != version.checked_add(1)? { return None; }
        if text.is_none() || (chat_mode() == "agent-switch" && data.0 == 3) {
            if !self.process.wait().ok()?.success() || data.2 != text.is_none() { return None; }
            println!("NATIVE_M05_REAP child={pid} status=0 unix_ms={}", stamp());
            if text.is_none() { self.receipt = Some((id, prior, data, pid)); }
        }
        Some(data)
    }

    pub(crate) fn reject_late(&mut self) -> Option<()> {
        // Check a real post-delivery enqueue, then probe the durable write fence independently.
        if self.process.try_wait().ok()??.success() &&
            send(&mut self.io, &json!(["segment", INTERVIEW_TASK, 3, "合成迟到转写"])).is_none() {
            let prior = interview_read()?;
            return ACTIVE.with_borrow_mut(|slot| {
                let current = execute_input(slot.as_mut()?, Some((3, "合成迟到转写")))?;
                (prior == current && current.2).then_some(())
            });
        }
        None
    }

    pub(crate) fn receipt(&self, event: &str) -> Option<(&str, u64, State, u32)> {
        let (id, base, state, pid) = self.receipt.as_ref()?;
        // Only negative cases alter the transport envelope of the completed job.
        let task = if event == "wrong" { "map" } else { id };
        let version = if event == "stale" { base.checked_sub(1)? } else { *base };
        Some((task, version, *state, *pid))
    }
}
impl Drop for InterviewWorker {
    fn drop(&mut self) {
        if self.process.try_wait().ok().flatten().is_none() {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}
pub fn invalidate() {
    ACTIVE.with_borrow_mut(|state| *state = None);
}

#[no_mangle]
pub unsafe extern "C" fn pawko_desktop_chat(
    op: *const c_char,
    generation: u64,
    value: *const c_char,
    out: *mut u8,
    capacity: usize,
) -> usize {
    if op.is_null() || value.is_null() || out.is_null() {
        return 0;
    }
    let (Ok(op), Ok(value)) = (
        unsafe { CStr::from_ptr(op) }.to_str(),
        unsafe { CStr::from_ptr(value) }.to_str(),
    ) else {
        return 0;
    };
    ACTIVE.with_borrow_mut(|state| {
        let Some(chat) = state.as_mut() else { return 0 };
        if !chat.accepts(op, generation) {
            return 0;
        }
        let bytes = chat
            .apply(op, value)
            .and_then(|page| serde_json::to_vec(&page).ok());
        let Some(bytes) = bytes.filter(|b| b.len() <= capacity) else {
            *state = None;
            return 0;
        };
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
        bytes.len()
    })
}

// Models an external queue which may still deliver a token after invalidation.
static PENDING: Mutex<Option<u64>> = Mutex::new(None);
#[no_mangle]
pub extern "C" fn pawko_desktop_chat_test(event: u32) -> bool {
    ACTIVE.with_borrow_mut(|state| control(state, event).is_some())
}
fn control(state: &mut Option<Chat>, event: u32) -> Option<()> {
    if event == 0 {
        *state = None;
        static FIRST: OnceLock<()> = OnceLock::new();
        let initial = FIRST.set(()).is_ok();
        *state = Chat::open(initial);
        return state.as_ref().map(|_| ());
    }
    let chat = state.as_mut()?;
    match event {
        1 => {
            let mut slot = PENDING.lock().ok()?;
            if slot.is_some() {
                return None;
            }
            *slot = Some(chat.begin()?);
        }
        2 => chat.finish(PENDING.lock().ok()?.take()?)?,
        3 => chat.policy.revoke_all(),
        4 => chat.authority.current_user = "second-isolated-user".into(),
        6 => {
            let (anchor, _) = broker()?;
            let mut pipe = anchor.0.lock().ok()?;
            pipe.write_all(b"T").ok()?;
            pipe.write_all(&chat.generation.to_be_bytes()).ok()?;
            pipe.write_all(&chat.recording.as_ref()?.0.to_be_bytes())
                .ok()?;
            accepted(&mut pipe).ok()?;
        }
        8 => {
            let (anchor, _) = broker()?;
            let mut pipe = anchor.0.lock().ok()?;
            pipe.write_all(b"F").ok()?;
            accepted(&mut pipe).ok()?;
        }
        7 => {
            let [old, late] = broker()?.1;
            if old == 0
                || late == 0
                || ["view", "draft", "send", "select", "split"]
                    .iter()
                    .any(|op| chat.accepts(op, old))
                || chat.finish(late).is_some()
            {
                return None;
            }
        }
        _ => return None,
    }
    Some(())
}
