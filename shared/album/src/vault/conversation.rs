//! Experimental native M03 store. One locked, encrypted book per user and device.
//! The trusted host holds its session lock through the call and delivery to the bound view.
//!
//! The host supplies the authenticated scope, credentials, and independently protected
//! book anchor. Two open editors must present the version they actually displayed.
//! ```no_run
//! use pawko_album::{policy::Scope, session::Authority, vault::conversation::{Change, Error, Host, View}};
//! fn submit(host: &mut Host<'_, impl Authority>, edit: Scope, expected: u64, id: &str)
//!     -> Result<u64, Error>
//! {
//!     let view = View::bind(host, edit)?;
//!     view.apply(host, expected, Change::Send { message_id: id })
//! }
//! ```
pub use super::task_index::{Head, HeadReader, HeadStore};
use super::{NativeVault, Zeroizing};
use crate::{
    interview::{Interview, Phase, Store, Transcript},
    policy::{Permit, Policy, Scope},
    session::{Authority, Session},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    io,
    sync::{Arc, OnceLock},
};

const NAME: &str = "conversations_v1";
const LIMIT: usize = 8 * 1024 * 1024;
const MAX_VERSION: u64 = 9_007_199_254_740_991;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Missing,
    Invalid,
    Conflict,
    /// Protection is missing, inconsistent, pending or unavailable. Never infer empty.
    Unavailable,
    /// A persistent change may already have happened. Reopen and inspect before retry.
    Unknown,
}
type Result<T> = std::result::Result<T, Error>;

/// Native trust boundary. The head is a separately protected CAS slot for the entire book.
/// Its key is independent of task metadata. None is allowed only for proven first creation.
pub struct Host<'a, A: Authority> {
    pub vault: &'a NativeVault,
    pub policy: &'a Policy,
    pub authority: &'a mut A,
    pub heads: &'a dyn HeadStore,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Original {
    pub conversation: String,
    pub message_id: String,
}

pub struct Page {
    pub version: u64,
    pub active: bool,
    pub draft: String,
    pub original_refs: Vec<Original>,
    pub messages: Vec<Message>,
}

pub enum Change<'a> {
    Create { origin: Option<(&'a View, &'a str)> },
    Select,
    Draft(&'a str),
    Send { message_id: &'a str },
}

pub enum Speech<'a> {
    Append {
        id: &'a str,
        stream: &'a str,
        source_order: u64,
        text: &'a str,
    },
    Phase(Phase),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Conversation {
    id: String,
    resource: String,
    draft: String,
    original_refs: Vec<Original>,
    messages: Vec<Message>,
    transcript: Option<Transcript>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    version: u64,
    active: String,
    conversations: Vec<Conversation>,
}

fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 256 && !s.contains('\0')
}

impl Book {
    fn get(&self, scope: &Scope) -> Result<&Conversation> {
        let item = self
            .conversations
            .iter()
            .find(|c| c.id == scope.task)
            .ok_or(Error::Missing)?;
        if item.resource != scope.resource {
            return Err(Error::Denied);
        }
        Ok(item)
    }
    fn valid(&self, scope: &Scope) -> bool {
        use std::collections::HashSet;
        let mut ids = HashSet::new();
        let mut originals = HashSet::new();
        if self.conversations.is_empty()
            || self.conversations.len() > 256
            || self.version == 0
            || self.version > MAX_VERSION
        {
            return false;
        }
        for c in &self.conversations {
            if !label(&c.id)
                || !label(&c.resource)
                || !ids.insert(&c.id)
                || c.draft.len() > 16384
                || c.messages.len() > 4096
                || c.original_refs.len() > 1
            {
                return false;
            }
            if !c
                .original_refs
                .iter()
                .all(|r| originals.contains(&(&r.conversation, &r.message_id)))
            {
                return false;
            }
            for message in &c.messages {
                if !label(&message.id)
                    || message.text.trim().is_empty()
                    || message.text.len() > 16384
                    || !originals.insert((&c.id, &message.id))
                {
                    return false;
                }
            }
            if let Some(t) = &c.transcript {
                let mut bound = scope.clone();
                bound.task = c.id.clone();
                bound.resource = c.resource.clone();
                if !t.bound_to(&bound) {
                    return false;
                }
            }
        }
        ids.contains(&self.active)
    }
}

struct Grant {
    scope: Scope,
    permit: Permit,
    session: Session,
}
/// Bind once when the trusted host creates a view or starts a recording.
/// The scope must come from the host's authenticated mapping, never from a page.
pub struct View {
    grants: Vec<Grant>,
    ambiguous: Cell<bool>,
}

impl View {
    /// A conversation edit view needs read plus edit. An interview additionally
    /// needs its specific transcript grant. The action selects one point of use.
    pub fn bind(host: &mut Host<'_, impl Authority>, scope: Scope) -> Result<Self> {
        if scope.user != host.vault.owner
            || scope.device != host.vault.device
            || ![&scope.task, &scope.resource].iter().all(|s| label(s))
        {
            return Err(Error::Denied);
        }
        let mut read = scope.clone();
        read.page = "conversation".into();
        read.action = "conversation.read".into();
        let mut edit = read.clone();
        edit.action = "conversation.edit".into();
        let scopes = match (scope.page.as_str(), scope.action.as_str()) {
            ("conversation", "conversation.read") => vec![read],
            ("conversation", "conversation.edit") => vec![read, edit],
            ("interview", "transcript.read") => vec![read, scope],
            ("interview", "transcript.write") => vec![read, edit, scope],
            _ => return Err(Error::Denied),
        };
        let mut grants = Vec::new();
        for scope in scopes {
            let permit = host.policy.authorize(&scope).ok_or(Error::Denied)?;
            let session = Session::bind(host.authority, &scope).map_err(|_| Error::Denied)?;
            grants.push(Grant {
                scope,
                permit,
                session,
            });
        }
        let result = Self {
            grants,
            ambiguous: Cell::new(false),
        };
        result.check(host)?;
        Ok(result)
    }

    fn scope(&self) -> &Scope {
        &self.grants.last().unwrap().scope
    }

    fn check(&self, host: &mut Host<'_, impl Authority>) -> Result<()> {
        let scope = self.scope();
        if self.ambiguous.get() {
            return Err(Error::Unknown);
        }
        if scope.user != host.vault.owner
            || scope.device != host.vault.device
            || !host.vault.current()
        {
            return Err(Error::Denied);
        }
        for g in &self.grants {
            if !self.grants[0].session.same_login(&g.session)
                || !host.policy.current(&g.permit, &g.scope)
            {
                return Err(Error::Denied);
            }
            g.session
                .recheck(host.authority, &g.scope)
                .map_err(|_| Error::Denied)?;
        }
        Ok(())
    }

    // Every conversation shares one cursor and one independent publication fence.
    fn anchor(&self) -> Scope {
        Scope {
            user: self.scope().user.clone(),
            device: self.scope().device.clone(),
            page: "conversation".into(),
            action: "snapshot.head".into(),
            task: "workspace".into(),
            resource: NAME.into(),
        }
    }

    fn load(&self, host: &mut Host<'_, impl Authority>) -> Result<(Head, Book)> {
        self.check(host)?;
        let Some(
            head @ Head::Current {
                version: 1..,
                digest,
            },
        ) = host
            .heads
            .load(&self.anchor())
            .map_err(|_| Error::Unavailable)?
        else {
            return Err(Error::Unavailable);
        };
        let data = host.vault.read(NAME).map_err(|_| Error::Unavailable)?;
        if data.len() > LIMIT + 32 || Sha256::digest(&data).as_slice() != digest {
            return Err(Error::Unavailable);
        }
        let plain = Zeroizing::new(
            host.vault
                .unseal(NAME, &data)
                .map_err(|_| Error::Unavailable)?,
        );
        let book: Book = serde_json::from_slice(&plain).map_err(|_| Error::Unavailable)?;
        if !book.valid(self.scope())
            || !matches!(head, Head::Current { version, .. } if version == book.version)
            || host.heads.load(&self.anchor()) != Ok(Some(head.clone()))
        {
            return Err(Error::Unavailable);
        }
        self.check(host)?;
        Ok((head, book))
    }

    pub fn read(&self, host: &mut Host<'_, impl Authority>) -> Result<Page> {
        let (_, book) = self.load(host)?;
        let entry = book.get(self.scope())?;
        Ok(Page {
            version: book.version,
            active: book.active == entry.id,
            draft: entry.draft.clone(),
            original_refs: entry.original_refs.clone(),
            messages: entry.messages.clone(),
        })
    }

    pub fn transcript(&self, host: &mut Host<'_, impl Authority>) -> Result<Option<Transcript>> {
        if self.scope().action != "transcript.read" {
            return Err(Error::Denied);
        }
        let (_, book) = self.load(host)?;
        Ok(book.get(self.scope())?.transcript.clone())
    }

    /// First creation also creates the first, active conversation. Never auto-initialize on open.
    pub fn initialize(&self, host: &mut Host<'_, impl Authority>) -> Result<u64> {
        self.check(host)?;
        if self.scope().action != "conversation.edit" {
            return Err(Error::Denied);
        }
        if host.heads.load(&self.anchor()) != Ok(None)
            || host.vault.read(NAME).err().map(|e| e.kind()) != Some(io::ErrorKind::NotFound)
        {
            return Err(Error::Unavailable);
        }
        self.publish(
            host,
            None,
            Book {
                version: 0,
                active: self.scope().task.clone(),
                conversations: vec![self.empty(vec![])],
            },
            None,
        )
    }

    fn empty(&self, original_refs: Vec<Original>) -> Conversation {
        Conversation {
            id: self.scope().task.clone(),
            resource: self.scope().resource.clone(),
            draft: String::new(),
            original_refs,
            messages: Vec::new(),
            transcript: None,
        }
    }

    /// Supply the version captured before editing. A stale send must never pick up a newer draft.
    pub fn apply(
        &self,
        host: &mut Host<'_, impl Authority>,
        expected: u64,
        change: Change<'_>,
    ) -> Result<u64> {
        if self.scope().action != "conversation.edit" {
            return Err(Error::Denied);
        }
        self.check(host)?;
        let source = match change {
            Change::Create {
                origin: Some((view, _)),
            } => Some(view),
            _ => None,
        };
        if let Some(view) = source {
            view.check(host)?;
            if !self.grants[0].session.same_login(&view.grants[0].session) {
                return Err(Error::Denied);
            }
        }
        let (head, mut book) = self.load(host)?;
        if expected != book.version {
            return Err(Error::Conflict);
        }
        let scope = self.scope();
        if let Change::Create { origin } = change {
            if book.conversations.iter().any(|c| c.id == scope.task) {
                return Err(Error::Conflict);
            }
            let mut refs = Vec::new();
            if let Some((view, id)) = origin {
                let previous = book.get(view.scope())?;
                if !previous.messages.iter().any(|m| m.id == id) {
                    return Err(Error::Missing);
                }
                refs.push(Original {
                    conversation: previous.id.clone(),
                    message_id: id.into(),
                });
            }
            book.conversations.push(self.empty(refs));
        } else {
            book.get(scope)?;
            if matches!(change, Change::Select) {
                book.active = scope.task.clone();
            } else {
                if book.active != scope.task {
                    return Err(Error::Conflict);
                }
                let entry = book
                    .conversations
                    .iter_mut()
                    .find(|e| e.id == scope.task)
                    .unwrap();
                match change {
                    Change::Draft(draft) => {
                        if draft.len() > 16384 {
                            return Err(Error::Invalid);
                        }
                        entry.draft = draft.into();
                    }
                    Change::Send { message_id } => {
                        if !label(message_id) || entry.draft.trim().is_empty() {
                            return Err(Error::Invalid);
                        }
                        if entry.messages.iter().any(|m| m.id == message_id) {
                            return Err(Error::Conflict);
                        }
                        entry.messages.push(Message {
                            id: message_id.to_owned(),
                            text: std::mem::take(&mut entry.draft),
                        });
                    }
                    _ => unreachable!(),
                }
            }
        }
        self.publish(host, Some(&head), book, source)
    }

    /// A late segment belongs to the recording's original scope even after the user changes tabs.
    pub fn record(
        &self,
        host: &mut Host<'_, impl Authority>,
        expected: u64,
        action: Speech<'_>,
    ) -> Result<u64> {
        if self.scope().action != "transcript.write" {
            return Err(Error::Denied);
        }
        let (head, mut book) = self.load(host)?;
        if expected != book.version {
            return Err(Error::Conflict);
        }
        let entry = book
            .conversations
            .iter_mut()
            .find(|e| e.id == self.scope().task)
            .ok_or(Error::Missing)?;
        if entry.resource != self.scope().resource {
            return Err(Error::Denied);
        }
        let next = Arc::new(OnceLock::new());
        let store = Staged {
            revision: entry.transcript.as_ref().map_or(0, Transcript::revision),
            previous: entry.transcript.take(),
            next: next.clone(),
        };
        let interview = Interview::open(host.policy, self.scope().clone(), Box::new(store))
            .map_err(Error::from)?;
        match action {
            Speech::Append {
                id,
                stream,
                source_order,
                text,
            } => {
                interview
                    .append(host.policy, id, stream, source_order, text)
                    .map_err(Error::from)?;
            }
            Speech::Phase(phase) => interview
                .set_phase(host.policy, phase)
                .map_err(Error::from)?,
        }
        drop(interview);
        let Some(committed) = next.get() else {
            self.check(host)?;
            return Ok(expected);
        };
        entry.transcript = Some(committed.clone());
        self.publish(host, Some(&head), book, None)
    }

    fn publish(
        &self,
        host: &mut Host<'_, impl Authority>,
        previous: Option<&Head>,
        mut book: Book,
        source: Option<&View>,
    ) -> Result<u64> {
        let version = book.version.checked_add(1).ok_or(Error::Invalid)?;
        book.version = version;
        if !book.valid(self.scope()) {
            return Err(Error::Invalid);
        }
        let plain = Zeroizing::new(serde_json::to_vec(&book).map_err(|_| Error::Invalid)?);
        if plain.len() > LIMIT {
            return Err(Error::Invalid);
        }
        let data = host
            .vault
            .seal(NAME, &plain)
            .map_err(|_| Error::Unavailable)?;
        let anchor = self.anchor();
        let check = |host: &mut Host<'_, _>| {
            self.check(host)?;
            if let Some(view) = source {
                view.check(host)?;
            }
            Ok::<(), Error>(())
        };
        check(host)?;
        let pending = Head::Pending { version };
        let heads = host.heads;
        // The first CAS itself can lose its acknowledgement. Retire this view on uncertainty.
        let mut publish = || -> Result<u64> {
            heads
                .advance(&anchor, previous, &pending)
                .map_err(|_| Error::Unknown)?;
            if heads.load(&anchor) != Ok(Some(pending.clone())) {
                return Err(Error::Unknown);
            }
            check(host).map_err(|_| Error::Unknown)?;
            host.vault
                .replace(NAME, &data)
                .map_err(|_| Error::Unknown)?;
            let done = Head::Current {
                version,
                digest: Sha256::digest(&data).into(),
            };
            if heads.load(&anchor) != Ok(Some(pending.clone()))
                || host.vault.read(NAME).ok().as_ref() != Some(&data)
            {
                return Err(Error::Unknown);
            }
            check(host).map_err(|_| Error::Unknown)?;
            heads
                .advance(&anchor, Some(&pending), &done)
                .map_err(|_| Error::Unknown)?;
            if heads.load(&anchor) != Ok(Some(done)) {
                return Err(Error::Unknown);
            }
            check(host).map_err(|_| Error::Unknown)?;
            Ok(version)
        };
        let outcome = publish();
        if outcome.is_err() {
            self.ambiguous.set(true);
        }
        outcome
    }
}

/// Interview is transaction-local. No success leaves the host before the encrypted book CAS.
struct Staged {
    revision: u64,
    previous: Option<Transcript>,
    next: Arc<OnceLock<Transcript>>,
}
impl Store for Staged {
    fn load(&mut self) -> std::result::Result<Option<Transcript>, ()> {
        Ok(self.previous.take())
    }
    fn commit(&mut self, expected: u64, next: &Transcript) -> std::result::Result<(), ()> {
        if expected != self.revision || next.revision() != expected.checked_add(1).ok_or(())? {
            return Err(());
        }
        self.next.set(next.clone()).map_err(|_| ())
    }
}
impl From<crate::interview::Error> for Error {
    fn from(e: crate::interview::Error) -> Self {
        use crate::interview::Error as I;
        match e {
            I::Denied => Error::Denied,
            I::Conflict => Error::Conflict,
            I::Invalid | I::OutOfOrder => Error::Invalid,
            I::Unknown | I::Blocked => Error::Unavailable,
        }
    }
}

#[cfg(test)]
mod tests;
