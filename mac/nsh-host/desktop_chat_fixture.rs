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
    let fd = unsafe { libc::fcntl(libc::STDIN_FILENO, libc::F_DUPFD_CLOEXEC, 3) };
    if fd < 0 {
        return None;
    }
    // The supervisor passes one connected Unix socket as stdin.
    // stdin is the private socket inherited from the test supervisor.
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
    vault: NativeVault,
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
            vault,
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
            vault: &self.vault,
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
            vault: &self.vault,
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
            vault: &self.vault,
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
// The synthetic executor is scoped to this child. Incoming voice remains on main.
pub(crate) const INTERVIEW_TASK: &str = THREADS[1];
pub(crate) fn interview_sample(op: &str) -> Option<(u64, usize, bool)> {
    use pawko_album::interview::Phase;
    ACTIVE.with_borrow_mut(|state| {
        let chat = state.as_mut()?;
        if chat.selected != 0 { return None; }
        let id = INTERVIEW_TASK;
        let version = chat.version;
        let mut host = chat.host()?;
        let reader = View::bind(&mut host, scope(id, "transcript.read")).ok()?;
        let writer = View::bind(&mut host, scope(id, "transcript.write")).ok()?;
        let next = if op == "begin" {
            View::bind(&mut host, scope(id, "conversation.edit")).ok()?
                .apply(&mut host, version, Change::Create { origin: None }).ok()?
        } else { version };
        let append = |n, id| Speech::Append {
            id,
            stream: "synthetic-interview", source_order: n, text: "合成访谈片段",
        };
        let committed = match op {
            "begin" => writer.record(&mut host, next, append(1, "iv-1")).ok()?,
            "barge" => writer.record(&mut host, next, append(2, "iv-2")).ok()?,
            "ack" => writer.record(&mut host, next, Speech::Phase(Phase::Paused)).ok()?,
            "late" => {
                if writer.record(&mut host, next, append(3, "iv-3")) != Err(Error::Denied) { return None; }
                next
            }
            "read" => next,
            _ => return None,
        };
        let data = reader.transcript(&mut host).ok()??;
        chat.version = committed;
        Some((data.revision(), data.events().len(), data.phase() == Phase::Paused))
    })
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
