//! Built-in-only synthetic model service contract and handoff timing.
//!
//! This module provides two deterministic, compiled-in model implementations
//! reached only through the bound `model.generate` capability at interface
//! version 1. It never installs or loads third-party code, opens a network or
//! cloud connection, or performs identity/person recognition. Every model,
//! device, credential and authorization here is a synthetic fixture.
//!
//! A trusted host supplies durable storage, an exclusive task lock and the
//! real policy. Results and receipts are durable log records; a result whose
//! commit acknowledgement was lost must be read back read-only and explicitly
//! confirmed before further work is allowed.

use crate::{
    policy::{Permit, Policy, Scope},
    services::{Capability, Registry, Service},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, io::Read};

pub const CAPABILITY_NAME: &str = "model.generate";
pub const INTERFACE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelBinding {
    pub package: String,
    pub package_version: String,
    pub capability: String,
    pub interface_version: u32,
}

impl ModelBinding {
    pub fn supported(&self) -> bool {
        model_binding(&self.package, &self.capability, self.interface_version).as_ref() == Some(self)
    }
}

/// Resolve a compiled-in package only when the requested capability name and
/// interface version match the registered built-in declaration.
pub fn model_binding(package: &str, capability: &str, interface_version: u32) -> Option<ModelBinding> {
    if capability != CAPABILITY_NAME || interface_version != INTERFACE_VERSION {
        return None;
    }
    let declared = Capability { name: CAPABILITY_NAME.into(), version: INTERFACE_VERSION };
    let mut registry = Registry::default();
    for name in BUILT_INS {
        registry
            .register(Service {
                package: (*name).into(),
                capability: declared.clone(),
                required: vec![],
                optional: vec![],
            })
            .expect("distinct built-in model packages");
    }
    let requested = Capability { name: capability.into(), version: interface_version };
    let bindings = HashMap::from([(declared.clone(), package.to_owned())]);
    let service = registry.resolve(&requested, &bindings).ok()?.pop()?;
    Some(ModelBinding {
        package: service.package,
        package_version: "1.0.0".into(),
        capability: service.capability.name,
        interface_version: service.capability.version,
    })
}

const BUILT_INS: [&str; 2] = ["synthetic-brief", "synthetic-outline"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinModel {
    pub binding: ModelBinding,
    pub deterministic: bool,
    pub network: bool,
    pub identity_recognition: bool,
}

/// Metadata for the two compiled-in synthetic implementations. Querying this
/// never starts work, reads personal data or grants permission.
pub fn built_in_models() -> Vec<BuiltinModel> {
    BUILT_INS
        .into_iter()
        .map(|name| BuiltinModel {
            binding: model_binding(name, CAPABILITY_NAME, INTERFACE_VERSION).expect("built-in declaration"),
            deterministic: true,
            network: false,
            identity_recognition: false,
        })
        .collect()
}

/// Deterministic text-only output. Both built-ins transform only the given
/// synthetic prompt; neither identifies people, keeps state or reaches a network.
pub fn generate(binding: &ModelBinding, prompt: &str) -> Result<String, Error> {
    if !binding.supported() {
        return Err(Error::Invalid);
    }
    let normalized = prompt.trim();
    if normalized.is_empty() || normalized.chars().count() > 1024 {
        return Err(Error::Invalid);
    }
    Ok(match binding.package.as_str() {
        "synthetic-brief" => {
            let preview: String = normalized.chars().take(24).collect();
            format!("简报[{}字]：{preview}", normalized.chars().count())
        }
        "synthetic-outline" => {
            let terms: Vec<String> = normalized
                .split(|c: char| c.is_whitespace() || "，,。.;；、".contains(c))
                .filter(|s| !s.is_empty())
                .take(4)
                .map(|s| s.chars().take(12).collect())
                .collect();
            let terms = if terms.is_empty() { vec!["（无词）".to_owned()] } else { terms };
            let lines = terms
                .iter()
                .enumerate()
                .map(|(i, t)| format!("{}. {t}", i + 1))
                .collect::<Vec<_>>()
                .join("\n");
            format!("提纲[{}项]：\n{lines}", terms.len())
        }
        _ => return Err(Error::Invalid),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    instance: [u8; 16],
    generation: u64,
    binding: ModelBinding,
}

impl Ticket {
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn binding(&self) -> &ModelBinding {
        &self.binding
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenerationTicket {
    instance: [u8; 16],
    generation: u64,
    sequence: u64,
    request: String,
    binding: ModelBinding,
}

impl GenerationTicket {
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    Stopped,
}

/// Trusted receipt produced only after the durable log accepted the outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub request: String,
    pub package: String,
    pub package_version: String,
    pub capability: String,
    pub interface_version: u32,
    pub generation: u64,
    pub outcome: Outcome,
    pub digest: Option<String>,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settled {
    pub receipt: Receipt,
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
        package: String,
        capability: String,
        interface_version: u32,
    },
    SwitchRequested {
        generation: u64,
        package: String,
        capability: String,
        interface_version: u32,
        request: Option<String>,
        stop_sequence: Option<u64>,
    },
    GenerationStarted {
        generation: u64,
        request: String,
        package: String,
    },
    ResultStored {
        receipt: Receipt,
    },
    Stopped {
        receipt: Receipt,
    },
    Confirmed {
        receipt: Receipt,
    },
}

/// Trusted host storage boundary. Implementations must hold one exclusive task
/// lock per scope, atomically claim ids, append immutable durable log records and
/// keep results immutable. An error from a committing operation is uncertain and
/// may have landed; callers must never retry it as fresh work.
pub trait Journal: Send {
    /// Non-blocking exclusive task lock for this scope.
    fn lock(&mut self, scope: &Scope) -> Result<(), ()>;
    fn unlock(&mut self, scope: &Scope);
    fn ready(&mut self, scope: &Scope) -> Result<(), ()>;
    fn claim(&mut self, scope: &Scope, kind: ClaimKind, id: &str) -> Result<Claim, ()>;
    fn record(&mut self, scope: &Scope, event: &Event) -> Result<(), ()>;
    /// Persist the output once together with its completion receipt.
    fn store_result(&mut self, scope: &Scope, request: &str, output: &str, receipt: &Receipt) -> Result<(), ()>;
    /// Read-only lookup; never writes, repairs or regenerates a result.
    fn read_result(&mut self, scope: &Scope, request: &str) -> Result<Option<String>, ()>;
    /// Durably record the explicit confirmation after read-only reconciliation.
    fn confirm(&mut self, scope: &Scope, receipt: &Receipt) -> Result<(), ()>;
}

struct Inflight {
    ticket: GenerationTicket,
    prompt: String,
}

struct Unknown {
    receipt: Receipt,
}

/// In-process model service state machine. The trusted host serializes calls
/// with the task lock supplied by `Journal` and owns all real side effects.
pub struct ModelRuntime {
    instance: [u8; 16],
    generation: u64,
    scope: Scope,
    permit: Permit,
    active: Option<ModelBinding>,
    waiting_target: Option<ModelBinding>,
    inflight: Option<Inflight>,
    sequence: u64,
    waiting: Option<StopTicket>,
    waiting_switch: bool,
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

impl ModelRuntime {
    /// Activate one compiled-in model under a synthetic scope. Only the exact
    /// capability name and interface version are accepted.
    pub fn new(
        policy: &Policy,
        scope: Scope,
        package: &str,
        capability: &str,
        interface_version: u32,
        mut journal: Box<dyn Journal>,
    ) -> Result<(Self, Ticket), Error> {
        if scope.page != "model"
            || scope.action != "model.use"
            || [&scope.user, &scope.device, &scope.task, &scope.resource]
                .iter()
                .any(|s| s.is_empty() || s.len() > 256)
        {
            return Err(Error::Invalid);
        }
        let binding = model_binding(package, capability, interface_version).ok_or(Error::Invalid)?;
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
                .record(
                    &scope,
                    &Event::Activated {
                        generation: 1,
                        package: binding.package.clone(),
                        capability: binding.capability.clone(),
                        interface_version: binding.interface_version,
                    },
                )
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
                waiting_target: None,
                inflight: None,
                sequence: 0,
                waiting: None,
                waiting_switch: false,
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
        let result = f(self);
        self.journal.unlock(&self.scope);
        result
    }

    fn ticket(&self) -> Option<Ticket> {
        self.active.as_ref().map(|binding| Ticket {
            instance: self.instance,
            generation: self.generation,
            binding: binding.clone(),
        })
    }

    fn transition(&self) -> Transition {
        if let Some(stop) = &self.waiting {
            Transition::Waiting {
                stop: stop.clone(),
                request: self
                    .inflight
                    .as_ref()
                    .map(|i| i.ticket.request.clone())
                    .unwrap_or_default(),
                target: self.waiting_target.as_ref().map(|b| b.package.clone()),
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

    /// Idle switches activate immediately. An in-flight generation fences new
    /// work immediately and waits for either its single completion or a trusted
    /// safe-stop receipt before activating the replacement.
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
            let binding = model_binding(package, capability, interface_version).ok_or(Error::Invalid)?;
            let generation = this.generation.checked_add(1).ok_or(Error::Invalid)?;
            let inflight = this
                .inflight
                .as_ref()
                .map(|i| (i.ticket.request.clone(), i.ticket.sequence));
            this.journal
                .record(
                    &this.scope,
                    &Event::SwitchRequested {
                        generation,
                        package: binding.package.clone(),
                        capability: binding.capability.clone(),
                        interface_version: binding.interface_version,
                        request: inflight.as_ref().map(|(request, _)| request.clone()),
                        stop_sequence: inflight.as_ref().map(|(_, sequence)| *sequence),
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            this.generation = generation;
            this.callbacks.clear();
            this.active = None;
            match inflight {
                Some((_, sequence)) => {
                    this.waiting_target = Some(binding);
                    this.waiting = Some(StopTicket { instance: this.instance, generation, sequence });
                    this.waiting_switch = true;
                }
                None => {
                    this.waiting_target = None;
                    this.waiting = None;
                    this.waiting_switch = false;
                    this.active = Some(binding);
                }
            }
            Ok(this.transition())
        })
    }

    /// Start one synthetic generation under an active ticket. A request id is
    /// durably claimed once and can never be resubmitted as fresh work.
    pub fn begin_generation(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        request: &str,
        prompt: &str,
    ) -> Result<GenerationTicket, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if this.inflight.is_some() {
                return Err(Error::Busy);
            }
            if !valid_id(request) {
                return Err(Error::Invalid);
            }
            if prompt.trim().is_empty() || prompt.chars().count() > 1024 {
                return Err(Error::Invalid);
            }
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
            let ticket = GenerationTicket {
                instance: this.instance,
                generation: ticket.generation,
                sequence,
                request: request.to_owned(),
                binding: ticket.binding.clone(),
            };
            this.inflight = Some(Inflight { ticket: ticket.clone(), prompt: prompt.to_owned() });
            this.journal
                .record(
                    &this.scope,
                    &Event::GenerationStarted {
                        generation: ticket.generation,
                        request: request.to_owned(),
                        package: ticket.binding.package.clone(),
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            Ok(ticket)
        })
    }

    /// Complete the single in-flight generation. Completion is accepted while
    /// waiting for a switch, but never after a stop or after handoff. If the
    /// durable result commit has an unknown outcome the runtime blocks and only
    /// read-only reconciliation followed by explicit confirmation can settle it.
    pub fn complete_generation(
        &mut self,
        policy: &Policy,
        generation: &GenerationTicket,
    ) -> Result<Settled, Error> {
        self.with_lock(|this| {
            if this.blocked {
                return Err(Error::Blocked);
            }
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let inflight = this.inflight.as_ref().ok_or(Error::Stale)?;
            if generation.instance != this.instance
                || generation.sequence != inflight.ticket.sequence
                || generation.generation != inflight.ticket.generation
                || generation.request != inflight.ticket.request
                || generation.binding != inflight.ticket.binding
            {
                return Err(Error::Stale);
            }
            if this.waiting.is_some() {
                if !this.waiting_switch {
                    return Err(Error::Stale);
                }
            } else if generation.generation != this.generation
                || this.active.as_ref() != Some(&inflight.ticket.binding)
            {
                return Err(Error::Stale);
            }
            let output = generate(&inflight.ticket.binding, &inflight.prompt)?;
            let output_digest = digest(output.as_bytes());
            let receipt = Receipt {
                request: inflight.ticket.request.clone(),
                package: inflight.ticket.binding.package.clone(),
                package_version: inflight.ticket.binding.package_version.clone(),
                capability: inflight.ticket.binding.capability.clone(),
                interface_version: inflight.ticket.binding.interface_version,
                generation: inflight.ticket.generation,
                outcome: Outcome::Completed,
                digest: Some(output_digest),
                sequence: inflight.ticket.sequence,
            };
            match this.journal.store_result(
                &this.scope,
                &inflight.ticket.request,
                &output,
                &receipt,
            ) {
                Ok(()) => {
                    let transition = this.finish(policy);
                    Ok(Settled { receipt, transition })
                }
                Err(()) => {
                    this.blocked = true;
                    this.unknown = Some(Unknown { receipt });
                    Err(Error::Unknown)
                }
            }
        })
    }

    /// Trusted host acknowledgement that the in-flight generation was safely
    /// stopped. The durable log must accept the stop receipt before any pending
    /// replacement is activated. An uncertain stop receipt blocks retries.
    /// This remains available after revocation, but a revoked scope can never
    /// activate the replacement.
    pub fn safe_stop(&mut self, policy: &Policy, stop: &StopTicket) -> Result<Settled, Error> {
        self.with_lock(|this| {
            if this.stop_uncertain || this.unknown.is_some() {
                return Err(Error::Blocked);
            }
            if this.waiting.as_ref() != Some(stop) {
                return Err(Error::Stale);
            }
            let inflight = this.inflight.as_ref().ok_or(Error::Stale)?;
            let receipt = Receipt {
                request: inflight.ticket.request.clone(),
                package: inflight.ticket.binding.package.clone(),
                package_version: inflight.ticket.binding.package_version.clone(),
                capability: inflight.ticket.binding.capability.clone(),
                interface_version: inflight.ticket.binding.interface_version,
                generation: inflight.ticket.generation,
                outcome: Outcome::Stopped,
                digest: None,
                sequence: inflight.ticket.sequence,
            };
            this.journal
                .record(&this.scope, &Event::Stopped { receipt: receipt.clone() })
                .map_err(|_| {
                    this.blocked = true;
                    this.stop_uncertain = true;
                    Error::Journal
                })?;
            this.blocked = false;
            let transition = this.finish_stop(policy, true);
            Ok(Settled { receipt, transition })
        })
    }

    fn finish_stop(&mut self, policy: &Policy, activate_pending: bool) -> Transition {
        self.inflight = None;
        let target = self.waiting_target.take();
        self.waiting = None;
        self.waiting_switch = false;
        if activate_pending
            && !self.blocked
            && self.active.is_none()
            && target.is_some()
            && policy.current(&self.permit, &self.scope)
        {
            self.active = target;
        }
        self.transition()
    }

    fn finish(&mut self, policy: &Policy) -> Transition {
        self.finish_stop(policy, true)
    }

    /// Read-only reconciliation of an unknown result. It must not write or
    /// regenerate anything; a matching digest is remembered for confirmation.
    pub fn reconcile_read(&mut self, policy: &Policy) -> Result<Reconcile, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let unknown = this.unknown.as_ref().ok_or(Error::Stale)?;
            let expected = unknown.receipt.digest.clone().ok_or(Error::Invalid)?;
            let request = unknown.receipt.request.clone();
            match this.journal.read_result(&this.scope, &request) {
                Err(()) => Err(Error::Journal),
                Ok(None) => {
                    this.reconciled = None;
                    Ok(Reconcile::NotFound)
                }
                Ok(Some(output)) => {
                    let actual = digest(output.as_bytes());
                    if actual == expected {
                        this.reconciled = Some(actual.clone());
                        Ok(Reconcile::Found { digest: actual })
                    } else {
                        this.reconciled = None;
                        Ok(Reconcile::Mismatch)
                    }
                }
            }
        })
    }

    /// Confirm a previously reconciled result. There is no second result write;
    /// only a durable confirmation receipt is appended.
    pub fn confirm_reconciled(&mut self, policy: &Policy) -> Result<Settled, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let unknown = this.unknown.as_ref().ok_or(Error::Stale)?;
            let expected = unknown.receipt.digest.clone().ok_or(Error::Invalid)?;
            if this.reconciled.as_deref() != Some(expected.as_str()) {
                return Err(Error::Invalid);
            }
            let receipt = unknown.receipt.clone();
            if this.journal.confirm(&this.scope, &receipt).is_err() {
                return Err(Error::Unknown);
            }
            this.unknown = None;
            this.reconciled = None;
            this.blocked = false;
            let transition = this.finish(policy);
            Ok(Settled { receipt, transition })
        })
    }

    /// Immediate local stop, independent of the task lock and of any live
    /// ticket. In-flight work is fenced at once and needs a trusted safe-stop
    /// receipt before Stopped is reported.
    pub fn emergency_stop(&mut self) -> Transition {
        self.halt()
    }

    /// Revocation first, then immediate local stop. Re-granting never
    /// resurrects an old ticket or a pending replacement.
    pub fn revoke(&mut self, policy: &mut Policy) -> Transition {
        policy.revoke(&self.scope);
        self.halt()
    }

    fn halt(&mut self) -> Transition {
        self.callbacks.clear();
        self.waiting_target = None;
        self.active = None;
        self.waiting_switch = false;
        if self.inflight.is_some() && self.waiting.is_none() {
            self.generation = self.generation.saturating_add(1);
            let sequence = self.inflight.as_ref().map(|i| i.ticket.sequence).unwrap_or(0);
            self.waiting = Some(StopTicket { instance: self.instance, generation: self.generation, sequence });
        }
        self.transition()
    }

    /// Register a completion callback id for the current generation. Callback
    /// ids are durably claimed once and cannot be reused after a handoff.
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

    /// Deliver a callback once. Old-generation tickets and callbacks are stale
    /// after handoff, and a repeated delivery of the same id is rejected.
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
            callback();
            Ok(())
        })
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
    const FAULT_READ: u8 = 5;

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
            // It tests host exclusion without relying on inherited OS file locks.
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
            for name in ["claims", "results"] {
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
        fn store_result(&mut self, scope: &Scope, request: &str, output: &str, receipt: &Receipt) -> Result<(), ()> {
            self.counts.stores.fetch_add(1, Ordering::SeqCst);
            let fault = self.fault.load(Ordering::SeqCst);
            if fault == FAULT_STORE_BEFORE {
                return Err(());
            }
            let path = self.root.join("results").join(Self::name(scope, "result", request));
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
        fn read_result(&mut self, scope: &Scope, request: &str) -> Result<Option<String>, ()> {
            self.counts.reads.fetch_add(1, Ordering::SeqCst);
            if self.fault.load(Ordering::SeqCst) == FAULT_READ {
                return Err(());
            }
            let path = self.root.join("results").join(Self::name(scope, "result", request));
            match fs::read_to_string(path) {
                Ok(output) => Ok(Some(output)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(_) => Err(()),
            }
        }
        fn confirm(&mut self, _: &Scope, receipt: &Receipt) -> Result<(), ()> {
            self.counts.confirms.fetch_add(1, Ordering::SeqCst);
            self.append(&Event::Confirmed { receipt: receipt.clone() })
        }
    }

    struct Room(PathBuf);
    impl Room {
        fn new(tag: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let mut nonce = [0u8; 8];
            std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce)).unwrap();
            let path = PathBuf::from(std::env::temp_dir()).join(format!(
                "pawko-model-{tag}-{}-{:x}-{}",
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
            page: "model".into(),
            action: "model.use".into(),
            task: "synthetic-task".into(),
            resource: "synthetic-model".into(),
        }
    }

    fn setup(room: &Room, package: &str) -> (Policy, ModelRuntime, Ticket, Arc<AtomicU8>, Arc<Counts>) {
        let fault = Arc::new(AtomicU8::new(FAULT_NONE));
        let counts = Arc::new(Counts::default());
        let mut policy = Policy::default();
        policy.grant(scope());
        let journal = FileJournal::new(room.0.clone(), fault.clone(), counts.clone());
        let (runtime, ticket) =
            ModelRuntime::new(&policy, scope(), package, CAPABILITY_NAME, INTERFACE_VERSION, Box::new(journal)).unwrap();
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
        let path = root.join("results").join(FileJournal::name(&scope, "result", request));
        fs::read(path).ok().map(|bytes| digest(&bytes))
    }

    #[test]
    fn builtin_contract_binds_name_and_interface_version_with_two_deterministic_models() {
        let models = built_in_models();
        assert_eq!(models.len(), 2);
        for model in &models {
            assert_eq!(model.binding.capability, CAPABILITY_NAME);
            assert_eq!(model.binding.interface_version, 1);
            assert!(model.binding.supported());
            assert!(model.deterministic && !model.network && !model.identity_recognition);
        }
        assert_eq!(model_binding("synthetic-brief", "model.generate", 1).unwrap().package, "synthetic-brief");
        assert_eq!(model_binding("synthetic-outline", "model.generate", 1).unwrap().package, "synthetic-outline");
        assert!(model_binding("synthetic-brief", "album.export", 1).is_none());
        assert!(model_binding("synthetic-brief", "model.generate", 2).is_none());
        assert!(model_binding("synthetic-brief", "model.generate", 0).is_none());
        for rejected in ["third-party", "cloud-gpt", "remote:http://model", "../synthetic-brief", ""] {
            assert!(model_binding(rejected, "model.generate", 1).is_none());
        }
        let brief = model_binding("synthetic-brief", "model.generate", 1).unwrap();
        let outline = model_binding("synthetic-outline", "model.generate", 1).unwrap();
        let prompt = "旅行 相册 计划";
        let a1 = generate(&brief, prompt).unwrap();
        let a2 = generate(&brief, prompt).unwrap();
        let b1 = generate(&outline, prompt).unwrap();
        let b2 = generate(&outline, prompt).unwrap();
        assert_eq!(a1, a2);
        assert_eq!(b1, b2);
        assert_ne!(a1, b1);
        assert!(a1.contains("旅行") && b1.contains("1. 旅行") && b1.contains("2. 相册"));
        assert_eq!(generate(&brief, "   "), Err(Error::Invalid));
        assert_eq!(generate(&brief, &"字".repeat(1025)), Err(Error::Invalid));
        let mut forged = brief.clone();
        forged.interface_version = 2;
        assert_eq!(generate(&forged, prompt), Err(Error::Invalid));
        let person = generate(&brief, "识别照片中的人是谁").unwrap();
        assert_eq!(person, "简报[9字]：识别照片中的人是谁");
        assert!(!person.contains("身份") && !person.contains("姓名"));
        println!(
            "MODEL_SWITCH capability=model.generate@1 builtins=2 deterministic=true network=false identity_recognition=false"
        );
    }

    #[test]
    fn idle_switch_activates_new_builtin_and_rejects_old_ticket_or_bad_binding() {
        let room = Room::new("idle");
        let (policy, mut runtime, old, _, count) = setup(&room, "synthetic-brief");
        let pre_before = runtime.begin_generation(&policy, &old, "req-before", "旅行 相册").unwrap();
        let first = runtime.complete_generation(&policy, &pre_before).unwrap();
        assert_eq!(first.receipt.outcome, Outcome::Completed);
        assert_eq!(first.receipt.package, "synthetic-brief");
        assert_eq!(result_count(&room.0), 1);

        assert_eq!(runtime.switch(&policy, &old, "synthetic-outline", "album.export", 1), Err(Error::Invalid));
        assert_eq!(runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 2), Err(Error::Invalid));
        assert_eq!(runtime.switch(&policy, &old, "third-party", "model.generate", 1), Err(Error::Invalid));
        let pre_mid = runtime.begin_generation(&policy, &old, "req-still-old", "x").unwrap();
        assert_eq!(pre_mid.generation(), 1);
        let pre = runtime.complete_generation(&policy, &pre_mid).unwrap();
        assert_eq!(pre.receipt.package, "synthetic-brief");

        let Transition::Active(fresh) = runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1).unwrap()
        else {
            panic!("expected immediate idle activation");
        };
        assert_eq!(fresh.binding().package, "synthetic-outline");
        assert_eq!(fresh.binding().capability, CAPABILITY_NAME);
        assert_eq!(fresh.binding().interface_version, 1);
        assert_eq!(fresh.generation(), 2);
        assert_ne!(old, fresh);
        assert_eq!(runtime.begin_generation(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.listen(&policy, &old, "cb-old"), Err(Error::Stale));
        let generation = runtime.begin_generation(&policy, &fresh, "req-after", "旅行 相册 计划").unwrap();
        let settled = runtime.complete_generation(&policy, &generation).unwrap();
        assert_eq!(settled.receipt.package, "synthetic-outline");
        assert_eq!(settled.receipt.digest, result_digest(&room.0, "req-after"));
        assert_eq!(result_count(&room.0), 3);
        let log = events(&room.0);
        assert!(log.iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, request: None, .. })));
        assert!(log.iter().any(|e| matches!(e, Event::ResultStored { receipt } if receipt.request == "req-after")));
        assert!(count.locks.load(Ordering::SeqCst) > 0 && count.unlocks.load(Ordering::SeqCst) > 0);
        println!("MODEL_SWITCH idle_switch=ok old_ticket=stale capability_mismatch=rejected version_mismatch=rejected third_party=rejected");
    }

    #[test]
    fn inflight_switch_waits_for_single_completion_then_fences_old_callbacks_and_duplicate_output() {
        let room = Room::new("inflight-complete");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-brief");
        runtime.listen(&policy, &old, "cb-1").unwrap();
        let generation = runtime.begin_generation(&policy, &old, "req-1", "旅行 相册").unwrap();
        let Transition::Waiting { stop, request, target } =
            runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1).unwrap()
        else {
            panic!("expected waiting for in-flight completion");
        };
        assert_eq!(request, "req-1");
        assert_eq!(target.as_deref(), Some("synthetic-outline"));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-blocked", "x"), Err(Error::Stale));
        let mut old_callback_ran = 0;
        assert_eq!(
            runtime.dispatch_callback(&policy, &old, "cb-1", || old_callback_ran += 1),
            Err(Error::Stale)
        );
        assert_eq!(old_callback_ran, 0);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Waiting { stop, request: "req-1".into(), target: Some("synthetic-outline".into()) });

        let settled = runtime.complete_generation(&policy, &generation).unwrap();
        assert_eq!(settled.receipt.outcome, Outcome::Completed);
        assert_eq!(settled.receipt.package, "synthetic-brief");
        assert_eq!(settled.receipt.generation, 1);
        assert_eq!(settled.receipt.digest, result_digest(&room.0, "req-1"));
        let Transition::Active(fresh) = settled.transition else {
            panic!("expected activation after completion receipt");
        };
        assert_eq!(fresh.binding().package, "synthetic-outline");
        assert_eq!(fresh.generation(), 2);

        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Stale));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.listen(&policy, &old, "cb-old"), Err(Error::Stale));
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-1", || old_callback_ran += 1), Err(Error::Stale));
        assert_eq!(old_callback_ran, 0);
        assert_eq!(runtime.listen(&policy, &fresh, "cb-1"), Err(Error::Duplicate));
        runtime.listen(&policy, &fresh, "cb-2").unwrap();
        let mut new_callback_ran = 0;
        runtime.dispatch_callback(&policy, &fresh, "cb-2", || new_callback_ran += 1).unwrap();
        assert_eq!(new_callback_ran, 1);
        assert_eq!(runtime.dispatch_callback(&policy, &fresh, "cb-2", || new_callback_ran += 1), Err(Error::Duplicate));
        assert_eq!(new_callback_ran, 1);
        assert_eq!(result_count(&room.0), 1);
        let log = events(&room.0);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::ResultStored { .. })).count(), 1);
        assert!(log.iter().any(|e| matches!(
            e,
            Event::ResultStored { receipt }
                if receipt.request == "req-1"
                    && receipt.outcome == Outcome::Completed
                    && receipt.digest == result_digest(&room.0, "req-1")
        )));
        assert!(log.iter().any(|e| matches!(e, Event::GenerationStarted { request, .. } if request == "req-1")));
        let next = runtime.begin_generation(&policy, &fresh, "req-2", "计划").unwrap();
        let done = runtime.complete_generation(&policy, &next).unwrap();
        assert_eq!(done.receipt.package, "synthetic-outline");
        assert_eq!(result_count(&room.0), 2);
        println!("MODEL_SWITCH inflight_completion=waited receipt=completed result_files=1 old_ticket=stale old_callback=stale duplicate_callback=duplicate next_generation=1");
    }

    #[test]
    fn inflight_switch_safe_stop_records_trusted_receipt_and_produces_no_old_result() {
        let room = Room::new("inflight-stop");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-brief");
        let generation = runtime.begin_generation(&policy, &old, "req-stop", "旅行").unwrap();
        let Transition::Waiting { stop, request, target } =
            runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1).unwrap()
        else {
            panic!("expected waiting");
        };
        assert_eq!(request, "req-stop");
        assert_eq!(target.as_deref(), Some("synthetic-outline"));
        let mut bad = stop.clone();
        bad.sequence += 1;
        assert_eq!(runtime.safe_stop(&policy, &bad), Err(Error::Stale));
        let settled = runtime.safe_stop(&policy, &stop).unwrap();
        assert_eq!(settled.receipt.outcome, Outcome::Stopped);
        assert_eq!(settled.receipt.digest, None);
        assert_eq!(settled.receipt.request, "req-stop");
        assert_eq!(settled.receipt.package, "synthetic-brief");
        assert_eq!(settled.receipt.generation, 1);
        let Transition::Active(fresh) = settled.transition else {
            panic!("expected activation after stop receipt");
        };
        assert_eq!(fresh.binding().package, "synthetic-outline");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Stale));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-old", "x"), Err(Error::Stale));
        assert_eq!(runtime.safe_stop(&policy, &stop), Err(Error::Stale));
        assert!(events(&room.0).iter().any(|e| matches!(
            e,
            Event::Stopped { receipt }
                if receipt.request == "req-stop"
                    && receipt.outcome == Outcome::Stopped
                    && receipt.digest.is_none()
                    && receipt.capability == CAPABILITY_NAME
                    && receipt.interface_version == 1
        )));
        let next = runtime.begin_generation(&policy, &fresh, "req-new", "旅行").unwrap();
        let done = runtime.complete_generation(&policy, &next).unwrap();
        assert_eq!(done.receipt.package, "synthetic-outline");
        assert_eq!(result_count(&room.0), 1);
        println!("MODEL_SWITCH inflight_safe_stop=waited receipt=stopped old_binding=synthetic-brief result_files=0 old_callback=stale next_generation=1");
    }

    #[test]
    fn uncertain_stop_receipt_cannot_be_retried_or_activate_replacement() {
        let room = Room::new("stop-uncertain");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-brief");
        let generation = runtime.begin_generation(&policy, &old, "req-stop", "旅行").unwrap();
        let Transition::Waiting { stop, .. } =
            runtime.switch(&policy, &old, "synthetic-outline", CAPABILITY_NAME, INTERFACE_VERSION).unwrap()
        else {
            panic!("expected waiting for stop");
        };
        fault.store(FAULT_RECORD_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.safe_stop(&policy, &stop), Err(Error::Journal));
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        let before = fs::read(room.0.join("log")).unwrap();
        let records_before = counts.records.load(Ordering::SeqCst);

        fault.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(runtime.safe_stop(&policy, &stop), Err(Error::Blocked));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Blocked));
        assert_eq!(counts.records.load(Ordering::SeqCst), records_before);
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(result_count(&room.0), 0);
    }

    #[test]
    fn unknown_result_requires_read_only_reconcile_then_confirm_without_second_output() {
        let room = Room::new("unknown-found");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-brief");
        let generation = runtime.begin_generation(&policy, &old, "req-unknown", "旅行 相册").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Unknown));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-new", "x"), Err(Error::Blocked));
        assert_eq!(runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1), Err(Error::Blocked));
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Blocked));
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(result_count(&room.0), 1);
        let before = fs::read(&room.0.join("log")).unwrap();
        fault.store(FAULT_READ, Ordering::SeqCst);
        assert_eq!(runtime.reconcile_read(&policy), Err(Error::Journal));
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(counts.confirms.load(Ordering::SeqCst), 0);
        assert_eq!(fs::read(&room.0.join("log")).unwrap(), before);
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let records_before = counts.records.load(Ordering::SeqCst);
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let stores_before = counts.stores.load(Ordering::SeqCst);
        let reads_before = counts.reads.load(Ordering::SeqCst);
        let reconciled = runtime.reconcile_read(&policy).unwrap();
        let Reconcile::Found { digest: found } = reconciled else {
            panic!("expected stored result to reconcile");
        };
        assert_eq!(Some(found.clone()), result_digest(&room.0, "req-unknown"));
        assert_eq!(fs::read(&room.0.join("log")).unwrap(), before);
        assert_eq!(counts.records.load(Ordering::SeqCst), records_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.reads.load(Ordering::SeqCst), reads_before + 1);
        assert_eq!(result_count(&room.0), 1);

        let settled = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(settled.receipt.outcome, Outcome::Completed);
        assert_eq!(settled.receipt.request, "req-unknown");
        assert_eq!(settled.receipt.digest.as_deref(), Some(found.as_str()));
        assert!(matches!(settled.transition, Transition::Active(_)));
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before + 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        assert_eq!(runtime.reconcile_read(&policy), Err(Error::Stale));
        assert_eq!(result_digest(&room.0, "req-unknown"), Some(found.clone()));
        assert!(events(&room.0).iter().any(|e| matches!(e, Event::Confirmed { receipt } if receipt.request == "req-unknown")));
        let fresh = runtime.status(&policy).unwrap();
        let Transition::Active(fresh) = fresh else {
            panic!("expected active after confirm");
        };
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let next = runtime.begin_generation(&policy, &fresh, "req-after-confirm", "x").unwrap();
        assert_eq!(runtime.complete_generation(&policy, &next).unwrap().receipt.package, "synthetic-brief");
        assert_eq!(result_count(&room.0), 2);
        println!("MODEL_SWITCH unknown=stored reconcile=read_only_matching_confirm=ok extra_result_writes=0 result_files=1");
    }

    #[test]
    fn unknown_result_during_inflight_switch_confirms_pending_handoff_once() {
        let room = Room::new("unknown-switch");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-brief");
        let generation = runtime.begin_generation(&policy, &old, "req-switch-unknown", "旅行").unwrap();
        let Transition::Waiting { stop, request, target } =
            runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1).unwrap()
        else {
            panic!("expected waiting");
        };
        assert_eq!(request, "req-switch-unknown");
        assert_eq!(target.as_deref(), Some("synthetic-outline"));
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 1);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result");
        };
        let settled = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(settled.receipt.generation, 1);
        assert_eq!(settled.receipt.package, "synthetic-brief");
        assert_eq!(settled.receipt.digest.as_deref(), Some(found.as_str()));
        let Transition::Active(fresh) = settled.transition else {
            panic!("expected pending handoff activation after confirm");
        };
        assert_eq!(fresh.binding().package, "synthetic-outline");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Stale));
        assert_eq!(runtime.safe_stop(&policy, &stop), Err(Error::Stale));
        assert_eq!(result_count(&room.0), 1);
        let log = events(&room.0);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::ResultStored { .. })).count(), 1);
        assert_eq!(log.iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert!(!log.iter().any(|e| matches!(e, Event::Stopped { .. })));
        println!("MODEL_SWITCH unknown_during_switch=reconciled_confirmed pending_activated=1 old_ticket=stale result_files=1");
    }

    #[test]
    fn unknown_missing_result_is_blocked_and_cannot_be_confirmed_or_regenerated() {
        let room = Room::new("unknown-missing");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-brief");
        let generation = runtime.begin_generation(&policy, &old, "req-missing", "旅行").unwrap();
        fault.store(FAULT_STORE_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.reconcile_read(&policy), Ok(Reconcile::NotFound));
        let confirms = counts.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.begin_generation(&policy, &old, "req-again", "x"), Err(Error::Blocked));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        println!("MODEL_SWITCH unknown_missing=not_found confirm=rejected blocked=1 result_files=0");
    }

    #[test]
    fn revocation_and_emergency_stop_fence_immediately_without_lock_or_restart() {
        let room = Room::new("revoke");
        let (mut policy, mut runtime, old, _, _) = setup(&room, "synthetic-brief");
        runtime.listen(&policy, &old, "cb-revoked").unwrap();
        let generation = runtime.begin_generation(&policy, &old, "req-revoke", "旅行").unwrap();
        let Transition::Waiting { stop, .. } = runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1).unwrap()
        else {
            panic!("expected waiting switch");
        };
        let Transition::Waiting { stop: revoke_stop, target, .. } = runtime.revoke(&mut policy) else {
            panic!("expected waiting stop after revocation");
        };
        assert_eq!(target, None);
        assert_eq!(revoke_stop, stop);
        assert_eq!(runtime.begin_generation(&policy, &old, "req-after-revoke", "x"), Err(Error::Denied));
        assert_eq!(runtime.complete_generation(&policy, &generation), Err(Error::Denied));
        let mut callback_ran = 0;
        assert_eq!(
            runtime.dispatch_callback(&policy, &old, "cb-revoked", || callback_ran += 1),
            Err(Error::Denied)
        );
        assert_eq!(callback_ran, 0);
        assert_eq!(runtime.safe_stop(&policy, &revoke_stop).unwrap().transition, Transition::Stopped);
        policy.grant(scope());
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Stopped);
        assert_eq!(runtime.begin_generation(&policy, &old, "req-regrant", "x"), Err(Error::Denied));
        assert_eq!(result_count(&room.0), 0);
        assert!(events(&room.0).iter().any(|e| matches!(e, Event::Stopped { receipt } if receipt.request == "req-revoke")));

        let room2 = Room::new("emergency");
        let (policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-brief");
        let gen2 = runtime2.begin_generation(&policy2, &ticket2, "req-emergency", "旅行").unwrap();
        let Transition::Waiting { stop: emergency_stop, target: none_target, .. } = runtime2.emergency_stop() else {
            panic!("expected immediate waiting stop");
        };
        assert_eq!(none_target, None);
        assert_eq!(runtime2.begin_generation(&policy2, &ticket2, "req-during-stop", "x"), Err(Error::Stale));
        assert_eq!(runtime2.complete_generation(&policy2, &gen2), Err(Error::Stale));
        let stopped = runtime2.safe_stop(&policy2, &emergency_stop).unwrap();
        assert_eq!(stopped.transition, Transition::Stopped);
        assert_eq!(stopped.receipt.outcome, Outcome::Stopped);
        assert_eq!(result_count(&room2.0), 0);
        assert_eq!(runtime2.emergency_stop(), Transition::Stopped);
        println!("MODEL_SWITCH revoke=immediate pending_cancelled=1 old_ticket=denied old_callback=denied regrant_no_resurrect=1 emergency_stop=immediate result_files=0");
    }

    #[test]
    fn record_failure_blocks_without_partial_switch_and_emergency_stop_still_fences() {
        let room = Room::new("log-failure");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-brief");
        fault.store(FAULT_RECORD_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1), Err(Error::Journal));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-blocked", "x"), Err(Error::Blocked));
        assert_eq!(runtime.emergency_stop(), Transition::Stopped);
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert!(!events(&room.0).iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, .. })));
        println!("MODEL_SWITCH log_failure=blocked partial_switch=0 emergency_stop=stopped_without_restart");
    }

    const CHILD_MODE: &str = "PAWKO_MODEL_CHILD_MODE";
    const CHILD_ROOT: &str = "PAWKO_MODEL_CHILD_ROOT";
    const CHILD_KIND: &str = "PAWKO_MODEL_CHILD_KIND";
    const CHILD_ID: &str = "PAWKO_MODEL_CHILD_ID";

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
                    _ => ClaimKind::Request,
                };
                let id = std::env::var(CHILD_ID).unwrap();
                journal.ready(&scope).unwrap();
                let code = match journal.claim(&scope, kind, &id) {
                    Ok(Claim::Fresh) => 0,
                    Ok(Claim::Duplicate) => 2,
                    Err(()) => 3,
                };
                std::process::exit(code);
            }
            "runtime-claim" => {
                let mut policy = Policy::default();
                policy.grant(scope.clone());
                let (mut runtime, ticket) = ModelRuntime::new(
                    &policy,
                    scope.clone(),
                    "synthetic-brief",
                    CAPABILITY_NAME,
                    INTERFACE_VERSION,
                    Box::new(journal),
                )
                .unwrap();
                let id = std::env::var(CHILD_ID).unwrap();
                let result = match std::env::var(CHILD_KIND).as_deref() {
                    Ok("callback") => runtime.listen(&policy, &ticket, &id),
                    _ => runtime.begin_generation(&policy, &ticket, &id, "child").map(|_| ()),
                };
                let code = match result {
                    Ok(()) => 0,
                    Err(Error::Duplicate) => 2,
                    Err(Error::Locked) => 4,
                    Err(_) => 3,
                };
                std::process::exit(code);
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
            .args(["--exact", "model_service::tests::child_fixture_modes"])
            .env(CHILD_MODE, mode)
            .env(CHILD_ROOT, root)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap()
    }

    #[test]
    fn task_lock_contention_rejects_transitions_while_emergency_stop_stays_immediate() {
        let room = Room::new("lock");
        let (policy, mut runtime, old, _, counts) = setup(&room, "synthetic-brief");
        let mut child = spawn_child("lock", &room.0);
        let ready = room.0.join("lock-ready");
        for _ in 0..500 {
            if ready.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready.exists(), "lock child did not acquire task lock");
        assert_eq!(runtime.switch(&policy, &old, "synthetic-outline", "model.generate", 1), Err(Error::Locked));
        assert_eq!(runtime.begin_generation(&policy, &old, "req-locked", "x"), Err(Error::Locked));
        assert_eq!(runtime.listen(&policy, &old, "cb-locked"), Err(Error::Locked));
        let Transition::Active(still) = runtime.status(&policy).unwrap() else {
            panic!("expected unchanged active state");
        };
        assert_eq!(still, old);
        assert_eq!(runtime.emergency_stop(), Transition::Stopped);
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"x").unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
        assert_eq!(runtime.begin_generation(&policy, &old, "req-old", "x"), Err(Error::Stale));
        // Revocation also fences locally without waiting on the lock.
        let room2 = Room::new("lock-revoke");
        let (mut policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-brief");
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
        assert_eq!(runtime2.begin_generation(&policy2, &ticket2, "req-revoked", "x"), Err(Error::Denied));
        assert!(counts.locks.load(Ordering::SeqCst) > 0);
        println!("MODEL_SWITCH task_lock=held_by_child switch_begin_listen=locked emergency_stop=immediate revoke=immediate");
    }

    #[test]
    fn durable_claims_survive_restart_and_two_processes_claim_once() {
        let room = Room::new("claims");
        let (policy, mut runtime, ticket, _, _) = setup(&room, "synthetic-brief");
        runtime.listen(&policy, &ticket, "cb-shared").unwrap();
        runtime.begin_generation(&policy, &ticket, "req-shared", "hello").unwrap();
        // The child opens the same durable store without in-memory state.
        for (kind, id) in [("callback", "cb-shared"), ("request", "req-shared")] {
            let status = ProcessCommand::new(child_exe())
                .args(["--exact", "model_service::tests::child_fixture_modes"])
                .env(CHILD_MODE, "runtime-claim")
                .env(CHILD_ROOT, &room.0)
                .env(CHILD_KIND, kind)
                .env(CHILD_ID, id)
                .stdout(Stdio::null())
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(2), "child {kind} claim must be a duplicate");
        }
        let fresh = ProcessCommand::new(child_exe())
            .args(["--exact", "model_service::tests::child_fixture_modes"])
            .env(CHILD_MODE, "runtime-claim")
            .env(CHILD_ROOT, &room.0)
            .env(CHILD_KIND, "request")
            .env(CHILD_ID, "req-child-fresh")
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(fresh.code(), Some(0));

        // Two independent processes race the same atomic claim: exactly one wins.
        let run_race = || {
            ProcessCommand::new(child_exe())
                .args(["--exact", "model_service::tests::child_fixture_modes"])
                .env(CHILD_MODE, "race")
                .env(CHILD_ROOT, &room.0)
                .env(CHILD_KIND, "request")
                .env(CHILD_ID, "race-same")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        };
        let mut a = run_race();
        let mut b = run_race();
        let mut codes = [a.wait().unwrap().code().unwrap(), b.wait().unwrap().code().unwrap()];
        codes.sort();
        assert_eq!(codes, [0, 2]);
        assert_eq!(result_count(&room.0), 0);
        println!("MODEL_SWITCH durable_claims=restart_duplicate_and_two_process_race one_fresh_one_duplicate=1");
    }
}
