//! Main-thread native editor bridge. NSH receives the projection, never grants or drafts.
use pawko_album::{
    interview::{Interview, Store},
    policy::{Policy, Scope},
    session::{Authority, Session},
};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CStr},
    ptr,
    sync::{atomic::Ordering, Mutex},
};

struct Thread {
    id: String,
    title: String,
    draft: String,
    transcript: Interview,
    read: Scope,
    origin: Option<String>,
}

struct Chat<A> {
    authority: A,
    session: Session,
    scope: Scope,
    policy: Policy,
    threads: Vec<Thread>,
    selected: usize,
    pending: Option<(u64, usize)>,
    generation: u64,
    store: fn() -> Box<dyn Store>,
}

impl<A: Authority> Chat<A> {
    fn check(&mut self) -> Option<()> {
        self.session
            .recheck(&mut self.authority, &self.scope)
            .ok()?;
        self.policy.authorize(&self.scope)?;
        Some(())
    }

    fn add(&mut self, id: String, title: String, origin: Option<String>) -> Option<()> {
        let mut write = self.scope.clone();
        write.page = "interview".into();
        write.task = id.clone();
        write.action = "transcript.write".into();
        let transcript = Interview::open(&self.policy, write.clone(), (self.store)()).ok()?;
        write.action = "transcript.read".into();
        self.policy.authorize(&write)?;
        self.threads.push(Thread {
            id,
            title,
            origin,
            read: write,
            transcript,
            draft: String::new(),
        });
        Some(())
    }

    fn append(&self, index: usize, stream: &str, text: &str) -> Option<()> {
        let thread = self.threads.get(index)?;
        let transcript = thread
            .transcript
            .transcript(&self.policy, &thread.read)
            .ok()?;
        let n = transcript
            .events()
            .iter()
            .filter(|e| e.stream == stream)
            .count()
            + 1;
        thread
            .transcript
            .append(
                &self.policy,
                &format!("{stream}-{n}"),
                stream,
                n as u64,
                text,
            )
            .ok()?;
        Some(())
    }

    // Platform producers keep the ticket outside the page. A session invalidation drops it.
    #[allow(dead_code)]
    fn begin_transcript(&mut self) -> Option<u64> {
        self.check()?;
        if self.pending.is_some() {
            return None;
        }
        let ticket = crate::NEXT.fetch_add(1, Ordering::Relaxed);
        self.pending = Some((ticket, self.selected));
        Some(ticket)
    }

    #[allow(dead_code)]
    fn finish_transcript(&mut self, ticket: u64, text: &str) -> Option<()> {
        self.check()?;
        let (expected, origin) = self.pending?;
        if ticket != expected {
            return None;
        }
        self.pending = None;
        self.append(origin, "voice", text)
    }

    fn apply(&mut self, op: &str, generation: u64, value: &str) -> Option<Value> {
        if op != "view" && generation != self.generation {
            return None;
        }
        let current = self.selected;
        match op {
            "view" => {}
            "draft" if value.len() <= 4096 => self.threads[current].draft = value.into(),
            "send" if value == self.threads[current].draft && !value.trim().is_empty() => {
                self.append(current, "text", value)?;
                self.threads[current].draft.clear();
            }
            "select" => {
                self.selected = self.threads.iter().position(|t| t.id == value)?;
            }
            "split" if current == 0 && self.threads.len() < 32 => {
                let main = &self.threads[0];
                let transcript = main.transcript.transcript(&self.policy, &main.read).ok()?;
                let source = transcript.events().last()?;
                if source.id != value {
                    return None;
                }
                let index = self.threads.len();
                self.add(
                    format!("sub-{index}"),
                    format!("子任务 {index}"),
                    Some(source.id.clone()),
                )?;
                self.selected = index;
            }
            _ => return None,
        }
        if matches!(op, "select" | "split" | "send") {
            self.generation = crate::NEXT.fetch_add(1, Ordering::Relaxed);
        }
        self.snapshot()
    }

    fn snapshot(&self) -> Option<Value> {
        let current = &self.threads[self.selected];
        let transcript = current
            .transcript
            .transcript(&self.policy, &current.read)
            .ok()?;
        let mut lines = Vec::new();
        if let Some(id) = &current.origin {
            let main = &self.threads[0];
            let source = main.transcript.transcript(&self.policy, &main.read).ok()?;
            lines.push(format!(
                "主对话原话：{}",
                source.events().iter().find(|e| &e.id == id)?.text
            ));
        }
        lines.extend(transcript.events().iter().map(|e| e.text.clone()));
        let sessions: Vec<_> = self
            .threads
            .iter()
            .map(|t| json!({"id":t.id,"title":t.title}))
            .collect();
        let split = if self.selected == 0 && self.threads.len() < 32 {
            transcript.events().last().map(|e| &e.id)
        } else {
            None
        };
        Some(
            json!({"generation":self.generation.to_string(),"current":current.id,"title":current.title,
            "history":lines.join("\n"),"sessions":sessions,"draft":current.draft,"split":split}),
        )
    }
}

// No production identity or protected store yet. Only the isolated test binary can bind.
struct Provider(Box<dyn Authority + Send>);
impl Authority for Provider {
    fn current(&mut self, scope: &Scope) -> Option<pawko_album::session::Evidence> {
        self.0.current(scope)
    }
}
static ACTIVE: Mutex<Option<Chat<Provider>>> = Mutex::new(None);
pub fn invalidate() {
    if let Ok(mut state) = ACTIVE.lock() {
        *state = None;
    }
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
    let Ok(mut state) = ACTIVE.lock() else {
        return 0;
    };
    let Some(chat) = state.as_mut() else {
        return 0;
    };
    if chat.check().is_none() {
        *state = None;
        return 0;
    }
    let Some(snapshot) = chat.apply(op, generation, value) else {
        return 0;
    };
    let Ok(bytes) = serde_json::to_vec(&snapshot) else {
        return 0;
    };
    if bytes.len() > capacity {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    bytes.len()
}

#[cfg(feature = "desktop-view-test")]
mod fixture {
    use super::*;
    use pawko_album::{interview::Transcript, session::Evidence};
    #[derive(Default)]
    struct Memory(Option<Transcript>);
    impl Store for Memory {
        fn load(&mut self) -> Result<Option<Transcript>, ()> {
            Ok(self.0.clone())
        }
        fn commit(&mut self, expected: u64, next: &Transcript) -> Result<(), ()> {
            if self.0.as_ref().map_or(0, Transcript::revision) != expected {
                return Err(());
            }
            self.0 = Some(next.clone());
            Ok(())
        }
    }
    struct TestSession(Evidence);
    impl Authority for TestSession {
        fn current(&mut self, s: &Scope) -> Option<Evidence> {
            (s == &self.0.scope).then(|| self.0.clone())
        }
    }
    fn open(user: &str) -> Option<Chat<Provider>> {
        let scope = Scope {
            user: user.into(),
            device: "isolated-mac".into(),
            page: "conversation".into(),
            action: "conversation.edit".into(),
            task: "main".into(),
            resource: "isolated-session".into(),
        };
        let mut authority = Provider(Box::new(TestSession(Evidence {
            scope: scope.clone(),
            session_id: "m03-local".into(),
            grant_id: "chat-only".into(),
            grant_source: "isolated".into(),
            grant_generation: 1,
            now: 1,
            expires_at: 10,
            checkpoint_version: 1,
            trusted_version: 1,
        })));
        let session = Session::bind(&mut authority, &scope).ok()?;
        let mut policy = Policy::default();
        policy.grant(scope.clone());
        for task in ["main", "sub-1", "sub-2"] {
            for action in ["transcript.read", "transcript.write"] {
                policy.grant(Scope {
                    page: "interview".into(),
                    task: task.into(),
                    action: action.into(),
                    ..scope.clone()
                });
            }
        }
        let mut chat = Chat {
            scope,
            session,
            policy,
            authority,
            selected: 0,
            threads: vec![],
            pending: None,
            generation: crate::NEXT.fetch_add(1, Ordering::Relaxed),
            store: || Box::new(Memory::default()),
        };
        chat.add("main".into(), "主对话".into(), None)?;
        Some(chat)
    }

    // Capture the originating main conversation before browsing, never the visible task.
    static PENDING: Mutex<Option<u64>> = Mutex::new(None);
    #[no_mangle]
    pub extern "C" fn pawko_desktop_chat_test(event: u32) -> bool {
        let Ok(mut state) = ACTIVE.lock() else {
            return false;
        };
        if event == 0 {
            *state = open("synthetic-chat-user");
            return state.is_some();
        }
        let Some(chat) = state.as_mut() else {
            return false;
        };
        match event {
            1 => {
                let Ok(mut pending) = PENDING.lock() else {
                    return false;
                };
                if pending.is_some() {
                    return false;
                }
                *pending = chat.begin_transcript();
                pending.is_some()
            }
            2 => {
                let Some(ticket) = PENDING.lock().ok().and_then(|mut p| p.take()) else {
                    return false;
                };
                chat.finish_transcript(ticket, "合成迟到转写").is_some()
            }
            3 => {
                chat.policy.revoke_all();
                true
            }
            4 => {
                *state = open("synthetic-other-user");
                state.is_some()
            }
            _ => false,
        }
    }
}
