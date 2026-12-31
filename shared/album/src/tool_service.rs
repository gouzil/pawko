//! Built-in-only synthetic replaceable tool execution service and switch timing.
//!
//! This module supplies two deterministic compiled-in tool implementations bound
//! to `tool.execute` at interface version 1. It never opens a network or cloud
//! connection, installs or loads third-party code, reads or writes real files,
//! invokes a shell or system API, performs real side effects or identifies
//! people. Tools, inputs, authorization, devices, storage and receipts are
//! synthetic fixtures; a trusted host owns real policy and any eventual wiring.

use crate::{
    policy::{Permit, Policy, Scope},
    services::{Capability, Registry, Service},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, io::Read};

pub const CAPABILITY: &str = "tool.execute";
pub const INTERFACE_VERSION: u32 = 1;
const BUILT_INS: [&str; 2] = ["synthetic-count", "synthetic-label"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolBinding {
    pub package: String,
    pub package_version: String,
    pub capability: String,
    pub interface_version: u32,
}

impl ToolBinding {
    pub fn supported(&self) -> bool {
        tool_binding(&self.package, &self.capability, self.interface_version).as_ref() == Some(self)
    }
}

/// Resolve a compiled-in tool package only when both the capability name and
/// interface version match the registered built-in declaration.
pub fn tool_binding(package: &str, capability: &str, interface_version: u32) -> Option<ToolBinding> {
    if capability != CAPABILITY || interface_version != INTERFACE_VERSION {
        return None;
    }
    let declared = Capability { name: CAPABILITY.into(), version: INTERFACE_VERSION };
    let mut registry = Registry::default();
    for name in BUILT_INS {
        registry
            .register(Service {
                package: name.into(),
                capability: declared.clone(),
                required: vec![],
                optional: vec![],
            })
            .expect("distinct built-in tool declarations");
    }
    let requested = Capability { name: capability.into(), version: interface_version };
    let bindings = HashMap::from([(declared.clone(), package.to_owned())]);
    let service = registry.resolve(&requested, &bindings).ok()?.pop()?;
    Some(ToolBinding {
        package: service.package,
        package_version: "1.0.0".into(),
        capability: service.capability.name,
        interface_version: service.capability.version,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinToolService {
    pub binding: ToolBinding,
    pub deterministic: bool,
    pub network: bool,
    pub real_filesystem: bool,
    pub real_system_side_effects: bool,
    pub identity_recognition: bool,
}

/// Metadata for both compiled-in synthetic tool implementations; reading it
/// never executes a tool, touches a file or system API, or grants permission.
pub fn built_in_tool_services() -> Vec<BuiltinToolService> {
    BUILT_INS
        .into_iter()
        .map(|name| BuiltinToolService {
            binding: tool_binding(name, CAPABILITY, INTERFACE_VERSION).expect("built-in tool declaration"),
            deterministic: true,
            network: false,
            real_filesystem: false,
            real_system_side_effects: false,
            identity_recognition: false,
        })
        .collect()
}

fn normalized(input: &str) -> Result<&str, Error> {
    let value = input.trim();
    if value.is_empty() || value.chars().count() > 1024 {
        return Err(Error::Invalid);
    }
    Ok(value)
}

/// Deterministic synthetic tool output. It only transforms supplied text and
/// has no filesystem, process, network, device or identity side effects.
pub fn execute_tool(binding: &ToolBinding, input: &str) -> Result<String, Error> {
    if !binding.supported() {
        return Err(Error::Invalid);
    }
    let value = normalized(input)?;
    Ok(match binding.package.as_str() {
        "synthetic-count" => {
            let chars = value.chars().count();
            let words = value.split_whitespace().count();
            format!("计数[字符={chars} 词={words}]")
        }
        "synthetic-label" => format!("标签[{}字]：{value}", value.chars().count()),
        _ => return Err(Error::Invalid),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    instance: [u8; 16],
    generation: u64,
    binding: ToolBinding,
}

impl Ticket {
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn binding(&self) -> &ToolBinding {
        &self.binding
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallTicket {
    instance: [u8; 16],
    generation: u64,
    sequence: u64,
    request: String,
    binding: ToolBinding,
}

impl CallTicket {
    pub fn request(&self) -> &str {
        &self.request
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopTicket {
    instance: [u8; 16],
    generation: u64,
    sequence: u64,
    request: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultReceipt {
    pub request: String,
    pub binding: ToolBinding,
    pub generation: u64,
    pub digest: String,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopReceipt {
    pub binding: ToolBinding,
    pub generation: u64,
    pub stop_generation: u64,
    pub request: String,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    pub receipt: ResultReceipt,
    pub output: String,
    pub transition: Transition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub receipt: StopReceipt,
    pub transition: Transition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transition {
    Active(Ticket),
    Waiting { stop: StopTicket, request: String, target: Option<String> },
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reconcile {
    NotFound,
    Found { digest: String },
    Mismatch,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Invalid,
    Busy,
    Stale,
    Duplicate,
    Blocked,
    Journal,
    Unknown,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClaimKind {
    Request,
    Event,
    Callback,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Claim {
    Fresh,
    Duplicate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Activated {
        generation: u64,
        binding: ToolBinding,
    },
    SwitchRequested {
        generation: u64,
        binding: ToolBinding,
        request: Option<String>,
        stop_sequence: Option<u64>,
    },
    CallStarted {
        generation: u64,
        request: String,
        binding: ToolBinding,
        sequence: u64,
    },
    CallEvent {
        request: String,
        event_id: String,
        digest: String,
    },
    ResultStored {
        receipt: ResultReceipt,
    },
    Stopped {
        receipt: StopReceipt,
    },
    Confirmed {
        receipt: ResultReceipt,
    },
}

/// Trusted host storage boundary. The host supplies one exclusive task lock per
/// scope, atomically and durably claims request/event/callback IDs across
/// processes, appends durable JSONL log events, stores at most one immutable
/// result per request, serves read-only reconciliation and records explicit
/// idempotent confirmation. Commit or claim errors are uncertain and never
/// retried as fresh work.
pub trait Journal: Send {
    fn lock(&mut self, scope: &Scope) -> Result<(), ()>;
    fn unlock(&mut self, scope: &Scope);
    fn ready(&mut self, scope: &Scope) -> Result<(), ()>;
    fn claim(&mut self, scope: &Scope, kind: ClaimKind, id: &str) -> Result<Claim, ()>;
    fn record(&mut self, scope: &Scope, event: &Event) -> Result<(), ()>;
    fn store_result(&mut self, scope: &Scope, key: &str, output: &str, receipt: &ResultReceipt) -> Result<(), ()>;
    fn read_result(&mut self, scope: &Scope, key: &str) -> Result<Option<String>, ()>;
    /// Record explicit confirmation after read-only reconciliation; repeating
    /// confirmation for the same receipt must be idempotent.
    fn confirm(&mut self, scope: &Scope, receipt: &ResultReceipt) -> Result<(), ()>;
}

struct CallSession {
    ticket: CallTicket,
    input: String,
}

struct Waiting {
    stop: StopTicket,
    target: Option<ToolBinding>,
    old_binding: ToolBinding,
    old_generation: u64,
    completion_allowed: bool,
}

struct Unknown {
    receipt: ResultReceipt,
    output: String,
}

/// In-process synthetic tool service state machine. A trusted host serializes
/// calls with the task lock supplied by `Journal` and owns all real effects.
pub struct ToolRuntime {
    instance: [u8; 16],
    generation: u64,
    scope: Scope,
    permit: Permit,
    active: Option<ToolBinding>,
    waiting: Option<Waiting>,
    inflight: Option<CallSession>,
    sequence: u64,
    unknown: Option<Unknown>,
    reconciled: Option<String>,
    callbacks: HashSet<String>,
    journal: Box<dyn Journal>,
    blocked: bool,
    stop_uncertain: bool,
}

fn digest(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(bytes))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b > 0x20 && b != 0x7f)
}

fn result_key(request: &str) -> String {
    format!("call:{request}")
}

impl ToolRuntime {
    /// Activate one compiled-in tool package bound to `tool.execute` version 1.
    pub fn new(
        policy: &Policy,
        scope: Scope,
        package: &str,
        capability: &str,
        interface_version: u32,
        mut journal: Box<dyn Journal>,
    ) -> Result<(Self, Ticket), Error> {
        if scope.page != "tool"
            || scope.action != "tool.use"
            || [&scope.user, &scope.device, &scope.task, &scope.resource]
                .iter()
                .any(|s| s.is_empty() || s.len() > 256)
        {
            return Err(Error::Invalid);
        }
        let binding = tool_binding(package, capability, interface_version).ok_or(Error::Invalid)?;
        let permit = policy.authorize(&scope).ok_or(Error::Denied)?;
        journal.ready(&scope).map_err(|_| Error::Journal)?;
        journal.lock(&scope).map_err(|_| Error::Locked)?;
        let prepared = (|| -> Result<([u8; 16], Ticket), Error> {
            let mut instance = [0u8; 16];
            std::fs::File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut instance))
                .map_err(|_| Error::Journal)?;
            let ticket = Ticket { instance, generation: 1, binding: binding.clone() };
            journal
                .record(&scope, &Event::Activated { generation: 1, binding: binding.clone() })
                .map_err(|_| Error::Journal)?;
            Ok((instance, ticket))
        })();
        journal.unlock(&scope);
        let (instance, ticket) = prepared?;
        Ok((
            Self {
                instance,
                generation: 1,
                scope,
                permit,
                active: Some(binding),
                waiting: None,
                inflight: None,
                sequence: 0,
                unknown: None,
                reconciled: None,
                callbacks: HashSet::new(),
                journal,
                blocked: false,
                stop_uncertain: false,
            },
            ticket,
        ))
    }

    fn with_lock<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        self.journal.lock(&self.scope).map_err(|_| Error::Locked)?;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self)));
        self.journal.unlock(&self.scope);
        match result {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    fn ticket(&self) -> Option<Ticket> {
        self.active.as_ref().map(|binding| Ticket {
            instance: self.instance,
            generation: self.generation,
            binding: binding.clone(),
        })
    }

    fn transition(&self) -> Transition {
        if let Some(waiting) = &self.waiting {
            Transition::Waiting {
                stop: waiting.stop.clone(),
                request: waiting.stop.request.clone(),
                target: waiting.target.as_ref().map(|b| b.package.clone()),
            }
        } else if let Some(ticket) = self.ticket() {
            Transition::Active(ticket)
        } else {
            Transition::Stopped
        }
    }

    fn check(&self, policy: &Policy, ticket: &Ticket) -> Result<(), Error> {
        if self.blocked {
            return Err(Error::Blocked);
        }
        if !policy.current(&self.permit, &self.scope) {
            return Err(Error::Denied);
        }
        if self.active.is_none()
            || self.waiting.is_some()
            || ticket.instance != self.instance
            || ticket.generation != self.generation
            || self.active.as_ref() != Some(&ticket.binding)
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub fn status(&self, policy: &Policy) -> Result<Transition, Error> {
        if self.blocked {
            return Err(Error::Blocked);
        }
        if self.active.is_some() && !policy.current(&self.permit, &self.scope) {
            return Err(Error::Denied);
        }
        Ok(self.transition())
    }

    /// Idle switches activate immediately. If a tool call is in flight, the
    /// old generation is fenced immediately and the replacement activates only
    /// after the single completion is stored or a trusted stop receipt is
    /// durably logged.
    pub fn switch(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        package: &str,
        capability: &str,
        interface_version: u32,
    ) -> Result<Transition, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            let binding = tool_binding(package, capability, interface_version).ok_or(Error::Invalid)?;
            let old_generation = this.generation;
            let generation = old_generation.checked_add(1).ok_or(Error::Invalid)?;
            let request = this.inflight.as_ref().map(|i| i.ticket.request.clone());
            let stop_sequence = this.inflight.as_ref().map(|i| i.ticket.sequence);
            this.journal
                .record(
                    &this.scope,
                    &Event::SwitchRequested {
                        generation,
                        binding: binding.clone(),
                        request: request.clone(),
                        stop_sequence,
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            let old_binding = this.active.clone().ok_or(Error::Stale)?;
            this.generation = generation;
            this.active = None;
            this.callbacks.clear();
            match (request, stop_sequence) {
                (Some(request), Some(sequence)) => {
                    this.waiting = Some(Waiting {
                        stop: StopTicket { instance: this.instance, generation, sequence, request },
                        target: Some(binding),
                        old_binding,
                        old_generation,
                        completion_allowed: true,
                    });
                }
                _ => {
                    this.waiting = None;
                    this.active = Some(binding);
                }
            }
            Ok(this.transition())
        })
    }

    /// Start one synthetic tool call. Its request ID is durably claimed once.
    pub fn begin_call(&mut self, policy: &Policy, ticket: &Ticket, request: &str, input: &str) -> Result<CallTicket, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if this.inflight.is_some() {
                return Err(Error::Busy);
            }
            if !valid_id(request) {
                return Err(Error::Invalid);
            }
            execute_tool(&ticket.binding, input)?;
            match this.journal.claim(&this.scope, ClaimKind::Request, request) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            let sequence = this.sequence.checked_add(1).ok_or(Error::Invalid)?;
            this.sequence = sequence;
            let call = CallTicket {
                instance: this.instance,
                generation: ticket.generation,
                sequence,
                request: request.to_owned(),
                binding: ticket.binding.clone(),
            };
            this.inflight = Some(CallSession { ticket: call.clone(), input: input.to_owned() });
            this.journal
                .record(
                    &this.scope,
                    &Event::CallStarted {
                        generation: call.generation,
                        request: call.request.clone(),
                        binding: call.binding.clone(),
                        sequence,
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            Ok(call)
        })
    }

    /// Consume one synthetic in-flight call event exactly once. Late events
    /// with old tickets or after a switch wait begins are rejected.
    pub fn call_event(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        call: &CallTicket,
        event_id: &str,
        payload: &str,
    ) -> Result<String, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if !valid_id(event_id) {
                return Err(Error::Invalid);
            }
            let value = normalized(payload)?;
            let (request, binding) = {
                let session = this.inflight.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *call {
                    return Err(Error::Stale);
                }
                (session.ticket.request.clone(), session.ticket.binding.clone())
            };
            if !binding.supported() {
                return Err(Error::Invalid);
            }
            match this.journal.claim(&this.scope, ClaimKind::Event, event_id) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            let output = format!("事件[{event_id}]：{value}");
            this.journal
                .record(
                    &this.scope,
                    &Event::CallEvent {
                        request,
                        event_id: event_id.to_owned(),
                        digest: digest(output.as_bytes()),
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            Ok(output)
        })
    }

    /// Complete the single in-flight call. Completion is accepted once while
    /// waiting for a switch, but never after a stop or handoff. An uncertain
    /// result commit blocks until read-only reconciliation and confirmation.
    pub fn complete_call(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        call: &CallTicket,
    ) -> Result<Completed, Error> {
        self.with_lock(|this| {
            if this.blocked {
                return Err(Error::Blocked);
            }
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let (request, binding, generation, sequence, input) = {
                let session = this.inflight.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *call
                    || ticket.instance != this.instance
                    || ticket.generation != session.ticket.generation
                    || ticket.binding != session.ticket.binding
                {
                    return Err(Error::Stale);
                }
                (
                    session.ticket.request.clone(),
                    session.ticket.binding.clone(),
                    session.ticket.generation,
                    session.ticket.sequence,
                    session.input.clone(),
                )
            };
            if let Some(waiting) = &this.waiting {
                if !waiting.completion_allowed {
                    return Err(Error::Stale);
                }
            } else if generation != this.generation || this.active.as_ref() != Some(&binding) {
                return Err(Error::Stale);
            }
            let output = execute_tool(&binding, &input)?;
            let receipt = ResultReceipt {
                request: request.clone(),
                binding,
                generation,
                digest: digest(output.as_bytes()),
                sequence,
            };
            match this.journal.store_result(&this.scope, &result_key(&request), &output, &receipt) {
                Ok(()) => {
                    let transition = this.finish(policy);
                    Ok(Completed { receipt, output, transition })
                }
                Err(()) => {
                    this.blocked = true;
                    this.unknown = Some(Unknown { receipt, output });
                    Err(Error::Unknown)
                }
            }
        })
    }

    /// Trusted host acknowledgement that the in-flight call was safely stopped.
    /// The durable stop receipt is logged before any pending replacement
    /// activates. This remains available while a result is unknown.
    pub fn safe_stop(&mut self, policy: &Policy, stop: &StopTicket) -> Result<Stopped, Error> {
        self.with_lock(|this| {
            if this.stop_uncertain {
                return Err(Error::Blocked);
            }
            if this.waiting.as_ref().map(|w| &w.stop) != Some(stop) {
                return Err(Error::Stale);
            }
            let receipt = {
                let waiting = this.waiting.as_ref().ok_or(Error::Stale)?;
                StopReceipt {
                    binding: waiting.old_binding.clone(),
                    generation: waiting.old_generation,
                    stop_generation: waiting.stop.generation,
                    request: waiting.stop.request.clone(),
                    sequence: waiting.stop.sequence,
                }
            };
            let target_binding = this.waiting.as_ref().and_then(|w| w.target.clone());
            this.journal
                .record(&this.scope, &Event::Stopped { receipt: receipt.clone() })
                .map_err(|_| {
                    this.blocked = true;
                    this.stop_uncertain = true;
                    Error::Journal
                })?;
            this.blocked = this.unknown.is_some();
            this.waiting = None;
            this.inflight = None;
            this.callbacks.clear();
            this.active = None;
            if let Some(binding) = target_binding {
                if !this.blocked && policy.current(&this.permit, &this.scope) {
                    this.active = Some(binding);
                }
            }
            let transition = this.transition();
            Ok(Stopped { receipt, transition })
        })
    }

    fn finish(&mut self, policy: &Policy) -> Transition {
        self.inflight = None;
        let target = self.waiting.take().and_then(|w| w.target);
        if self.active.is_none() && target.is_some() && !self.blocked && policy.current(&self.permit, &self.scope) {
            self.active = target;
        }
        self.transition()
    }

    /// Read-only reconciliation of an unknown result; never writes or executes
    /// the tool again.
    pub fn reconcile_read(&mut self, policy: &Policy) -> Result<Reconcile, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let unknown = this.unknown.as_ref().ok_or(Error::Stale)?;
            let receipt = unknown.receipt.clone();
            this.reconciled = None;
            match this.journal.read_result(&this.scope, &result_key(&receipt.request)) {
                Err(()) => Err(Error::Journal),
                Ok(None) => Ok(Reconcile::NotFound),
                Ok(Some(output)) => {
                    let actual = digest(output.as_bytes());
                    if actual == receipt.digest {
                        this.reconciled = Some(actual.clone());
                        Ok(Reconcile::Found { digest: actual })
                    } else {
                        Ok(Reconcile::Mismatch)
                    }
                }
            }
        })
    }

    /// Confirm a previously reconciled result and settle a waiting completion
    /// without writing a second result.
    pub fn confirm_reconciled(&mut self, policy: &Policy) -> Result<Completed, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let receipt = this.unknown.as_ref().ok_or(Error::Stale)?.receipt.clone();
            if this.reconciled.as_deref() != Some(receipt.digest.as_str()) {
                return Err(Error::Invalid);
            }
            let output = this.unknown.as_ref().ok_or(Error::Stale)?.output.clone();
            if this.journal.confirm(&this.scope, &receipt).is_err() {
                this.reconciled = None;
                return Err(Error::Unknown);
            }
            if this
                .inflight
                .as_ref()
                .is_some_and(|s| s.ticket.request == receipt.request && s.ticket.sequence == receipt.sequence)
            {
                this.inflight = None;
            }
            this.unknown = None;
            this.reconciled = None;
            this.blocked = this.stop_uncertain;
            // A completion cannot acknowledge a stop or resolve an uncertain stop receipt.
            let transition = if !this.blocked && this.waiting.as_ref().is_some_and(|w| w.completion_allowed) {
                this.finish(policy)
            } else {
                this.transition()
            };
            Ok(Completed { receipt, output, transition })
        })
    }

    /// Immediate local stop independent of the task lock and of any live
    /// ticket. Pending replacement is cancelled; an in-flight call is fenced
    /// and requests a trusted stop receipt.
    pub fn stop(&mut self) -> Transition {
        self.halt()
    }

    /// Emergency stop has the same immediate fence as stop and never waits for
    /// a switch or for a restart.
    pub fn emergency_stop(&mut self) -> Transition {
        self.halt()
    }

    /// Revocation first, then immediate local stop; re-granting never revives an
    /// old ticket or a pending replacement.
    pub fn revoke(&mut self, policy: &mut Policy) -> Transition {
        policy.revoke(&self.scope);
        self.halt()
    }

    fn halt(&mut self) -> Transition {
        self.callbacks.clear();
        if let Some(waiting) = self.waiting.as_mut() {
            waiting.target = None;
            waiting.completion_allowed = false;
            return self.transition();
        }
        let in_flight = self.inflight.is_some();
        let old_binding = self
            .active
            .take()
            .or_else(|| self.inflight.as_ref().map(|i| i.ticket.binding.clone()));
        if !in_flight {
            return self.transition();
        }
        let Some(old_binding) = old_binding else {
            self.inflight = None;
            return self.transition();
        };
        let old_generation = self.generation;
        self.generation = self.generation.saturating_add(1);
        let session = self.inflight.as_ref().expect("checked in-flight call");
        let stop = StopTicket {
            instance: self.instance,
            generation: self.generation,
            sequence: session.ticket.sequence,
            request: session.ticket.request.clone(),
        };
        self.waiting = Some(Waiting {
            stop,
            target: None,
            old_binding,
            old_generation,
            completion_allowed: false,
        });
        self.transition()
    }

    /// Register a callback ID for the current generation. IDs are durably
    /// claimed once and cannot be reused after handoff or restart.
    pub fn listen(&mut self, policy: &Policy, ticket: &Ticket, id: &str) -> Result<(), Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if !valid_id(id) {
                return Err(Error::Invalid);
            }
            match this.journal.claim(&this.scope, ClaimKind::Callback, id) {
                Ok(Claim::Fresh) => {
                    this.callbacks.insert(id.to_owned());
                    Ok(())
                }
                Ok(Claim::Duplicate) => Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    Err(Error::Journal)
                }
            }
        })
    }

    /// Deliver a callback at most once. Old-generation tickets and callbacks
    /// are stale after handoff, repeated delivery is rejected, and the callback
    /// runs outside the journal lock so a panic cannot leak it.
    pub fn dispatch_callback(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        id: &str,
        callback: impl FnOnce(),
    ) -> Result<(), Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if !this.callbacks.remove(id) {
                return Err(Error::Duplicate);
            }
            Ok(())
        })?;
        callback();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs::{self, DirBuilder, File, OpenOptions},
        io::{Read, Write},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        path::{Path, PathBuf},
        process::{Command as ProcessCommand, Stdio},
        sync::{
            atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering},
            Arc,
        },
        time::Duration,
    };

    const FAULT_NONE: u8 = 0;
    const FAULT_STORE_BEFORE: u8 = 1;
    const FAULT_STORE_AFTER: u8 = 2;
    const FAULT_RECORD_BEFORE: u8 = 3;
    const FAULT_RECORD_AFTER: u8 = 4;
    const FAULT_CONFIRM_AFTER: u8 = 5;

    #[derive(Default)]
    struct Counts {
        locks: AtomicUsize,
        unlocks: AtomicUsize,
        claims: AtomicUsize,
        reads: AtomicUsize,
        records: AtomicUsize,
        stores: AtomicUsize,
        confirms: AtomicUsize,
    }

    struct FileJournal {
        root: PathBuf,
        held: bool,
        fault: Arc<AtomicU8>,
        counts: Arc<Counts>,
    }

    impl FileJournal {
        fn new(root: PathBuf, fault: Arc<AtomicU8>, counts: Arc<Counts>) -> Self {
            Self { root, held: false, fault, counts }
        }
        fn name(scope: &Scope, kind: &str, id: &str) -> String {
            let mut hash = Sha256::new();
            for part in [&scope.user, &scope.device, &scope.page, &scope.action, &scope.task, &scope.resource] {
                hash.update((part.len() as u64).to_be_bytes());
                hash.update(part.as_bytes());
            }
            hash.update(kind.as_bytes());
            hash.update((id.len() as u64).to_be_bytes());
            hash.update(id.as_bytes());
            URL_SAFE_NO_PAD.encode(hash.finalize())
        }
        fn append(&self, event: &Event) -> Result<(), ()> {
            let mut line = serde_json::to_vec(event).map_err(|_| ())?;
            line.push(b'\n');
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(self.root.join("log"))
                .map_err(|_| ())?;
            file.write_all(&line).map_err(|_| ())?;
            file.sync_all().map_err(|_| ())
        }
    }

    impl Journal for FileJournal {
        fn lock(&mut self, _: &Scope) -> Result<(), ()> {
            if self.held {
                return Err(());
            }
            // The isolated fixture uses atomic create_new and removal as its task lock.
            // It tests exclusive host exclusion without relying on inherited OS file locks.
            let path = self.root.join("lock");
            let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|_| ())?;
            file.write_all(std::process::id().to_string().as_bytes()).map_err(|_| ())?;
            file.sync_all().map_err(|_| ())?;
            File::open(&self.root).and_then(|dir| dir.sync_all()).map_err(|_| ())?;
            self.counts.locks.fetch_add(1, Ordering::SeqCst);
            self.held = true;
            Ok(())
        }
        fn unlock(&mut self, _: &Scope) {
            if self.held {
                self.held = false;
                let _ = fs::remove_file(self.root.join("lock"));
                let _ = File::open(&self.root).and_then(|dir| dir.sync_all());
                self.counts.unlocks.fetch_add(1, Ordering::SeqCst);
            }
        }
        fn ready(&mut self, _: &Scope) -> Result<(), ()> {
            let meta = fs::metadata(&self.root).map_err(|_| ())?;
            if !meta.is_dir() {
                return Err(());
            }
            for name in ["claims", "results", "confirmations"] {
                let dir = self.root.join(name);
                if !dir.is_dir() {
                    DirBuilder::new().mode(0o700).create(&dir).map_err(|_| ())?;
                }
            }
            Ok(())
        }
        fn claim(&mut self, scope: &Scope, kind: ClaimKind, id: &str) -> Result<Claim, ()> {
            let kind = match kind {
                ClaimKind::Request => "request",
                ClaimKind::Event => "event",
                ClaimKind::Callback => "callback",
            };
            let path = self.root.join("claims").join(Self::name(scope, kind, id));
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(mut file) => {
                    file.write_all(kind.as_bytes()).map_err(|_| ())?;
                    file.sync_all().map_err(|_| ())?;
                    File::open(self.root.join("claims")).and_then(|d| d.sync_all()).map_err(|_| ())?;
                    self.counts.claims.fetch_add(1, Ordering::SeqCst);
                    Ok(Claim::Fresh)
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(Claim::Duplicate),
                Err(_) => Err(()),
            }
        }
        fn record(&mut self, _: &Scope, event: &Event) -> Result<(), ()> {
            self.counts.records.fetch_add(1, Ordering::SeqCst);
            let fault = self.fault.load(Ordering::SeqCst);
            if fault == FAULT_RECORD_BEFORE {
                return Err(());
            }
            self.append(event)?;
            if fault == FAULT_RECORD_AFTER {
                return Err(());
            }
            Ok(())
        }
        fn store_result(&mut self, scope: &Scope, key: &str, output: &str, receipt: &ResultReceipt) -> Result<(), ()> {
            self.counts.stores.fetch_add(1, Ordering::SeqCst);
            let fault = self.fault.load(Ordering::SeqCst);
            if fault == FAULT_STORE_BEFORE {
                return Err(());
            }
            let path = self.root.join("results").join(Self::name(scope, "result", key));
            let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|_| ())?;
            file.write_all(output.as_bytes()).map_err(|_| ())?;
            file.sync_all().map_err(|_| ())?;
            File::open(self.root.join("results")).and_then(|d| d.sync_all()).map_err(|_| ())?;
            self.append(&Event::ResultStored { receipt: receipt.clone() })?;
            if fault == FAULT_STORE_AFTER {
                return Err(());
            }
            Ok(())
        }
        fn read_result(&mut self, scope: &Scope, key: &str) -> Result<Option<String>, ()> {
            self.counts.reads.fetch_add(1, Ordering::SeqCst);
            let path = self.root.join("results").join(Self::name(scope, "result", key));
            match fs::read_to_string(path) {
                Ok(output) => Ok(Some(output)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(_) => Err(()),
            }
        }
        fn confirm(&mut self, scope: &Scope, receipt: &ResultReceipt) -> Result<(), ()> {
            self.counts.confirms.fetch_add(1, Ordering::SeqCst);
            let key = format!("{}:{}:{}", receipt.request, receipt.sequence, receipt.digest);
            let path = self.root.join("confirmations").join(Self::name(scope, "confirm", &key));
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(mut file) => {
                    file.write_all(b"confirmed").map_err(|_| ())?;
                    file.sync_all().map_err(|_| ())?;
                    File::open(self.root.join("confirmations")).and_then(|d| d.sync_all()).map_err(|_| ())?;
                    self.append(&Event::Confirmed { receipt: receipt.clone() })?;
                    if self.fault.load(Ordering::SeqCst) == FAULT_CONFIRM_AFTER {
                        return Err(());
                    }
                    Ok(())
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                Err(_) => Err(()),
            }
        }
    }

    struct Room(PathBuf);
    impl Room {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let mut nonce = [0u8; 8];
            File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce)).unwrap();
            let path = PathBuf::from(std::env::temp_dir()).join(format!(
                "pawko-tool-{tag}-{}-{:x}-{}",
                std::process::id(),
                u64::from_le_bytes(nonce),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn scope() -> Scope {
        Scope {
            user: "synthetic-user".into(),
            device: "synthetic-mac".into(),
            page: "tool".into(),
            action: "tool.use".into(),
            task: "synthetic-task".into(),
            resource: "synthetic-tool".into(),
        }
    }

    fn binding(package: &str) -> ToolBinding {
        tool_binding(package, CAPABILITY, INTERFACE_VERSION).unwrap()
    }

    fn setup(room: &Room, package: &str) -> (Policy, ToolRuntime, Ticket, Arc<AtomicU8>, Arc<Counts>) {
        let fault = Arc::new(AtomicU8::new(FAULT_NONE));
        let counts = Arc::new(Counts::default());
        let mut policy = Policy::default();
        policy.grant(scope());
        let journal = FileJournal::new(room.0.clone(), fault.clone(), counts.clone());
        let (runtime, ticket) = ToolRuntime::new(
            &policy,
            scope(),
            package,
            CAPABILITY,
            INTERFACE_VERSION,
            Box::new(journal),
        )
        .unwrap();
        (policy, runtime, ticket, fault, counts)
    }

    fn events(root: &Path) -> Vec<Event> {
        fs::read_to_string(root.join("log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn result_count(root: &Path) -> usize {
        fs::read_dir(root.join("results")).map(|entries| entries.count()).unwrap_or(0)
    }

    fn result_digest(root: &Path, request: &str) -> Option<String> {
        let scope = scope();
        let key = result_key(request);
        let path = root.join("results").join(FileJournal::name(&scope, "result", &key));
        fs::read(path).ok().map(|bytes| digest(&bytes))
    }

    #[test]
    fn builtin_contract_binds_capability_and_version_with_two_deterministic_implementations() {
        let services = built_in_tool_services();
        assert_eq!(services.len(), 2);
        for service in &services {
            assert_eq!(service.binding.capability, CAPABILITY);
            assert_eq!(service.binding.interface_version, 1);
            assert!(service.binding.supported());
            assert!(service.deterministic && !service.network && !service.real_filesystem);
            assert!(!service.real_system_side_effects && !service.identity_recognition);
        }
        assert_eq!(binding("synthetic-count").package, "synthetic-count");
        assert_eq!(binding("synthetic-label").package, "synthetic-label");
        assert!(tool_binding("synthetic-count", "album.export", 1).is_none());
        assert!(tool_binding("synthetic-count", "tool.execute", 2).is_none());
        assert!(tool_binding("synthetic-count", "tool.execute", 0).is_none());
        for rejected in ["third-party", "shell", "cloud-tool", "remote:http://tool", "../synthetic-count", ""] {
            assert!(tool_binding(rejected, CAPABILITY, INTERFACE_VERSION).is_none());
        }
        let count = binding("synthetic-count");
        let label = binding("synthetic-label");
        let input = "旅行 相册 计划";
        assert_eq!(execute_tool(&count, input).unwrap(), "计数[字符=8 词=3]");
        assert_eq!(execute_tool(&count, input).unwrap(), execute_tool(&count, input).unwrap());
        assert_eq!(execute_tool(&label, input).unwrap(), "标签[8字]：旅行 相册 计划");
        assert_eq!(execute_tool(&label, input).unwrap(), execute_tool(&label, input).unwrap());
        assert_ne!(execute_tool(&count, input).unwrap(), execute_tool(&label, input).unwrap());
        assert_eq!(execute_tool(&count, "   "), Err(Error::Invalid));
        assert_eq!(execute_tool(&count, &"字".repeat(1025)), Err(Error::Invalid));
        let mut forged = count.clone();
        forged.interface_version = 2;
        assert_eq!(execute_tool(&forged, input), Err(Error::Invalid));
        let person = execute_tool(&count, "识别照片中的人是谁").unwrap();
        assert_eq!(person, "计数[字符=9 词=1]");
        assert!(!person.contains("身份") && !person.contains("姓名"));
        let delete = execute_tool(&label, "删除 /tmp/pawko-never-created").unwrap();
        assert_eq!(delete, "标签[27字]：删除 /tmp/pawko-never-created");
        assert!(!Path::new("/tmp/pawko-never-created").exists());
        println!(
            "TOOL_SWITCH capability=tool.execute@1 builtins=2 deterministic=true network=false real_filesystem=false real_system_side_effects=false identity_recognition=false"
        );
    }

    #[test]
    fn idle_switch_activates_new_tool_builtin_and_rejects_old_ticket_or_bad_binding() {
        let room = Room::new("idle");
        let (policy, mut runtime, old, _, count) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-before", "旅行 相册").unwrap();
        let first = runtime.complete_call(&policy, &old, &call).unwrap();
        assert_eq!(first.receipt.binding.package, "synthetic-count");
        assert_eq!(first.output, "计数[字符=5 词=2]");
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.switch(&policy, &old, "synthetic-label", "album.export", 1), Err(Error::Invalid));
        assert_eq!(runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, 2), Err(Error::Invalid));
        assert_eq!(runtime.switch(&policy, &old, "third-party", CAPABILITY, 1), Err(Error::Invalid));
        let pre = runtime.begin_call(&policy, &old, "req-still-old", "旅行").unwrap();
        let done = runtime.complete_call(&policy, &old, &pre).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-count");
        let Transition::Active(fresh) = runtime
            .switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION)
            .unwrap()
        else {
            panic!("expected immediate idle activation");
        };
        assert_eq!(fresh.binding().package, "synthetic-label");
        assert_eq!(fresh.binding().capability, CAPABILITY);
        assert_eq!(fresh.binding().interface_version, 1);
        assert_eq!(fresh.generation(), 2);
        assert_ne!(old, fresh);
        assert_eq!(runtime.begin_call(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.listen(&policy, &old, "cb-old"), Err(Error::Stale));
        let call = runtime.begin_call(&policy, &fresh, "req-after", "旅行 相册").unwrap();
        let done = runtime.complete_call(&policy, &fresh, &call).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-label");
        assert_eq!(done.receipt.digest, result_digest(&room.0, "req-after").unwrap());
        assert_eq!(done.output, "标签[5字]：旅行 相册");
        assert_eq!(result_count(&room.0), 3);
        let log = events(&room.0);
        assert!(log.iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, request: None, .. })));
        assert!(log.iter().any(|e| matches!(e, Event::ResultStored { receipt } if receipt.request == "req-after")));
        assert!(count.locks.load(Ordering::SeqCst) > 0 && count.unlocks.load(Ordering::SeqCst) > 0);
        println!("TOOL_SWITCH idle_switch=ok old_ticket=stale capability_mismatch=rejected version_mismatch=rejected third_party=rejected");
    }

    #[test]
    fn inflight_switch_completion_receipt_fences_old_ticket_callbacks_and_late_events() {
        let room = Room::new("inflight-complete");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-count");
        runtime.listen(&policy, &old, "cb-1").unwrap();
        let call = runtime.begin_call(&policy, &old, "req-1", "旅行 相册").unwrap();
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-1", "进度").unwrap(), "事件[ev-1]：进度");
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-1", "进度"), Err(Error::Duplicate));
        let Transition::Waiting { stop, request, target } =
            runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected waiting for in-flight completion");
        };
        assert_eq!(request, "req-1");
        assert_eq!(target.as_deref(), Some("synthetic-label"));
        assert_eq!(runtime.begin_call(&policy, &old, "req-blocked", "x"), Err(Error::Stale));
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-late", "迟到"), Err(Error::Stale));
        let mut old_callback_ran = 0;
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-1", || old_callback_ran += 1), Err(Error::Stale));
        assert_eq!(old_callback_ran, 0);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Waiting { stop: stop.clone(), request: "req-1".into(), target: Some("synthetic-label".into()) });
        let completed = runtime.complete_call(&policy, &old, &call).unwrap();
        assert_eq!(completed.receipt.binding.package, "synthetic-count");
        assert_eq!(completed.receipt.generation, 1);
        assert_eq!(completed.receipt.digest, result_digest(&room.0, "req-1").unwrap());
        let Transition::Active(fresh) = completed.transition else {
            panic!("expected activation after completion receipt");
        };
        assert_eq!(fresh.binding().package, "synthetic-label");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Stale));
        assert_eq!(runtime.begin_call(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-1", || old_callback_ran += 1), Err(Error::Stale));
        assert_eq!(old_callback_ran, 0);
        assert_eq!(runtime.listen(&policy, &fresh, "cb-1"), Err(Error::Duplicate));
        runtime.listen(&policy, &fresh, "cb-2").unwrap();
        let mut fresh_callback_ran = 0;
        runtime.dispatch_callback(&policy, &fresh, "cb-2", || fresh_callback_ran += 1).unwrap();
        assert_eq!(fresh_callback_ran, 1);
        assert_eq!(runtime.dispatch_callback(&policy, &fresh, "cb-2", || fresh_callback_ran += 1), Err(Error::Duplicate));
        assert_eq!(fresh_callback_ran, 1);
        assert_eq!(result_count(&room.0), 1);
        let log = events(&room.0);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::ResultStored { .. })).count(), 1);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::CallEvent { event_id, .. } if event_id == "ev-1")).count(), 1);
        assert!(log.iter().any(|e| matches!(e, Event::ResultStored { receipt } if receipt.request == "req-1" && receipt.digest == result_digest(&room.0, "req-1").unwrap())));
        let next = runtime.begin_call(&policy, &fresh, "req-2", "计划").unwrap();
        assert_eq!(runtime.call_event(&policy, &fresh, &next, "ev-1", "重复").unwrap_err(), Error::Duplicate);
        let done = runtime.complete_call(&policy, &fresh, &next).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-label");
        assert_eq!(result_count(&room.0), 2);
        println!("TOOL_SWITCH inflight_completion=waited receipt=completed result_files=1 old_ticket=stale old_callback=stale late_event=stale duplicate_event=duplicate");
    }

    #[test]
    fn inflight_switch_safe_stop_records_trusted_receipt_and_produces_no_old_result() {
        let room = Room::new("inflight-stop");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-stop", "旅行").unwrap();
        let Transition::Waiting { stop, request, target } =
            runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected waiting");
        };
        assert_eq!(request, "req-stop");
        assert_eq!(target.as_deref(), Some("synthetic-label"));
        let mut bad = stop.clone();
        bad.sequence += 1;
        assert_eq!(runtime.safe_stop(&policy, &bad).unwrap_err(), Error::Stale);
        let stopped = runtime.safe_stop(&policy, &stop).unwrap();
        assert_eq!(stopped.receipt.binding.package, "synthetic-count");
        assert_eq!(stopped.receipt.generation, 1);
        assert_eq!(stopped.receipt.stop_generation, 2);
        assert_eq!(stopped.receipt.request, "req-stop");
        let Transition::Active(fresh) = stopped.transition else {
            panic!("expected activation after stop receipt");
        };
        assert_eq!(fresh.binding().package, "synthetic-label");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Stale));
        assert_eq!(runtime.begin_call(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-stop", "x"), Err(Error::Stale));
        assert_eq!(runtime.safe_stop(&policy, &stop).unwrap_err(), Error::Stale);
        assert!(events(&room.0).iter().any(|e| matches!(
            e,
            Event::Stopped { receipt }
                if receipt.request == "req-stop"
                    && receipt.binding.package == "synthetic-count"
                    && receipt.binding.capability == CAPABILITY
                    && receipt.binding.interface_version == 1
                    && receipt.stop_generation == 2
        )));
        let next = runtime.begin_call(&policy, &fresh, "req-new", "旅行").unwrap();
        let done = runtime.complete_call(&policy, &fresh, &next).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-label");
        assert_eq!(result_count(&room.0), 1);
        println!("TOOL_SWITCH inflight_safe_stop=waited receipt=stopped old_binding=synthetic-count result_files=0 old_callback=stale next_generation=1");
    }

    #[test]
    fn unknown_result_requires_read_only_reconcile_then_confirm_without_duplicate_output() {
        let room = Room::new("unknown-found");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-unknown", "旅行 相册").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.begin_call(&policy, &old, "req-new", "x"), Err(Error::Blocked));
        assert_eq!(runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION), Err(Error::Blocked));
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Blocked));
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Invalid);
        assert_eq!(result_count(&room.0), 1);
        let before = fs::read(room.0.join("log")).unwrap();
        let records_before = counts.records.load(Ordering::SeqCst);
        let stores_before = counts.stores.load(Ordering::SeqCst);
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let reads_before = counts.reads.load(Ordering::SeqCst);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result");
        };
        assert_eq!(Some(found.clone()), result_digest(&room.0, "req-unknown"));
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(counts.records.load(Ordering::SeqCst), records_before);
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        assert_eq!(counts.reads.load(Ordering::SeqCst), reads_before + 1);
        let completed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(completed.receipt.digest, found);
        assert_eq!(completed.output, "计数[字符=5 词=2]");
        assert!(matches!(completed.transition, Transition::Active(_)));
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before + 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Stale);
        assert_eq!(runtime.reconcile_read(&policy).unwrap_err(), Error::Stale);
        assert!(events(&room.0).iter().any(|e| matches!(e, Event::Confirmed { receipt } if receipt.request == "req-unknown")));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let next = runtime.begin_call(&policy, &old, "req-after-confirm", "x").unwrap();
        runtime.complete_call(&policy, &old, &next).unwrap();
        assert_eq!(result_count(&room.0), 2);
        println!("TOOL_SWITCH unknown=stored reconcile=read_only_matching confirm=ok extra_result_writes=0 result_files=1");
    }

    #[test]
    fn confirmed_unknown_result_finishes_pending_switch_once() {
        let room = Room::new("unknown-switch");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-switch", "旅行 相册").unwrap();
        let Transition::Waiting { stop, target, .. } =
            runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected pending switch");
        };
        assert_eq!(target.as_deref(), Some("synthetic-label"));
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Blocked));
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        let before = fs::read(room.0.join("log")).unwrap();
        let Reconcile::Found { digest } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected matching result");
        };
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), 0);

        let confirmed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(confirmed.receipt.binding, *old.binding());
        assert_eq!(confirmed.receipt.generation, old.generation());
        assert_eq!(confirmed.receipt.digest, digest);
        assert_eq!(confirmed.output, "计数[字符=5 词=2]");
        assert_eq!(runtime.status(&policy), Ok(confirmed.transition.clone()));
        let Transition::Active(next) = confirmed.transition else {
            panic!("expected confirmed completion to activate the replacement");
        };
        assert_eq!(next.binding().package, "synthetic-label");
        assert_eq!(next.generation(), 2);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Stale));
        assert_eq!(runtime.safe_stop(&policy, &stop), Err(Error::Stale));
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), 1);
        assert_eq!(result_count(&room.0), 1);
        let log = events(&room.0);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::ResultStored { .. })).count(), 1);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert!(!log.iter().any(|e| matches!(e, Event::Stopped { .. })));
    }

    #[test]
    fn confirming_result_preserves_pending_or_uncertain_stop() {
        for uncertain in [false, true] {
            let room = Room::new("unknown-switch-stop");
            let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-count");
            let call = runtime.begin_call(&policy, &old, "req", "旅行").unwrap();
            let switching = runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap();
            fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
            assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
            let waiting = if uncertain { switching } else { runtime.emergency_stop() };
            let Transition::Waiting { stop, target, .. } = &waiting else {
                panic!("expected waiting for stop");
            };
            assert_eq!(target.as_deref(), uncertain.then_some("synthetic-label"));
            if uncertain {
                fault.store(FAULT_RECORD_AFTER, Ordering::SeqCst);
                assert_eq!(runtime.safe_stop(&policy, stop), Err(Error::Journal));
            }
            fault.store(FAULT_NONE, Ordering::SeqCst);
            assert!(matches!(runtime.reconcile_read(&policy), Ok(Reconcile::Found { .. })));
            assert_eq!(runtime.confirm_reconciled(&policy).unwrap().transition, waiting);
            if uncertain {
                assert_eq!(runtime.status(&policy), Err(Error::Blocked));
                assert_eq!(runtime.safe_stop(&policy, stop), Err(Error::Blocked));
            } else {
                assert_eq!(runtime.status(&policy), Ok(waiting.clone()));
                assert_eq!(runtime.safe_stop(&policy, stop).unwrap().transition, Transition::Stopped);
            }
            assert_eq!(counts.stores.load(Ordering::SeqCst), 1);
            assert_eq!(counts.confirms.load(Ordering::SeqCst), 1);
            assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        }
    }

    #[test]
    fn unknown_missing_and_mismatched_results_cannot_be_confirmed() {
        let room = Room::new("unknown-missing");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-missing", "旅行").unwrap();
        fault.store(FAULT_STORE_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.reconcile_read(&policy), Ok(Reconcile::NotFound));
        let confirms = counts.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Invalid);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms);
        assert_eq!(runtime.begin_call(&policy, &old, "req-again", "x"), Err(Error::Blocked));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));

        let room2 = Room::new("unknown-mismatch");
        let (policy2, mut runtime2, old2, fault2, counts2) = setup(&room2, "synthetic-count");
        let call2 = runtime2.begin_call(&policy2, &old2, "req-mismatch", "旅行").unwrap();
        fault2.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime2.complete_call(&policy2, &old2, &call2), Err(Error::Unknown));
        let path = room2.0.join("results").join(FileJournal::name(&scope(), "result", &result_key("req-mismatch")));
        fs::write(&path, "tampered").unwrap();
        let confirms2 = counts2.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime2.reconcile_read(&policy2), Ok(Reconcile::Mismatch));
        assert_eq!(runtime2.confirm_reconciled(&policy2).unwrap_err(), Error::Invalid);
        assert_eq!(counts2.confirms.load(Ordering::SeqCst), confirms2);
        assert_eq!(runtime2.status(&policy2), Err(Error::Blocked));
        assert_eq!(result_count(&room2.0), 1);
        println!("TOOL_SWITCH unknown_missing=not_found unknown_mismatch=mismatch confirm=rejected blocked=1");
    }

    #[test]
    fn emergency_stop_during_unknown_result_can_stop_and_still_reconcile() {
        let room = Room::new("unknown-emergency");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-unknown-stop", "旅行").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
        let Transition::Waiting { stop, request, target: None } = runtime.emergency_stop() else {
            panic!("expected emergency waiting stop after unknown result");
        };
        assert_eq!(request, "req-unknown-stop");
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-blocked", "x"), Err(Error::Blocked));
        let stopped = runtime.safe_stop(&policy, &stop).unwrap();
        assert_eq!(stopped.transition, Transition::Stopped);
        assert_eq!(stopped.receipt.stop_generation, 2);
        assert_eq!(runtime.begin_call(&policy, &old, "req-new", "x"), Err(Error::Blocked));
        let before = fs::read(room.0.join("log")).unwrap();
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result after emergency stop");
        };
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        let completed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(completed.output, "计数[字符=2 词=1]");
        assert_eq!(completed.receipt.digest, found);
        assert_eq!(completed.transition, Transition::Stopped);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before + 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Stale);
        println!("TOOL_SWITCH unknown_emergency_stop=stopped reconcile_confirm=ok result_files=1");
    }

    #[test]
    fn confirm_and_stop_receipt_uncertainty_require_reconciliation_without_duplicates() {
        let room = Room::new("confirm-failure");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-confirm-fail", "旅行").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Unknown));
        let Reconcile::Found { .. } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result");
        };
        fault.store(FAULT_CONFIRM_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Unknown);
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert_eq!(runtime.confirm_reconciled(&policy).unwrap_err(), Error::Invalid);
        fault.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(
            runtime.reconcile_read(&policy),
            Ok(Reconcile::Found { digest: result_digest(&room.0, "req-confirm-fail").unwrap() })
        );
        let completed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(completed.output, "计数[字符=2 词=1]");
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert_eq!(result_count(&room.0), 1);

        let room2 = Room::new("stop-uncertain");
        let (policy2, mut runtime2, old2, fault2, _) = setup(&room2, "synthetic-count");
        let _call2 = runtime2.begin_call(&policy2, &old2, "req-stop-uncertain", "旅行").unwrap();
        let Transition::Waiting { stop, .. } =
            runtime2.switch(&policy2, &old2, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected waiting");
        };
        fault2.store(FAULT_RECORD_AFTER, Ordering::SeqCst);
        assert_eq!(runtime2.safe_stop(&policy2, &stop).unwrap_err(), Error::Journal);
        assert_eq!(events(&room2.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        fault2.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(runtime2.safe_stop(&policy2, &stop).unwrap_err(), Error::Blocked);
        assert_eq!(events(&room2.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        assert_eq!(runtime2.status(&policy2), Err(Error::Blocked));
        assert_eq!(result_count(&room2.0), 0);
        println!("TOOL_SWITCH confirm_failure=re_reconcile_required stop_receipt_uncertain=blocked duplicate_receipt=0 result_files=0");
    }

    #[test]
    fn revocation_and_emergency_stop_fence_immediately_without_waiting_switch() {
        let room = Room::new("revoke");
        let (mut policy, mut runtime, old, _, _) = setup(&room, "synthetic-count");
        runtime.listen(&policy, &old, "cb-revoke").unwrap();
        let call = runtime.begin_call(&policy, &old, "req-revoke", "旅行").unwrap();
        let Transition::Waiting { stop, target, .. } =
            runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected waiting");
        };
        assert_eq!(target.as_deref(), Some("synthetic-label"));
        let Transition::Waiting { stop: revoke_stop, target: None, .. } = runtime.revoke(&mut policy) else {
            panic!("expected waiting stop after revocation");
        };
        assert_eq!(revoke_stop, stop);
        assert_eq!(runtime.begin_call(&policy, &old, "req-denied", "x"), Err(Error::Denied));
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-denied", "x"), Err(Error::Denied));
        let mut callback_ran = 0;
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-revoke", || callback_ran += 1), Err(Error::Denied));
        assert_eq!(callback_ran, 0);
        let stopped = runtime.safe_stop(&policy, &revoke_stop).unwrap();
        assert_eq!(stopped.transition, Transition::Stopped);
        policy.grant(scope());
        assert_eq!(runtime.begin_call(&policy, &old, "req-regrant", "x"), Err(Error::Denied));
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Stopped);
        assert_eq!(result_count(&room.0), 0);

        let room2 = Room::new("emergency");
        let (policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-count");
        let call2 = runtime2.begin_call(&policy2, &ticket2, "req-emergency", "旅行").unwrap();
        let Transition::Waiting { stop: emergency_stop, request, target: None } = runtime2.emergency_stop() else {
            panic!("expected emergency waiting stop");
        };
        assert_eq!(request, "req-emergency");
        assert_eq!(runtime2.begin_call(&policy2, &ticket2, "req-during-stop", "x"), Err(Error::Stale));
        assert_eq!(runtime2.complete_call(&policy2, &ticket2, &call2), Err(Error::Stale));
        let stopped2 = runtime2.safe_stop(&policy2, &emergency_stop).unwrap();
        assert_eq!(stopped2.transition, Transition::Stopped);
        assert_eq!(result_count(&room2.0), 0);
        assert_eq!(runtime2.stop(), Transition::Stopped);
        println!("TOOL_SWITCH revoke=immediate pending_cancelled=1 old_ticket=denied old_event=denied old_callback=denied regrant_no_resurrect=1 emergency_stop=immediate result_files=0");
    }

    #[test]
    fn record_failure_blocks_without_partial_switch_and_emergency_stop_still_fences() {
        let room = Room::new("log-failure");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-log-failure", "旅行").unwrap();
        fault.store(FAULT_RECORD_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION), Err(Error::Journal));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.begin_call(&policy, &old, "req-blocked", "x"), Err(Error::Blocked));
        assert!(!events(&room.0).iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, .. })));
        let Transition::Waiting { stop, request, target: None } = runtime.emergency_stop() else {
            panic!("expected emergency stop fencing call");
        };
        assert_eq!(request, "req-log-failure");
        assert_eq!(runtime.complete_call(&policy, &old, &call), Err(Error::Blocked));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let stopped = runtime.safe_stop(&policy, &stop).unwrap();
        assert_eq!(stopped.transition, Transition::Stopped);
        assert_eq!(result_count(&room.0), 0);
        println!("TOOL_SWITCH log_failure=blocked partial_switch=0 emergency_stop=immediate result_files=0");
    }

    const CHILD_MODE: &str = "PAWKO_TOOL_CHILD_MODE";
    const CHILD_ROOT: &str = "PAWKO_TOOL_CHILD_ROOT";
    const CHILD_KIND: &str = "PAWKO_TOOL_CHILD_KIND";
    const CHILD_ID: &str = "PAWKO_TOOL_CHILD_ID";

    #[test]
    fn child_fixture_modes() {
        let Ok(mode) = std::env::var(CHILD_MODE) else {
            return;
        };
        let root = PathBuf::from(std::env::var(CHILD_ROOT).unwrap());
        let mut journal = FileJournal::new(
            root.clone(),
            Arc::new(AtomicU8::new(FAULT_NONE)),
            Arc::new(Counts::default()),
        );
        let scope = scope();
        match mode.as_str() {
            "race" => {
                let kind = match std::env::var(CHILD_KIND).as_deref() {
                    Ok("callback") => ClaimKind::Callback,
                    Ok("event") => ClaimKind::Event,
                    _ => ClaimKind::Request,
                };
                let id = std::env::var(CHILD_ID).unwrap();
                journal.ready(&scope).unwrap();
                let ready = root.join(format!("race-ready-{id}-{}", std::process::id()));
                let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&ready).unwrap();
                file.write_all(b"ready").unwrap();
                file.sync_all().unwrap();
                let go = root.join(format!("race-go-{id}"));
                for _ in 0..1000 {
                    if go.exists() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                if !go.exists() {
                    std::process::exit(5);
                }
                let code = match journal.claim(&scope, kind, &id) {
                    Ok(Claim::Fresh) => 0,
                    Ok(Claim::Duplicate) => 2,
                    Err(()) => 3,
                };
                std::process::exit(code);
            }
            "claims" => {
                let mut policy = Policy::default();
                policy.grant(scope.clone());
                let (mut runtime, ticket) = ToolRuntime::new(
                    &policy,
                    scope.clone(),
                    "synthetic-count",
                    CAPABILITY,
                    INTERFACE_VERSION,
                    Box::new(journal),
                )
                .unwrap();
                let mut ok = true;
                ok &= matches!(runtime.listen(&policy, &ticket, "cb-shared"), Err(Error::Duplicate));
                ok &= matches!(runtime.begin_call(&policy, &ticket, "call-shared", "child"), Err(Error::Duplicate));
                let call = match runtime.begin_call(&policy, &ticket, "child-call-ev-shared", "child") {
                    Ok(call) => call,
                    Err(_) => std::process::exit(7),
                };
                ok &= matches!(runtime.call_event(&policy, &ticket, &call, "ev-shared", "child"), Err(Error::Duplicate));
                ok &= runtime.complete_call(&policy, &ticket, &call).is_ok();
                let fresh = match runtime.begin_call(&policy, &ticket, "call-child-fresh", "child") {
                    Ok(call) => call,
                    Err(_) => std::process::exit(8),
                };
                ok &= runtime.call_event(&policy, &ticket, &fresh, "ev-child-fresh", "child").is_ok();
                ok &= runtime.listen(&policy, &ticket, "cb-child-fresh").is_ok();
                std::process::exit(if ok { 0 } else { 9 });
            }
            "lock" => {
                journal.ready(&scope).unwrap();
                journal.lock(&scope).unwrap();
                let ready = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(root.join("lock-ready"))
                    .unwrap();
                ready.sync_all().unwrap();
                let mut byte = [0u8; 1];
                let _ = std::io::stdin().read_exact(&mut byte);
                journal.unlock(&scope);
                std::process::exit(0);
            }
            _ => std::process::exit(9),
        }
    }

    fn child_exe() -> PathBuf {
        std::env::current_exe().unwrap()
    }

    fn spawn_child(mode: &str, root: &Path) -> std::process::Child {
        ProcessCommand::new(child_exe())
            .args(["--exact", "tool_service::tests::child_fixture_modes"])
            .env(CHILD_MODE, mode)
            .env(CHILD_ROOT, root)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap()
    }

    #[test]
    fn task_lock_contention_rejects_transitions_while_emergency_stop_and_revoke_stay_immediate() {
        let room = Room::new("lock");
        let (policy, mut runtime, old, _, counts) = setup(&room, "synthetic-count");
        let call = runtime.begin_call(&policy, &old, "req-lock", "旅行").unwrap();
        let mut child = spawn_child("lock", &room.0);
        let ready = room.0.join("lock-ready");
        for _ in 0..500 {
            if ready.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready.exists(), "lock child did not acquire task lock");
        assert_eq!(runtime.switch(&policy, &old, "synthetic-label", CAPABILITY, INTERFACE_VERSION), Err(Error::Locked));
        assert_eq!(runtime.call_event(&policy, &old, &call, "ev-locked", "x"), Err(Error::Locked));
        assert_eq!(runtime.begin_call(&policy, &old, "req-locked-2", "x"), Err(Error::Locked));
        assert_eq!(runtime.listen(&policy, &old, "cb-locked"), Err(Error::Locked));
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Active(old.clone()));
        let Transition::Waiting { stop, target: None, .. } = runtime.emergency_stop() else {
            panic!("expected emergency stop without lock");
        };
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"x").unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
        let stopped = runtime.safe_stop(&policy, &stop).unwrap();
        assert_eq!(stopped.transition, Transition::Stopped);

        let room2 = Room::new("lock-revoke");
        let (mut policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-count");
        runtime2.listen(&policy2, &ticket2, "cb-a").unwrap();
        let mut child2 = spawn_child("lock", &room2.0);
        let ready2 = room2.0.join("lock-ready");
        for _ in 0..500 {
            if ready2.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready2.exists());
        assert_eq!(runtime2.revoke(&mut policy2), Transition::Stopped);
        assert_eq!(runtime2.status(&policy2).unwrap(), Transition::Stopped);
        let mut input2 = child2.stdin.take().unwrap();
        input2.write_all(b"x").unwrap();
        drop(input2);
        assert!(child2.wait().unwrap().success());
        assert_eq!(runtime2.begin_call(&policy2, &ticket2, "req-revoked", "x").unwrap_err(), Error::Denied);

        let room3 = Room::new("callback-panic");
        let (policy3, mut runtime3, ticket3, _, _) = setup(&room3, "synthetic-count");
        runtime3.listen(&policy3, &ticket3, "cb-panic").unwrap();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = runtime3.dispatch_callback(&policy3, &ticket3, "cb-panic", || panic!("synthetic callback panic"));
        }));
        assert!(panicked.is_err());
        assert!(matches!(runtime3.status(&policy3).unwrap(), Transition::Active(_)));
        runtime3.listen(&policy3, &ticket3, "cb-after-panic").unwrap();
        runtime3.dispatch_callback(&policy3, &ticket3, "cb-after-panic", || {}).unwrap();
        assert!(counts.locks.load(Ordering::SeqCst) > 0);
        println!("TOOL_SWITCH task_lock=held_by_child switch_event_begin_listen=locked emergency_stop=immediate revoke=immediate callback_panic=lock_released");
    }

    #[test]
    fn durable_claims_survive_restart_and_two_processes_claim_once() {
        let room = Room::new("claims");
        let (policy, mut runtime, ticket, _, _) = setup(&room, "synthetic-count");
        runtime.listen(&policy, &ticket, "cb-shared").unwrap();
        let call = runtime.begin_call(&policy, &ticket, "call-shared", "旅行").unwrap();
        runtime.call_event(&policy, &ticket, &call, "ev-shared", "旅行").unwrap();
        let status = ProcessCommand::new(child_exe())
            .args(["--exact", "tool_service::tests::child_fixture_modes"])
            .env(CHILD_MODE, "claims")
            .env(CHILD_ROOT, &room.0)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(0), "child duplicate/fresh claim scenario must pass");
        let run_race = |kind: &str, id: &str| {
            let spawn = || {
                ProcessCommand::new(child_exe())
                    .args(["--exact", "tool_service::tests::child_fixture_modes"])
                    .env(CHILD_MODE, "race")
                    .env(CHILD_ROOT, &room.0)
                    .env(CHILD_KIND, kind)
                    .env(CHILD_ID, id)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap()
            };
            let mut a = spawn();
            let mut b = spawn();
            let prefix = format!("race-ready-{id}-");
            let ready_count = || {
                fs::read_dir(&room.0)
                    .unwrap()
                    .filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().starts_with(&prefix))
                    .count()
            };
            for _ in 0..500 {
                if ready_count() >= 2 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(ready_count() >= 2, "race children did not reach the barrier for {id}");
            fs::write(room.0.join(format!("race-go-{id}")), b"go").unwrap();
            let mut codes = [a.wait().unwrap().code().unwrap(), b.wait().unwrap().code().unwrap()];
            codes.sort();
            assert_eq!(codes, [0, 2]);
        };
        run_race("request", "race-request");
        run_race("event", "race-event");
        assert_eq!(result_count(&room.0), 1);
        println!("TOOL_SWITCH durable_claims=restart_duplicate_and_two_process_races one_fresh_one_duplicate=1");
    }
}
