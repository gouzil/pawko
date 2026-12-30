//! Built-in-only synthetic replaceable voice service contract and switch timing.
//!
//! This module supplies two deterministic compiled-in voice implementations, each
//! providing the bound `voice.capture` and `voice.playback` capabilities at
//! interface version 1. It never opens a microphone, speaker, audio device,
//! network or cloud connection, never installs third-party code and performs no
//! identity or person recognition. Devices, audio, authorization, credentials
//! and stop receipts are synthetic fixtures; a trusted host owns real policy,
//! durable storage, task locking and any eventual platform audio wiring.

use crate::{
    policy::{Permit, Policy, Scope},
    services::{Capability, Registry, Service},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, io::Read};

pub const CAPTURE_CAPABILITY: &str = "voice.capture";
pub const PLAYBACK_CAPABILITY: &str = "voice.playback";
pub const INTERFACE_VERSION: u32 = 1;
const BUILT_INS: [&str; 2] = ["synthetic-clear", "synthetic-guided"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceBinding {
    pub package: String,
    pub package_version: String,
    pub capture_capability: String,
    pub capture_interface_version: u32,
    pub playback_capability: String,
    pub playback_interface_version: u32,
}

impl VoiceBinding {
    pub fn supported(&self) -> bool {
        voice_binding(
            &self.package,
            &self.capture_capability,
            self.capture_interface_version,
            &self.playback_capability,
            self.playback_interface_version,
        )
        .as_ref()
            == Some(self)
    }
}

/// Resolve a compiled-in package only when both capability names and interface
/// versions are the declared built-ins for that package.
pub fn voice_binding(
    package: &str,
    capture_capability: &str,
    capture_interface_version: u32,
    playback_capability: &str,
    playback_interface_version: u32,
) -> Option<VoiceBinding> {
    if capture_capability != CAPTURE_CAPABILITY
        || capture_interface_version != INTERFACE_VERSION
        || playback_capability != PLAYBACK_CAPABILITY
        || playback_interface_version != INTERFACE_VERSION
    {
        return None;
    }
    let capture = Capability { name: CAPTURE_CAPABILITY.into(), version: INTERFACE_VERSION };
    let playback = Capability { name: PLAYBACK_CAPABILITY.into(), version: INTERFACE_VERSION };
    let mut registry = Registry::default();
    for name in BUILT_INS {
        for capability in [&capture, &playback] {
            registry
                .register(Service {
                    package: name.into(),
                    capability: capability.clone(),
                    required: vec![],
                    optional: vec![],
                })
                .expect("distinct built-in voice declarations");
        }
    }
    let bindings = HashMap::from([
        (capture.clone(), package.to_owned()),
        (playback.clone(), package.to_owned()),
    ]);
    let requested_capture = Capability { name: capture_capability.into(), version: capture_interface_version };
    let requested_playback = Capability { name: playback_capability.into(), version: playback_interface_version };
    let capture_service = registry.resolve(&requested_capture, &bindings).ok()?.pop()?;
    let playback_service = registry.resolve(&requested_playback, &bindings).ok()?.pop()?;
    Some(VoiceBinding {
        package: capture_service.package,
        package_version: "1.0.0".into(),
        capture_capability: capture_service.capability.name,
        capture_interface_version: capture_service.capability.version,
        playback_capability: playback_service.capability.name,
        playback_interface_version: playback_service.capability.version,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinVoiceService {
    pub binding: VoiceBinding,
    pub deterministic: bool,
    pub network: bool,
    pub identity_recognition: bool,
    pub real_microphone: bool,
    pub real_speaker: bool,
}

/// Metadata for both compiled-in synthetic implementations; reading it never
/// starts work, touches an audio device or grants permission.
pub fn built_in_voice_services() -> Vec<BuiltinVoiceService> {
    BUILT_INS
        .into_iter()
        .map(|name| BuiltinVoiceService {
            binding: voice_binding(name, CAPTURE_CAPABILITY, INTERFACE_VERSION, PLAYBACK_CAPABILITY, INTERFACE_VERSION)
                .expect("built-in voice declaration"),
            deterministic: true,
            network: false,
            identity_recognition: false,
            real_microphone: false,
            real_speaker: false,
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

/// Deterministic synthetic capture transcript transform. It operates only on a
/// supplied text segment; there is no microphone capture, speech model,
/// audio decoding or identity recognition.
pub fn capture_text(binding: &VoiceBinding, input: &str) -> Result<String, Error> {
    if !binding.supported() {
        return Err(Error::Invalid);
    }
    let value = normalized(input)?;
    Ok(match binding.package.as_str() {
        "synthetic-clear" => value.to_owned(),
        "synthetic-guided" => format!("引导收音：{value}"),
        _ => return Err(Error::Invalid),
    })
}

/// Deterministic synthetic playback marker transform. It produces only a text
/// marker for the trusted host; there is no speaker, audio synthesis or voice
/// identity recognition.
pub fn playback_text(binding: &VoiceBinding, input: &str) -> Result<String, Error> {
    if !binding.supported() {
        return Err(Error::Invalid);
    }
    let value = normalized(input)?;
    Ok(match binding.package.as_str() {
        "synthetic-clear" => format!("合成播报：{value}"),
        "synthetic-guided" => format!("引导播报：{value}"),
        _ => return Err(Error::Invalid),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    instance: [u8; 16],
    generation: u64,
    binding: VoiceBinding,
}

impl Ticket {
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn binding(&self) -> &VoiceBinding {
        &self.binding
    }
}

/// Process-local authority to explicitly resume one muted generation.
/// The host retains it inside the original conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeTicket {
    instance: [u8; 16],
    generation: u64,
    binding: VoiceBinding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureTicket {
    instance: [u8; 16],
    generation: u64,
    sequence: u64,
    id: String,
    binding: VoiceBinding,
}

impl CaptureTicket {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackTicket {
    instance: [u8; 16],
    generation: u64,
    sequence: u64,
    id: String,
    binding: VoiceBinding,
}

impl PlaybackTicket {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StopTicket {
    instance: [u8; 16],
    generation: u64,
    capture_sequence: Option<u64>,
    playback_sequence: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopAck {
    pub capture: bool,
    pub playback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultKind {
    Capture,
    Playback,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResultReceipt {
    pub kind: ResultKind,
    pub request: String,
    pub binding: VoiceBinding,
    pub generation: u64,
    pub digest: String,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopReceipt {
    pub binding: VoiceBinding,
    pub generation: u64,
    pub stop_generation: u64,
    pub capture_sequence: Option<u64>,
    pub playback_sequence: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completed {
    pub receipt: ResultReceipt,
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transition {
    Active(Ticket),
    Muted(ResumeTicket),
    Waiting { stop: StopTicket, capture: bool, playback: bool, target: Option<String> },
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopOutcome {
    Waiting { stop: StopTicket, capture: bool, playback: bool, target: Option<String> },
    Settled { receipt: StopReceipt, transition: Transition },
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
    Capture,
    CaptureEvent,
    Playback,
    PlaybackSegment,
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
        binding: VoiceBinding,
    },
    SwitchRequested {
        generation: u64,
        binding: VoiceBinding,
        capture_sequence: Option<u64>,
        playback_sequence: Option<u64>,
    },
    CaptureStarted {
        generation: u64,
        request: String,
        binding: VoiceBinding,
        sequence: u64,
    },
    Captured {
        request: String,
        segment: String,
        digest: String,
    },
    PlaybackStarted {
        generation: u64,
        request: String,
        binding: VoiceBinding,
        sequence: u64,
    },
    Played {
        request: String,
        segment: String,
        digest: String,
    },
    StopAcknowledged {
        stop_generation: u64,
        capture: bool,
        playback: bool,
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
/// scope, atomically and durably claims IDs across processes, appends immutable
/// durable log events, stores at most one immutable result per key and keeps
/// read-only reconciliation separate from explicit confirmation. Errors from
/// committing operations are uncertain and must never be retried as fresh work.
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

struct CaptureSession {
    ticket: CaptureTicket,
    chunks: Vec<String>,
}

struct PlaybackSession {
    ticket: PlaybackTicket,
    chunks: Vec<String>,
}

struct WaitingStop {
    stop: StopTicket,
    target: Option<VoiceBinding>,
    old_binding: VoiceBinding,
    old_generation: u64,
    capture_acked: bool,
    playback_acked: bool,
}

struct Unknown {
    receipt: ResultReceipt,
    output: String,
}

/// In-process synthetic voice state machine. A trusted host serializes calls
/// with the task lock supplied by `Journal` and owns all real side effects.
pub struct VoiceRuntime {
    instance: [u8; 16],
    generation: u64,
    scope: Scope,
    permit: Permit,
    active: Option<VoiceBinding>,
    muted: Option<ResumeTicket>,
    waiting: Option<WaitingStop>,
    capture: Option<CaptureSession>,
    playback: Option<PlaybackSession>,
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

fn result_key(kind: ResultKind, id: &str) -> String {
    match kind {
        ResultKind::Capture => format!("capture:{id}"),
        ResultKind::Playback => format!("playback:{id}"),
    }
}

impl VoiceRuntime {
    /// Activate one compiled-in voice package bound to both exact capability
    /// names and interface version 1.
    pub fn new(
        policy: &Policy,
        scope: Scope,
        package: &str,
        capture_capability: &str,
        capture_interface_version: u32,
        playback_capability: &str,
        playback_interface_version: u32,
        mut journal: Box<dyn Journal>,
    ) -> Result<(Self, Ticket), Error> {
        if scope.page != "voice"
            || scope.action != "voice.use"
            || [&scope.user, &scope.device, &scope.task, &scope.resource]
                .iter()
                .any(|s| s.is_empty() || s.len() > 256)
        {
            return Err(Error::Invalid);
        }
        let binding = voice_binding(
            package,
            capture_capability,
            capture_interface_version,
            playback_capability,
            playback_interface_version,
        )
        .ok_or(Error::Invalid)?;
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
                muted: None,
                waiting: None,
                capture: None,
                playback: None,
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
                capture: waiting.stop.capture_sequence.is_some() && !waiting.capture_acked,
                playback: waiting.stop.playback_sequence.is_some() && !waiting.playback_acked,
                target: waiting.target.as_ref().map(|b| b.package.clone()),
            }
        } else if let Some(resume) = &self.muted {
            Transition::Muted(resume.clone())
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
        if (self.active.is_some() || self.muted.is_some()) && !policy.current(&self.permit, &self.scope) {
            return Err(Error::Denied);
        }
        Ok(self.transition())
    }

    /// Idle switches activate immediately. If capture or playback is in flight,
    /// the old generation is fenced at once and the replacement activates only
    /// after every active resource has a trusted stop receipt.
    pub fn switch(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        package: &str,
        capture_capability: &str,
        capture_interface_version: u32,
        playback_capability: &str,
        playback_interface_version: u32,
    ) -> Result<Transition, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            let binding = voice_binding(
                package,
                capture_capability,
                capture_interface_version,
                playback_capability,
                playback_interface_version,
            )
            .ok_or(Error::Invalid)?;
            let old_generation = this.generation;
            let generation = old_generation.checked_add(1).ok_or(Error::Invalid)?;
            let capture_sequence = this.capture.as_ref().map(|c| c.ticket.sequence);
            let playback_sequence = this.playback.as_ref().map(|p| p.ticket.sequence);
            this.journal
                .record(
                    &this.scope,
                    &Event::SwitchRequested {
                        generation,
                        binding: binding.clone(),
                        capture_sequence,
                        playback_sequence,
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
            if capture_sequence.is_some() || playback_sequence.is_some() {
                this.waiting = Some(WaitingStop {
                    stop: StopTicket {
                        instance: this.instance,
                        generation,
                        capture_sequence,
                        playback_sequence,
                    },
                    target: Some(binding),
                    old_binding,
                    old_generation,
                    capture_acked: false,
                    playback_acked: false,
                });
            } else {
                this.waiting = None;
                this.active = Some(binding);
            }
            Ok(this.transition())
        })
    }

    /// Start one synthetic capture session. Its ID is durably claimed once.
    pub fn begin_capture(&mut self, policy: &Policy, ticket: &Ticket, id: &str) -> Result<CaptureTicket, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if this.capture.is_some() {
                return Err(Error::Busy);
            }
            if !valid_id(id) {
                return Err(Error::Invalid);
            }
            match this.journal.claim(&this.scope, ClaimKind::Capture, id) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            let sequence = this.sequence.checked_add(1).ok_or(Error::Invalid)?;
            this.sequence = sequence;
            let capture = CaptureTicket {
                instance: this.instance,
                generation: ticket.generation,
                sequence,
                id: id.to_owned(),
                binding: ticket.binding.clone(),
            };
            this.capture = Some(CaptureSession { ticket: capture.clone(), chunks: Vec::new() });
            this.journal
                .record(
                    &this.scope,
                    &Event::CaptureStarted {
                        generation: capture.generation,
                        request: capture.id.clone(),
                        binding: capture.binding.clone(),
                        sequence,
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            Ok(capture)
        })
    }

    /// Consume one synthetic capture segment exactly once. Late events with an
    /// old ticket, or after a switch wait begins, are rejected.
    pub fn capture_segment(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        capture: &CaptureTicket,
        segment_id: &str,
        text: &str,
    ) -> Result<String, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if !valid_id(segment_id) {
                return Err(Error::Invalid);
            }
            let (request, binding) = {
                let session = this.capture.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *capture {
                    return Err(Error::Stale);
                }
                (session.ticket.id.clone(), session.ticket.binding.clone())
            };
            let output = capture_text(&binding, text)?;
            match this.journal.claim(&this.scope, ClaimKind::CaptureEvent, segment_id) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            this.journal
                .record(
                    &this.scope,
                    &Event::Captured {
                        request,
                        segment: segment_id.to_owned(),
                        digest: digest(output.as_bytes()),
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            let session = this.capture.as_mut().ok_or(Error::Stale)?;
            session.chunks.push(output.clone());
            Ok(output)
        })
    }

    /// Complete the current capture by durably storing its transcript once. An
    /// uncertain commit blocks the runtime until read-only reconciliation and
    /// explicit confirmation.
    pub fn complete_capture(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        capture: &CaptureTicket,
    ) -> Result<Completed, Error> {
        self.with_lock(|this| {
            if this.blocked {
                return Err(Error::Blocked);
            }
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            this.check(policy, ticket)?;
            let (request, binding, generation, sequence, output) = {
                let session = this.capture.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *capture {
                    return Err(Error::Stale);
                }
                (
                    session.ticket.id.clone(),
                    session.ticket.binding.clone(),
                    session.ticket.generation,
                    session.ticket.sequence,
                    session.chunks.join("\n"),
                )
            };
            let receipt = ResultReceipt {
                kind: ResultKind::Capture,
                request: request.clone(),
                binding,
                generation,
                digest: digest(output.as_bytes()),
                sequence,
            };
            match this.journal.store_result(&this.scope, &result_key(ResultKind::Capture, &request), &output, &receipt) {
                Ok(()) => {
                    this.capture = None;
                    Ok(Completed { receipt, output })
                }
                Err(()) => {
                    this.blocked = true;
                    this.unknown = Some(Unknown { receipt, output });
                    Err(Error::Unknown)
                }
            }
        })
    }

    /// Start one synthetic playback session. Its ID is durably claimed once.
    pub fn begin_playback(&mut self, policy: &Policy, ticket: &Ticket, id: &str) -> Result<PlaybackTicket, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if this.playback.is_some() {
                return Err(Error::Busy);
            }
            if !valid_id(id) {
                return Err(Error::Invalid);
            }
            match this.journal.claim(&this.scope, ClaimKind::Playback, id) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            let sequence = this.sequence.checked_add(1).ok_or(Error::Invalid)?;
            this.sequence = sequence;
            let playback = PlaybackTicket {
                instance: this.instance,
                generation: ticket.generation,
                sequence,
                id: id.to_owned(),
                binding: ticket.binding.clone(),
            };
            this.playback = Some(PlaybackSession { ticket: playback.clone(), chunks: Vec::new() });
            this.journal
                .record(
                    &this.scope,
                    &Event::PlaybackStarted {
                        generation: playback.generation,
                        request: playback.id.clone(),
                        binding: playback.binding.clone(),
                        sequence,
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            Ok(playback)
        })
    }

    /// Emit one synthetic playback marker exactly once. Duplicate segment IDs,
    /// late events and old playback tickets never produce a second marker.
    pub fn play_segment(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        playback: &PlaybackTicket,
        segment_id: &str,
        text: &str,
    ) -> Result<String, Error> {
        self.with_lock(|this| {
            this.check(policy, ticket)?;
            if !valid_id(segment_id) {
                return Err(Error::Invalid);
            }
            let (request, binding) = {
                let session = this.playback.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *playback {
                    return Err(Error::Stale);
                }
                (session.ticket.id.clone(), session.ticket.binding.clone())
            };
            let output = playback_text(&binding, text)?;
            match this.journal.claim(&this.scope, ClaimKind::PlaybackSegment, segment_id) {
                Ok(Claim::Fresh) => {}
                Ok(Claim::Duplicate) => return Err(Error::Duplicate),
                Err(()) => {
                    this.blocked = true;
                    return Err(Error::Journal);
                }
            }
            this.journal
                .record(
                    &this.scope,
                    &Event::Played {
                        request,
                        segment: segment_id.to_owned(),
                        digest: digest(output.as_bytes()),
                    },
                )
                .map_err(|_| {
                    this.blocked = true;
                    Error::Journal
                })?;
            let session = this.playback.as_mut().ok_or(Error::Stale)?;
            session.chunks.push(output.clone());
            Ok(output)
        })
    }

    /// Complete playback by durably storing its single delivered result.
    pub fn complete_playback(
        &mut self,
        policy: &Policy,
        ticket: &Ticket,
        playback: &PlaybackTicket,
    ) -> Result<Completed, Error> {
        self.with_lock(|this| {
            if this.blocked {
                return Err(Error::Blocked);
            }
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            this.check(policy, ticket)?;
            let (request, binding, generation, sequence, output) = {
                let session = this.playback.as_ref().ok_or(Error::Stale)?;
                if session.ticket != *playback {
                    return Err(Error::Stale);
                }
                (
                    session.ticket.id.clone(),
                    session.ticket.binding.clone(),
                    session.ticket.generation,
                    session.ticket.sequence,
                    session.chunks.join("\n"),
                )
            };
            let receipt = ResultReceipt {
                kind: ResultKind::Playback,
                request: request.clone(),
                binding,
                generation,
                digest: digest(output.as_bytes()),
                sequence,
            };
            match this.journal.store_result(
                &this.scope,
                &result_key(ResultKind::Playback, &request),
                &output,
                &receipt,
            ) {
                Ok(()) => {
                    this.playback = None;
                    Ok(Completed { receipt, output })
                }
                Err(()) => {
                    this.blocked = true;
                    this.unknown = Some(Unknown { receipt, output });
                    Err(Error::Unknown)
                }
            }
        })
    }

    /// Trusted host acknowledgement that capture or playback actually stopped.
    /// Partial acknowledgement keeps the replacement waiting; the final receipt
    /// is durably logged before any pending implementation activates.
    pub fn acknowledge_stop(
        &mut self,
        policy: &Policy,
        stop: &StopTicket,
        ack: StopAck,
    ) -> Result<StopOutcome, Error> {
        self.with_lock(|this| {
            if this.stop_uncertain {
                return Err(Error::Blocked);
            }
            if this.waiting.as_ref().map(|w| &w.stop) != Some(stop) {
                return Err(Error::Stale);
            }
            let (has_capture, has_playback, capture_acked, playback_acked, target) = {
                let waiting = this.waiting.as_ref().ok_or(Error::Stale)?;
                (
                    waiting.stop.capture_sequence.is_some(),
                    waiting.stop.playback_sequence.is_some(),
                    waiting.capture_acked,
                    waiting.playback_acked,
                    waiting.target.as_ref().map(|b| b.package.clone()),
                )
            };
            // Mute requires a distinct trusted acknowledgement per live route.
            if this.muted.is_some() && ack.capture && ack.playback {
                return Err(Error::Invalid);
            }
            if ack.capture {
                if !has_capture {
                    return Err(Error::Invalid);
                }
                if capture_acked {
                    return Err(Error::Duplicate);
                }
            }
            if ack.playback {
                if !has_playback {
                    return Err(Error::Invalid);
                }
                if playback_acked {
                    return Err(Error::Duplicate);
                }
            }
            if !ack.capture && !ack.playback {
                return Err(Error::Invalid);
            }
            let next_capture = capture_acked || ack.capture;
            let next_playback = playback_acked || ack.playback;
            let remaining_capture = has_capture && !next_capture;
            let remaining_playback = has_playback && !next_playback;
            if remaining_capture || remaining_playback {
                this.journal
                    .record(
                        &this.scope,
                        &Event::StopAcknowledged {
                            stop_generation: stop.generation,
                            capture: next_capture,
                            playback: next_playback,
                        },
                    )
                    .map_err(|_| {
                        this.blocked = true;
                        this.stop_uncertain = true;
                        Error::Journal
                    })?;
                let waiting = this.waiting.as_mut().ok_or(Error::Stale)?;
                waiting.capture_acked = next_capture;
                waiting.playback_acked = next_playback;
                return Ok(StopOutcome::Waiting {
                    stop: stop.clone(),
                    capture: remaining_capture,
                    playback: remaining_playback,
                    target,
                });
            }
            let receipt = {
                let waiting = this.waiting.as_ref().ok_or(Error::Stale)?;
                StopReceipt {
                    binding: waiting.old_binding.clone(),
                    generation: waiting.old_generation,
                    stop_generation: waiting.stop.generation,
                    capture_sequence: waiting.stop.capture_sequence,
                    playback_sequence: waiting.stop.playback_sequence,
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
            this.capture = None;
            this.playback = None;
            this.callbacks.clear();
            this.active = None;
            if !policy.current(&this.permit, &this.scope) {
                this.muted = None;
            } else if !this.blocked {
                this.active = target_binding;
            }
            let transition = this.transition();
            Ok(StopOutcome::Settled { receipt, transition })
        })
    }

    /// Read-only reconciliation of an unknown capture or playback result. It
    /// never writes, replays or regenerates anything.
    pub fn reconcile_read(&mut self, policy: &Policy) -> Result<Reconcile, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            let unknown = this.unknown.as_ref().ok_or(Error::Stale)?;
            let receipt = unknown.receipt.clone();
            let key = result_key(receipt.kind, &receipt.request);
            this.reconciled = None;
            match this.journal.read_result(&this.scope, &key) {
                Err(()) => Err(Error::Journal),
                Ok(None) => {
                    this.reconciled = None;
                    Ok(Reconcile::NotFound)
                }
                Ok(Some(output)) => {
                    let actual = digest(output.as_bytes());
                    if actual == receipt.digest {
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

    /// Confirm a previously reconciled result without writing a second result.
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
                .capture
                .as_ref()
                .is_some_and(|s| s.ticket.id == receipt.request && s.ticket.sequence == receipt.sequence)
            {
                this.capture = None;
            }
            if this
                .playback
                .as_ref()
                .is_some_and(|s| s.ticket.id == receipt.request && s.ticket.sequence == receipt.sequence)
            {
                this.playback = None;
            }
            this.unknown = None;
            this.reconciled = None;
            this.blocked = this.stop_uncertain;
            Ok(Completed { receipt, output })
        })
    }

    /// Immediately fence the current voice generation without waiting on the journal.
    /// During handoff the source ticket cancels the pending replacement and keeps
    /// any already acknowledged stops. Only the trusted host can attest device stops.
    pub fn mute(&mut self, policy: &Policy, ticket: &Ticket) -> Result<Transition, Error> {
        if !policy.current(&self.permit, &self.scope) {
            return Err(Error::Denied);
        }
        if self.stop_uncertain || (self.blocked && self.unknown.is_none()) {
            return Err(Error::Blocked);
        }
        let source = match &self.waiting {
            Some(waiting) if waiting.target.is_some() => {
                ticket.generation == waiting.old_generation && ticket.binding == waiting.old_binding
            }
            Some(_) => false,
            None => self.ticket().as_ref() == Some(ticket),
        };
        if !source || ticket.instance != self.instance {
            return Err(Error::Stale);
        }
        self.halt();
        self.muted = Some(ResumeTicket {
            instance: self.instance,
            generation: self.generation,
            binding: ticket.binding.clone(),
        });
        Ok(self.transition())
    }

    /// Called only for an explicit user action. Activation starts no work.
    /// Keep all ID claims, never replay buffered capture, playback or callbacks.
    pub fn resume(&mut self, policy: &Policy, resume: &ResumeTicket) -> Result<Ticket, Error> {
        self.with_lock(|this| {
            if !policy.current(&this.permit, &this.scope) {
                return Err(Error::Denied);
            }
            if this.blocked || this.stop_uncertain {
                return Err(Error::Blocked);
            }
            if this.waiting.is_some() {
                return Err(Error::Busy);
            }
            if this.muted.as_ref() != Some(resume) {
                return Err(Error::Stale);
            }
            let generation = this.generation.checked_add(1).ok_or(Error::Invalid)?;
            let binding = resume.binding.clone();
            if this.journal.record(&this.scope, &Event::Activated { generation, binding: binding.clone() }).is_err() {
                this.blocked = true;
                this.muted = None;
                return Err(Error::Journal);
            }
            this.muted = None;
            this.generation = generation;
            this.active = Some(binding);
            this.ticket().ok_or(Error::Stale)
        })
    }

    /// Immediate local stop independent of the task lock and of any live
    /// ticket. Pending replacement is cancelled; in-flight resources are
    /// fenced and request a trusted stop receipt.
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
        self.muted = None;
        self.callbacks.clear();
        if let Some(waiting) = self.waiting.as_mut() {
            waiting.target = None;
            return self.transition();
        }
        let in_flight = self.capture.is_some() || self.playback.is_some();
        let old_binding = self
            .active
            .take()
            .or_else(|| self.capture.as_ref().map(|c| c.ticket.binding.clone()))
            .or_else(|| self.playback.as_ref().map(|p| p.ticket.binding.clone()));
        if !in_flight {
            return self.transition();
        }
        let Some(old_binding) = old_binding else {
            self.capture = None;
            self.playback = None;
            return self.transition();
        };
        let old_generation = self.generation;
        self.generation = self.generation.saturating_add(1);
        let stop = StopTicket {
            instance: self.instance,
            generation: self.generation,
            capture_sequence: self.capture.as_ref().map(|c| c.ticket.sequence),
            playback_sequence: self.playback.as_ref().map(|p| p.ticket.sequence),
        };
        self.waiting = Some(WaitingStop {
            stop,
            target: None,
            old_binding,
            old_generation,
            capture_acked: false,
            playback_acked: false,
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
    /// are stale after switch/stop, and repeated delivery is rejected.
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
pub(crate) mod tests {
    mod mute;

    pub(crate) fn continue_synthetic_voice() {
        let room = Room::new("album-paused");
        let (policy, mut voice, old, _, _) = setup(&room, "synthetic-clear");
        let Transition::Muted(ticket) = voice.mute(&policy, &old).unwrap() else { panic!() };
        let current = voice.resume(&policy, &ticket).unwrap();
        voice.begin_capture(&policy, &current, "fresh-capture").unwrap();
    }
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
                ClaimKind::Capture => "capture",
                ClaimKind::CaptureEvent => "capture-event",
                ClaimKind::Playback => "playback",
                ClaimKind::PlaybackSegment => "playback-segment",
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
            let kind = match receipt.kind {
                ResultKind::Capture => "capture",
                ResultKind::Playback => "playback",
            };
            let key = format!("{kind}:{}:{}:{}", receipt.request, receipt.sequence, receipt.digest);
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
                "pawko-voice-{tag}-{}-{:x}-{}",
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
            page: "voice".into(),
            action: "voice.use".into(),
            task: "synthetic-task".into(),
            resource: "synthetic-audio".into(),
        }
    }

    fn binding(package: &str) -> VoiceBinding {
        voice_binding(
            package,
            CAPTURE_CAPABILITY,
            INTERFACE_VERSION,
            PLAYBACK_CAPABILITY,
            INTERFACE_VERSION,
        )
        .unwrap()
    }

    fn setup(room: &Room, package: &str) -> (Policy, VoiceRuntime, Ticket, Arc<AtomicU8>, Arc<Counts>) {
        let fault = Arc::new(AtomicU8::new(FAULT_NONE));
        let counts = Arc::new(Counts::default());
        let mut policy = Policy::default();
        policy.grant(scope());
        let journal = FileJournal::new(room.0.clone(), fault.clone(), counts.clone());
        let (runtime, ticket) = VoiceRuntime::new(
            &policy,
            scope(),
            package,
            CAPTURE_CAPABILITY,
            INTERFACE_VERSION,
            PLAYBACK_CAPABILITY,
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

    fn result_digest(root: &Path, key: &str) -> Option<String> {
        let scope = scope();
        let path = root.join("results").join(FileJournal::name(&scope, "result", key));
        fs::read(path).ok().map(|bytes| digest(&bytes))
    }

    #[test]
    fn builtin_contract_binds_capture_and_playback_capabilities_with_two_deterministic_implementations() {
        let services = built_in_voice_services();
        assert_eq!(services.len(), 2);
        for service in &services {
            assert_eq!(service.binding.capture_capability, CAPTURE_CAPABILITY);
            assert_eq!(service.binding.capture_interface_version, 1);
            assert_eq!(service.binding.playback_capability, PLAYBACK_CAPABILITY);
            assert_eq!(service.binding.playback_interface_version, 1);
            assert!(service.binding.supported());
            assert!(service.deterministic && !service.network && !service.identity_recognition);
            assert!(!service.real_microphone && !service.real_speaker);
        }
        assert_eq!(binding("synthetic-clear").package, "synthetic-clear");
        assert_eq!(binding("synthetic-guided").package, "synthetic-guided");
        for (cap, cv, pcap, pv) in [
            ("album.export", 1, PLAYBACK_CAPABILITY, 1),
            (CAPTURE_CAPABILITY, 2, PLAYBACK_CAPABILITY, 1),
            (CAPTURE_CAPABILITY, 1, "interaction.dialogue", 1),
            (CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 0),
            (CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 2),
        ] {
            assert!(voice_binding("synthetic-clear", cap, cv, pcap, pv).is_none());
        }
        for rejected in ["third-party", "cloud-voice", "remote:http://voice", "../synthetic-clear", ""] {
            assert!(voice_binding(
                rejected,
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION
            )
            .is_none());
        }
        let clear = binding("synthetic-clear");
        let guided = binding("synthetic-guided");
        assert_eq!(capture_text(&clear, " 暂停相册 ").unwrap(), "暂停相册");
        assert_eq!(capture_text(&clear, "暂停相册").unwrap(), "暂停相册");
        assert_eq!(capture_text(&guided, "暂停相册").unwrap(), "引导收音：暂停相册");
        assert_eq!(capture_text(&guided, "暂停相册").unwrap(), "引导收音：暂停相册");
        assert_ne!(capture_text(&clear, "暂停相册").unwrap(), capture_text(&guided, "暂停相册").unwrap());
        assert_eq!(playback_text(&clear, "好的").unwrap(), "合成播报：好的");
        assert_eq!(playback_text(&guided, "好的").unwrap(), "引导播报：好的");
        assert_ne!(playback_text(&clear, "好的").unwrap(), playback_text(&guided, "好的").unwrap());
        assert_eq!(capture_text(&clear, "   "), Err(Error::Invalid));
        assert_eq!(capture_text(&clear, &"字".repeat(1025)), Err(Error::Invalid));
        assert_eq!(playback_text(&clear, ""), Err(Error::Invalid));
        let mut forged = clear.clone();
        forged.playback_interface_version = 2;
        assert_eq!(capture_text(&forged, "x"), Err(Error::Invalid));
        assert_eq!(playback_text(&forged, "x"), Err(Error::Invalid));
        let person = capture_text(&clear, "识别照片中的人是谁").unwrap();
        assert_eq!(person, "识别照片中的人是谁");
        assert!(!person.contains("身份") && !person.contains("姓名"));
        println!(
            "VOICE_SWITCH capabilities=voice.capture@1+voice.playback@1 builtins=2 deterministic=true network=false identity_recognition=false microphone=false speaker=false"
        );
    }

    #[test]
    fn idle_switch_activates_new_voice_builtin_and_rejects_old_ticket_or_bad_binding() {
        let room = Room::new("idle");
        let (policy, mut runtime, old, _, count) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-before").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-before", "旅行").unwrap();
        let first = runtime.complete_capture(&policy, &old, &capture).unwrap();
        assert_eq!(first.receipt.kind, ResultKind::Capture);
        assert_eq!(first.output, "旅行");
        assert_eq!(result_count(&room.0), 1);

        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", "album.export", 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Invalid)
        );
        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", CAPTURE_CAPABILITY, 2, PLAYBACK_CAPABILITY, 1),
            Err(Error::Invalid)
        );
        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 2),
            Err(Error::Invalid)
        );
        assert_eq!(
            runtime.switch(&policy, &old, "third-party", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Invalid)
        );
        let still = runtime.begin_playback(&policy, &old, "req-still-old").unwrap();
        runtime.play_segment(&policy, &old, &still, "seg-still-old", "你好").unwrap();
        let pre = runtime.complete_playback(&policy, &old, &still).unwrap();
        assert_eq!(pre.receipt.binding.package, "synthetic-clear");

        let Transition::Active(fresh) = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected immediate idle activation");
        };
        assert_eq!(fresh.binding().package, "synthetic-guided");
        assert_eq!(fresh.binding().capture_capability, CAPTURE_CAPABILITY);
        assert_eq!(fresh.binding().playback_capability, PLAYBACK_CAPABILITY);
        assert_eq!(fresh.generation(), 2);
        assert_ne!(old, fresh);
        assert_eq!(runtime.begin_capture(&policy, &old, "req-old"), Err(Error::Stale));
        assert_eq!(runtime.begin_playback(&policy, &old, "req-old-play"), Err(Error::Stale));
        assert_eq!(runtime.listen(&policy, &old, "cb-old"), Err(Error::Stale));
        let capture = runtime.begin_capture(&policy, &fresh, "req-after").unwrap();
        assert_eq!(runtime.capture_segment(&policy, &fresh, &capture, "seg-after", "旅行").unwrap(), "引导收音：旅行");
        let done = runtime.complete_capture(&policy, &fresh, &capture).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-guided");
        assert_eq!(done.receipt.digest, result_digest(&room.0, "capture:req-after").unwrap());
        let playback = runtime.begin_playback(&policy, &fresh, "play-after").unwrap();
        assert_eq!(runtime.play_segment(&policy, &fresh, &playback, "p-after", "旅行").unwrap(), "引导播报：旅行");
        let done_play = runtime.complete_playback(&policy, &fresh, &playback).unwrap();
        assert_eq!(done_play.receipt.kind, ResultKind::Playback);
        assert_eq!(result_count(&room.0), 4);
        let log = events(&room.0);
        assert!(log.iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, capture_sequence: None, playback_sequence: None, .. })));
        assert!(log.iter().any(|e| matches!(e, Event::ResultStored { receipt } if receipt.request == "play-after")));
        assert!(count.locks.load(Ordering::SeqCst) > 0 && count.unlocks.load(Ordering::SeqCst) > 0);
        println!("VOICE_SWITCH idle_switch=ok old_ticket=stale capability_mismatch=rejected version_mismatch=rejected third_party=rejected");
    }

    #[test]
    fn inflight_capture_switch_requires_trusted_stop_receipt_and_rejects_late_events() {
        let room = Room::new("capture-switch");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-clear");
        runtime.listen(&policy, &old, "cb-capture").unwrap();
        let capture = runtime.begin_capture(&policy, &old, "req-capture").unwrap();
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-1", "暂停相册").unwrap(), "暂停相册");
        let Transition::Waiting { stop, capture: waiting_capture, playback: waiting_playback, target } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting capture stop");
        };
        assert!(waiting_capture);
        assert!(!waiting_playback);
        assert_eq!(target.as_deref(), Some("synthetic-guided"));
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-late", "迟到").unwrap_err(), Error::Stale);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Stale));
        assert_eq!(runtime.begin_capture(&policy, &old, "req-new").unwrap_err(), Error::Stale);
        let mut old_callback_ran = 0;
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-capture", || old_callback_ran += 1), Err(Error::Stale));
        assert_eq!(old_callback_ran, 0);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Waiting { stop: stop.clone(), capture: true, playback: false, target: Some("synthetic-guided".into()) });
        let mut bad = stop.clone();
        bad.generation += 1;
        assert_eq!(runtime.acknowledge_stop(&policy, &bad, StopAck { capture: true, playback: false }), Err(Error::Stale));
        assert_eq!(runtime.acknowledge_stop(&policy, &stop, StopAck { capture: false, playback: true }), Err(Error::Invalid));
        let settled = runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }).unwrap();
        let StopOutcome::Settled { receipt, transition } = settled else {
            panic!("expected settled stop");
        };
        assert_eq!(receipt.binding.package, "synthetic-clear");
        assert_eq!(receipt.generation, 1);
        assert_eq!(receipt.stop_generation, 2);
        assert!(receipt.capture_sequence.is_some());
        assert!(receipt.playback_sequence.is_none());
        let Transition::Active(fresh) = transition else {
            panic!("expected activation after stop receipt");
        };
        assert_eq!(fresh.binding().package, "synthetic-guided");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Stale));
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-1", "迟到"), Err(Error::Stale));
        assert_eq!(runtime.listen(&policy, &fresh, "cb-capture"), Err(Error::Duplicate));
        runtime.listen(&policy, &fresh, "cb-fresh").unwrap();
        let mut fresh_callback_ran = 0;
        runtime.dispatch_callback(&policy, &fresh, "cb-fresh", || fresh_callback_ran += 1).unwrap();
        assert_eq!(fresh_callback_ran, 1);
        assert_eq!(runtime.dispatch_callback(&policy, &fresh, "cb-fresh", || fresh_callback_ran += 1), Err(Error::Duplicate));
        assert_eq!(fresh_callback_ran, 1);
        assert!(events(&room.0).iter().any(|e| matches!(
            e,
            Event::Stopped { receipt }
                if receipt.binding.package == "synthetic-clear"
                    && receipt.capture_sequence.is_some()
                    && receipt.playback_sequence.is_none()
                    && receipt.stop_generation == 2
        )));
        assert_eq!(result_count(&room.0), 0);
        let new_capture = runtime.begin_capture(&policy, &fresh, "req-after").unwrap();
        assert_eq!(runtime.capture_segment(&policy, &fresh, &new_capture, "seg-after", "继续").unwrap(), "引导收音：继续");
        let done = runtime.complete_capture(&policy, &fresh, &new_capture).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-guided");
        println!("VOICE_SWITCH inflight_capture=waiting receipt=stopped old_ticket=stale late_event=stale old_callback=stale old_result_files=0 new_active=1");
    }

    #[test]
    fn inflight_playback_switch_requires_stop_receipt_and_blocks_duplicate_playback() {
        let room = Room::new("playback-switch");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-clear");
        runtime.listen(&policy, &old, "cb-play").unwrap();
        let playback = runtime.begin_playback(&policy, &old, "req-play").unwrap();
        assert_eq!(runtime.play_segment(&policy, &old, &playback, "p-1", "你好").unwrap(), "合成播报：你好");
        assert_eq!(runtime.play_segment(&policy, &old, &playback, "p-1", "你好"), Err(Error::Duplicate));
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count(), 1);
        let Transition::Waiting { stop, capture: waiting_capture, playback: waiting_playback, target } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting playback stop");
        };
        assert!(!waiting_capture);
        assert!(waiting_playback);
        assert_eq!(target.as_deref(), Some("synthetic-guided"));
        assert_eq!(runtime.play_segment(&policy, &old, &playback, "p-2", "迟到"), Err(Error::Stale));
        assert_eq!(runtime.complete_playback(&policy, &old, &playback), Err(Error::Stale));
        let mut old_callback_ran = 0;
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-play", || old_callback_ran += 1), Err(Error::Stale));
        assert_eq!(old_callback_ran, 0);
        let StopOutcome::Settled { receipt, transition } =
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: false, playback: true }).unwrap()
        else {
            panic!("expected settled stop");
        };
        assert_eq!(receipt.binding.package, "synthetic-clear");
        assert!(receipt.capture_sequence.is_none());
        assert!(receipt.playback_sequence.is_some());
        let Transition::Active(fresh) = transition else {
            panic!("expected activation");
        };
        assert_eq!(fresh.binding().package, "synthetic-guided");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(result_count(&room.0), 0);
        let new_play = runtime.begin_playback(&policy, &fresh, "play-new").unwrap();
        assert_eq!(runtime.play_segment(&policy, &fresh, &new_play, "p-1", "新播"), Err(Error::Duplicate));
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count(), 1);
        assert_eq!(runtime.play_segment(&policy, &fresh, &new_play, "p-2", "新播").unwrap(), "引导播报：新播");
        let done = runtime.complete_playback(&policy, &fresh, &new_play).unwrap();
        assert_eq!(done.receipt.binding.package, "synthetic-guided");
        assert_eq!(done.output, "引导播报：新播");
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.complete_playback(&policy, &fresh, &new_play), Err(Error::Stale));
        println!("VOICE_SWITCH inflight_playback=waiting receipt=stopped duplicate_segment=duplicate late_event=stale old_callback=stale old_result_files=0 new_active=1");
    }

    #[test]
    fn switch_waits_for_both_capture_and_playback_stop_receipts() {
        let room = Room::new("both-switch");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-both-cap").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-both", "旅行").unwrap();
        let playback = runtime.begin_playback(&policy, &old, "req-both-play").unwrap();
        runtime.play_segment(&policy, &old, &playback, "p-both", "旅行").unwrap();
        let Transition::Waiting { stop, capture: need_capture, playback: need_playback, target } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting both stops");
        };
        assert!(need_capture && need_playback);
        assert_eq!(target.as_deref(), Some("synthetic-guided"));
        let partial = runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }).unwrap();
        let StopOutcome::Waiting { capture: remaining_capture, playback: remaining_playback, target, .. } = partial else {
            panic!("expected waiting for playback stop");
        };
        assert!(!remaining_capture && remaining_playback);
        assert_eq!(target.as_deref(), Some("synthetic-guided"));
        assert_eq!(runtime.begin_capture(&policy, &old, "req-late").unwrap_err(), Error::Stale);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Waiting { stop: stop.clone(), capture: false, playback: true, target: Some("synthetic-guided".into()) });
        assert_eq!(runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }), Err(Error::Duplicate));
        let StopOutcome::Settled { receipt, transition } =
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: false, playback: true }).unwrap()
        else {
            panic!("expected settled both stop");
        };
        assert!(receipt.capture_sequence.is_some() && receipt.playback_sequence.is_some());
        let Transition::Active(fresh) = transition else {
            panic!("expected activation");
        };
        assert_eq!(fresh.binding().package, "synthetic-guided");
        assert_eq!(fresh.generation(), 2);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::StopAcknowledged { .. })).count(), 1);
        println!("VOICE_SWITCH both_inflight=waiting partial_stop=waiting final_receipt=stopped active_after_receipt=1 old_events=stale result_files=0");
    }

    #[test]
    fn emergency_stop_fences_capture_and_playback_and_cancels_pending_switch() {
        let room = Room::new("emergency");
        let (policy, mut runtime, old, _, _) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-emergency").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-emergency", "旅行").unwrap();
        let Transition::Waiting { stop, .. } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting");
        };
        let Transition::Waiting { stop: emergency_stop, capture: remaining, playback, target } = runtime.emergency_stop() else {
            panic!("expected emergency waiting stop");
        };
        assert_eq!(emergency_stop, stop);
        assert!(remaining && !playback);
        assert_eq!(target, None);
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-new", "x"), Err(Error::Stale));
        let StopOutcome::Settled { receipt, transition } =
            runtime.acknowledge_stop(&policy, &emergency_stop, StopAck { capture: true, playback: false }).unwrap()
        else {
            panic!("expected stopped");
        };
        assert_eq!(receipt.binding.package, "synthetic-clear");
        assert_eq!(transition, Transition::Stopped);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Stopped);
        assert_eq!(runtime.stop(), Transition::Stopped);
        assert_eq!(result_count(&room.0), 0);

        let room2 = Room::new("emergency-play");
        let (policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-clear");
        let playback = runtime2.begin_playback(&policy2, &ticket2, "req-emergency-play").unwrap();
        runtime2.play_segment(&policy2, &ticket2, &playback, "p-emergency", "旅行").unwrap();
        let Transition::Waiting { stop: stop2, capture: false, playback: true, target: None } = runtime2.emergency_stop() else {
            panic!("expected playback waiting stop");
        };
        assert_eq!(runtime2.play_segment(&policy2, &ticket2, &playback, "p-late", "x"), Err(Error::Stale));
        let StopOutcome::Settled { transition, .. } =
            runtime2.acknowledge_stop(&policy2, &stop2, StopAck { capture: false, playback: true }).unwrap()
        else {
            panic!("expected stopped");
        };
        assert_eq!(transition, Transition::Stopped);
        assert_eq!(runtime2.emergency_stop(), Transition::Stopped);
        println!("VOICE_SWITCH emergency_stop=immediate pending_switch_cancelled=1 old_events=stale stop_receipt=durable result_files=0");
    }

    #[test]
    fn revocation_fences_immediately_and_regrant_does_not_resurrect_pending_switch() {
        let room = Room::new("revoke");
        let (mut policy, mut runtime, old, _, _) = setup(&room, "synthetic-clear");
        runtime.listen(&policy, &old, "cb-revoke").unwrap();
        let capture = runtime.begin_capture(&policy, &old, "req-revoke").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-revoke", "旅行").unwrap();
        let playback = runtime.begin_playback(&policy, &old, "req-revoke-play").unwrap();
        runtime.play_segment(&policy, &old, &playback, "p-revoke", "旅行").unwrap();
        let Transition::Waiting { stop, target, .. } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting");
        };
        assert_eq!(target.as_deref(), Some("synthetic-guided"));
        let Transition::Waiting { stop: revoke_stop, capture: true, playback: true, target: None } =
            runtime.revoke(&mut policy)
        else {
            panic!("expected waiting stop after revocation");
        };
        assert_eq!(revoke_stop, stop);
        assert_eq!(runtime.begin_capture(&policy, &old, "req-denied").unwrap_err(), Error::Denied);
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-denied", "x"), Err(Error::Denied));
        assert_eq!(runtime.play_segment(&policy, &old, &playback, "p-denied", "x"), Err(Error::Denied));
        let mut callback_ran = 0;
        assert_eq!(runtime.dispatch_callback(&policy, &old, "cb-revoke", || callback_ran += 1), Err(Error::Denied));
        assert_eq!(callback_ran, 0);
        let StopOutcome::Settled { receipt, transition } = runtime
            .acknowledge_stop(&policy, &revoke_stop, StopAck { capture: true, playback: true })
            .unwrap()
        else {
            panic!("expected stopped");
        };
        assert_eq!(receipt.stop_generation, 2);
        assert_eq!(transition, Transition::Stopped);
        policy.grant(scope());
        assert_eq!(runtime.begin_capture(&policy, &old, "req-regrant").unwrap_err(), Error::Denied);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Stopped);
        assert_eq!(result_count(&room.0), 0);
        assert!(events(&room.0).iter().any(|e| matches!(e, Event::Stopped { receipt } if receipt.capture_sequence.is_some() && receipt.playback_sequence.is_some())));
        println!("VOICE_SWITCH revoke=immediate pending_cancelled=1 old_ticket=denied old_events=denied old_callback=denied regrant_no_resurrect=1 stop_receipt=durable result_files=0");
    }

    #[test]
    fn unknown_capture_result_requires_read_only_reconcile_then_confirm_without_duplicate_result() {
        let room = Room::new("unknown-capture");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-unknown").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-unknown", "旅行 相册").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Unknown));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Blocked));
        assert_eq!(runtime.begin_capture(&policy, &old, "req-new"), Err(Error::Blocked));
        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Blocked)
        );
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(result_count(&room.0), 1);
        let before = fs::read(room.0.join("log")).unwrap();
        let records_before = counts.records.load(Ordering::SeqCst);
        let stores_before = counts.stores.load(Ordering::SeqCst);
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let reads_before = counts.reads.load(Ordering::SeqCst);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored capture result");
        };
        assert_eq!(Some(found.clone()), result_digest(&room.0, "capture:req-unknown"));
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(counts.records.load(Ordering::SeqCst), records_before);
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        assert_eq!(counts.reads.load(Ordering::SeqCst), reads_before + 1);
        assert_eq!(result_count(&room.0), 1);
        let settled = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(settled.receipt.kind, ResultKind::Capture);
        assert_eq!(settled.receipt.request, "req-unknown");
        assert_eq!(settled.receipt.digest, found);
        assert_eq!(settled.output, "旅行 相册");
        assert_eq!(counts.stores.load(Ordering::SeqCst), stores_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before + 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        assert_eq!(runtime.reconcile_read(&policy), Err(Error::Stale));
        assert!(matches!(runtime.status(&policy).unwrap(), Transition::Active(_)));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let next = runtime.begin_capture(&policy, &old, "req-after-confirm").unwrap();
        runtime.capture_segment(&policy, &old, &next, "seg-after-confirm", "继续").unwrap();
        runtime.complete_capture(&policy, &old, &next).unwrap();
        assert_eq!(result_count(&room.0), 2);
        println!("VOICE_SWITCH unknown_capture=stored reconcile=read_only_matching confirm=ok extra_result_writes=0 result_files=1");
    }

    #[test]
    fn unknown_playback_result_reconciles_then_confirms_without_replay() {
        let room = Room::new("unknown-play");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-clear");
        let playback = runtime.begin_playback(&policy, &old, "req-unknown-play").unwrap();
        runtime.play_segment(&policy, &old, &playback, "p-unknown", "你好").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_playback(&policy, &old, &playback), Err(Error::Unknown));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.play_segment(&policy, &old, &playback, "p-unknown-2", "x"), Err(Error::Blocked));
        assert_eq!(runtime.begin_playback(&policy, &old, "req-new-play"), Err(Error::Blocked));
        assert_eq!(result_count(&room.0), 1);
        let log_before = fs::read(room.0.join("log")).unwrap();
        let plays_before = events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count();
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored playback result");
        };
        assert_eq!(Some(found), result_digest(&room.0, "playback:req-unknown-play"));
        assert_eq!(fs::read(room.0.join("log")).unwrap(), log_before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        let settled = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(settled.receipt.kind, ResultKind::Playback);
        assert_eq!(settled.output, "合成播报：你好");
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Played { .. })).count(), plays_before);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let next = runtime.begin_playback(&policy, &old, "req-after-play").unwrap();
        assert_eq!(runtime.play_segment(&policy, &old, &next, "p-unknown", "x"), Err(Error::Duplicate));
        assert_eq!(runtime.play_segment(&policy, &old, &next, "p-fresh", "新").unwrap(), "合成播报：新");
        runtime.complete_playback(&policy, &old, &next).unwrap();
        assert_eq!(result_count(&room.0), 2);
        println!("VOICE_SWITCH unknown_playback=stored reconcile=read_only_matching confirm=ok duplicate_playback=0 result_files=1");
    }

    #[test]
    fn unknown_missing_result_stays_blocked_and_cannot_be_confirmed() {
        let room = Room::new("unknown-missing");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-missing").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-missing", "旅行").unwrap();
        fault.store(FAULT_STORE_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.reconcile_read(&policy), Ok(Reconcile::NotFound));
        let confirms = counts.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms);
        assert_eq!(result_count(&room.0), 0);
        assert_eq!(runtime.begin_capture(&policy, &old, "req-again"), Err(Error::Blocked));
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));

        let room2 = Room::new("unknown-missing-play");
        let (policy2, mut runtime2, old2, fault2, counts2) = setup(&room2, "synthetic-clear");
        let playback = runtime2.begin_playback(&policy2, &old2, "req-missing-play").unwrap();
        runtime2.play_segment(&policy2, &old2, &playback, "p-missing", "旅行").unwrap();
        fault2.store(FAULT_STORE_BEFORE, Ordering::SeqCst);
        assert_eq!(runtime2.complete_playback(&policy2, &old2, &playback), Err(Error::Unknown));
        assert_eq!(result_count(&room2.0), 0);
        assert_eq!(runtime2.reconcile_read(&policy2), Ok(Reconcile::NotFound));
        let confirms2 = counts2.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime2.confirm_reconciled(&policy2), Err(Error::Invalid));
        assert_eq!(counts2.confirms.load(Ordering::SeqCst), confirms2);
        assert_eq!(runtime2.begin_playback(&policy2, &old2, "req-again-play"), Err(Error::Blocked));
        println!("VOICE_SWITCH unknown_missing=not_found capture_and_playback=1 confirm=rejected blocked=1 result_files=0");
    }

    #[test]
    fn emergency_stop_during_unknown_result_can_stop_and_still_reconcile() {
        let room = Room::new("unknown-emergency");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-unknown-stop").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-unknown-stop", "旅行").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 1);
        let Transition::Waiting { stop, capture: true, playback: false, target: None } = runtime.emergency_stop() else {
            panic!("expected emergency waiting stop after unknown result");
        };
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-late", "x"), Err(Error::Blocked));
        let StopOutcome::Settled { receipt, transition } =
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }).unwrap()
        else {
            panic!("expected stop receipt even while result unknown");
        };
        assert_eq!(receipt.stop_generation, 2);
        assert_eq!(transition, Transition::Stopped);
        assert_eq!(runtime.begin_capture(&policy, &old, "req-new"), Err(Error::Blocked));
        let before = fs::read(room.0.join("log")).unwrap();
        let confirms_before = counts.confirms.load(Ordering::SeqCst);
        let Reconcile::Found { digest: found } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result after emergency stop");
        };
        assert_eq!(fs::read(room.0.join("log")).unwrap(), before);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before);
        let completed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(completed.output, "旅行");
        assert_eq!(completed.receipt.digest, found);
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms_before + 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Stopped);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        println!("VOICE_SWITCH unknown_emergency_stop=stopped reconcile_confirm=ok result_files=1");
    }

    #[test]
    fn confirm_failure_requires_reconcile_again_without_duplicate_confirmation() {
        let room = Room::new("confirm-failure");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-confirm-fail").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-confirm-fail", "旅行").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Unknown));
        let Reconcile::Found { .. } = runtime.reconcile_read(&policy).unwrap() else {
            panic!("expected stored result");
        };
        fault.store(FAULT_CONFIRM_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Unknown));
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(runtime.reconcile_read(&policy), Ok(Reconcile::Found { digest: result_digest(&room.0, "capture:req-confirm-fail").unwrap() }));
        let completed = runtime.confirm_reconciled(&policy).unwrap();
        assert_eq!(completed.output, "旅行");
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Confirmed { .. })).count(), 1);
        assert_eq!(result_count(&room.0), 1);
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Stale));
        println!("VOICE_SWITCH confirm_failure=unknown re_reconcile=required duplicate_confirmed=0 result_files=1");
    }

    #[test]
    fn uncertain_stop_receipt_blocks_retry_and_activation() {
        let room = Room::new("stop-uncertain");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-stop-uncertain").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-stop-uncertain", "旅行").unwrap();
        let Transition::Waiting { stop, .. } = runtime
            .switch(
                &policy,
                &old,
                "synthetic-guided",
                CAPTURE_CAPABILITY,
                INTERFACE_VERSION,
                PLAYBACK_CAPABILITY,
                INTERFACE_VERSION,
            )
            .unwrap()
        else {
            panic!("expected waiting");
        };
        fault.store(FAULT_RECORD_AFTER, Ordering::SeqCst);
        assert_eq!(
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }),
            Err(Error::Journal)
        );
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        fault.store(FAULT_NONE, Ordering::SeqCst);
        assert_eq!(
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }),
            Err(Error::Blocked)
        );
        assert_eq!(events(&room.0).iter().filter(|e| matches!(e, Event::Stopped { .. })).count(), 1);
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(result_count(&room.0), 0);
        println!("VOICE_SWITCH stop_receipt_uncertain=blocked duplicate_receipt=0 activation=0 result_files=0");
    }

    #[test]
    fn unknown_mismatched_result_cannot_be_confirmed() {
        let room = Room::new("unknown-mismatch");
        let (policy, mut runtime, old, fault, counts) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-mismatch").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-mismatch", "旅行").unwrap();
        fault.store(FAULT_STORE_AFTER, Ordering::SeqCst);
        assert_eq!(runtime.complete_capture(&policy, &old, &capture), Err(Error::Unknown));
        assert_eq!(result_count(&room.0), 1);
        let path = room.0.join("results").join(FileJournal::name(&scope(), "result", "capture:req-mismatch"));
        fs::write(&path, "tampered").unwrap();
        let confirms = counts.confirms.load(Ordering::SeqCst);
        assert_eq!(runtime.reconcile_read(&policy), Ok(Reconcile::Mismatch));
        assert_eq!(runtime.confirm_reconciled(&policy), Err(Error::Invalid));
        assert_eq!(counts.confirms.load(Ordering::SeqCst), confirms);
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(result_count(&room.0), 1);
        println!("VOICE_SWITCH unknown_mismatch=mismatch confirm=rejected blocked=1 result_files=1");
    }

    #[test]
    fn record_failure_blocks_without_partial_switch_and_emergency_stop_still_fences() {
        let room = Room::new("log-failure");
        let (policy, mut runtime, old, fault, _) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-log-failure").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-log-failure", "旅行").unwrap();
        fault.store(FAULT_RECORD_BEFORE, Ordering::SeqCst);
        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Journal)
        );
        assert_eq!(runtime.status(&policy), Err(Error::Blocked));
        assert_eq!(runtime.begin_capture(&policy, &old, "req-blocked"), Err(Error::Blocked));
        assert!(!events(&room.0).iter().any(|e| matches!(e, Event::SwitchRequested { generation: 2, .. })));
        let Transition::Waiting { stop, capture: true, target: None, .. } = runtime.emergency_stop() else {
            panic!("expected emergency stop fencing capture");
        };
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-after", "x"), Err(Error::Blocked));
        fault.store(FAULT_NONE, Ordering::SeqCst);
        let StopOutcome::Settled { transition, .. } =
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }).unwrap()
        else {
            panic!("expected stopped");
        };
        assert_eq!(transition, Transition::Stopped);
        assert_eq!(result_count(&room.0), 0);
        println!("VOICE_SWITCH log_failure=blocked partial_switch=0 emergency_stop=immediate result_files=0");
    }

    const CHILD_MODE: &str = "PAWKO_VOICE_CHILD_MODE";
    const CHILD_ROOT: &str = "PAWKO_VOICE_CHILD_ROOT";
    const CHILD_KIND: &str = "PAWKO_VOICE_CHILD_KIND";
    const CHILD_ID: &str = "PAWKO_VOICE_CHILD_ID";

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
                    Ok("capture-event") => ClaimKind::CaptureEvent,
                    Ok("playback") => ClaimKind::Playback,
                    Ok("playback-segment") => ClaimKind::PlaybackSegment,
                    _ => ClaimKind::Capture,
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
            "runtime-claim" => {
                let mut policy = Policy::default();
                policy.grant(scope.clone());
                let (mut runtime, ticket) = VoiceRuntime::new(
                    &policy,
                    scope.clone(),
                    "synthetic-clear",
                    CAPTURE_CAPABILITY,
                    INTERFACE_VERSION,
                    PLAYBACK_CAPABILITY,
                    INTERFACE_VERSION,
                    Box::new(journal),
                )
                .unwrap();
                let id = std::env::var(CHILD_ID).unwrap();
                let kind = std::env::var(CHILD_KIND).unwrap();
                let result = match kind.as_str() {
                    "callback" => runtime.listen(&policy, &ticket, &id),
                    "playback" => runtime.begin_playback(&policy, &ticket, &id).map(|_| ()),
                    "capture-event" => runtime.begin_capture(&policy, &ticket, &format!("child-cap-{id}")).and_then(|capture| {
                        runtime.capture_segment(&policy, &ticket, &capture, &id, "child").map(|_| ())
                    }),
                    "playback-segment" => runtime.begin_playback(&policy, &ticket, &format!("child-play-{id}")).and_then(|playback| {
                        runtime.play_segment(&policy, &ticket, &playback, &id, "child").map(|_| ())
                    }),
                    _ => runtime.begin_capture(&policy, &ticket, &id).map(|_| ()),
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
            .args(["--exact", "voice_service::tests::child_fixture_modes"])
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
        let (policy, mut runtime, old, _, counts) = setup(&room, "synthetic-clear");
        let capture = runtime.begin_capture(&policy, &old, "req-lock").unwrap();
        runtime.capture_segment(&policy, &old, &capture, "seg-lock", "旅行").unwrap();
        let mut child = spawn_child("lock", &room.0);
        let ready = room.0.join("lock-ready");
        for _ in 0..500 {
            if ready.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready.exists(), "lock child did not acquire task lock");
        assert_eq!(
            runtime.switch(&policy, &old, "synthetic-guided", CAPTURE_CAPABILITY, 1, PLAYBACK_CAPABILITY, 1),
            Err(Error::Locked)
        );
        assert_eq!(runtime.capture_segment(&policy, &old, &capture, "seg-locked", "x"), Err(Error::Locked));
        assert_eq!(runtime.begin_playback(&policy, &old, "req-locked-play"), Err(Error::Locked));
        assert_eq!(runtime.listen(&policy, &old, "cb-locked"), Err(Error::Locked));
        assert_eq!(runtime.status(&policy).unwrap(), Transition::Active(old.clone()));
        let Transition::Waiting { stop, capture: true, target: None, .. } = runtime.emergency_stop() else {
            panic!("expected emergency stop without lock");
        };
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"x").unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
        let StopOutcome::Settled { transition, .. } =
            runtime.acknowledge_stop(&policy, &stop, StopAck { capture: true, playback: false }).unwrap()
        else {
            panic!("expected stopped");
        };
        assert_eq!(transition, Transition::Stopped);
        // Revocation also fences locally without waiting on the lock.
        let room2 = Room::new("lock-revoke");
        let (mut policy2, mut runtime2, ticket2, _, _) = setup(&room2, "synthetic-clear");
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
        assert_eq!(runtime2.begin_capture(&policy2, &ticket2, "req-revoked").unwrap_err(), Error::Denied);
        let room3 = Room::new("callback-panic");
        let (policy3, mut runtime3, ticket3, _, _) = setup(&room3, "synthetic-clear");
        runtime3.listen(&policy3, &ticket3, "cb-panic").unwrap();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = runtime3.dispatch_callback(&policy3, &ticket3, "cb-panic", || panic!("synthetic callback panic"));
        }));
        assert!(panicked.is_err());
        assert!(matches!(runtime3.status(&policy3).unwrap(), Transition::Active(_)));
        runtime3.listen(&policy3, &ticket3, "cb-after-panic").unwrap();
        runtime3.dispatch_callback(&policy3, &ticket3, "cb-after-panic", || {}).unwrap();
        assert!(counts.locks.load(Ordering::SeqCst) > 0);
        println!("VOICE_SWITCH task_lock=held_by_child switch_segment_begin_listen=locked emergency_stop=immediate revoke=immediate callback_panic=lock_released");
    }

    #[test]
    fn durable_claims_survive_restart_and_two_processes_claim_once() {
        let room = Room::new("claims");
        let (policy, mut runtime, ticket, _, _) = setup(&room, "synthetic-clear");
        runtime.listen(&policy, &ticket, "cb-shared").unwrap();
        let capture = runtime.begin_capture(&policy, &ticket, "cap-shared").unwrap();
        runtime.capture_segment(&policy, &ticket, &capture, "seg-shared", "旅行").unwrap();
        let playback = runtime.begin_playback(&policy, &ticket, "play-shared").unwrap();
        runtime.play_segment(&policy, &ticket, &playback, "p-seg-shared", "旅行").unwrap();
        for (kind, id) in [
            ("callback", "cb-shared"),
            ("capture", "cap-shared"),
            ("capture-event", "seg-shared"),
            ("playback", "play-shared"),
            ("playback-segment", "p-seg-shared"),
        ] {
            let status = ProcessCommand::new(child_exe())
                .args(["--exact", "voice_service::tests::child_fixture_modes"])
                .env(CHILD_MODE, "runtime-claim")
                .env(CHILD_ROOT, &room.0)
                .env(CHILD_KIND, kind)
                .env(CHILD_ID, id)
                .stdout(Stdio::null())
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(2), "child {kind} claim must be duplicate");
        }
        for (kind, id) in [
            ("callback", "cb-child-fresh"),
            ("capture", "cap-child-fresh"),
            ("capture-event", "seg-child-fresh"),
            ("playback", "play-child-fresh"),
            ("playback-segment", "p-seg-child-fresh"),
        ] {
            let status = ProcessCommand::new(child_exe())
                .args(["--exact", "voice_service::tests::child_fixture_modes"])
                .env(CHILD_MODE, "runtime-claim")
                .env(CHILD_ROOT, &room.0)
                .env(CHILD_KIND, kind)
                .env(CHILD_ID, id)
                .stdout(Stdio::null())
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(0), "child fresh {kind} claim must succeed");
        }
        let run_race = |kind: &str, id: &str| {
            let spawn = || {
                ProcessCommand::new(child_exe())
                    .args(["--exact", "voice_service::tests::child_fixture_modes"])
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
        run_race("capture", "race-capture");
        run_race("playback-segment", "race-playback-segment");
        assert_eq!(result_count(&room.0), 0);
        println!("VOICE_SWITCH durable_claims=restart_duplicate_and_two_process_races one_fresh_one_duplicate=1");
    }
}
