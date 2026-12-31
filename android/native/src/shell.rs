use nsh_core::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Tasks,
    Conversation,
    Devices,
    Me,
}

impl Tab {
    fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Tasks => "tasks",
            Self::Conversation => "conversation",
            Self::Devices => "devices",
            Self::Me => "me",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoicePhase {
    Listening,
    Answering,
    Muted,
    Ended,
}

impl VoicePhase {
    fn as_str(self) -> &'static str {
        match self {
            Self::Listening => "listening",
            Self::Answering => "answering",
            Self::Muted => "muted",
            Self::Ended => "ended",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellState {
    pub tab: Tab,
    pub map_open: bool,
    pub appearance: Appearance,
    pub voice: VoicePhase,
    pub voice_folded: bool,
    pub paw_visible: bool,
    pub paw_expanded: bool,
}

#[derive(Clone, Debug, PartialEq, JsObject)]
pub struct ShellSnapshot {
    pub tab: String,
    pub map_open: bool,
    pub appearance: String,
    pub voice_phase: String,
    pub voice_folded: bool,
    pub paw_visible: bool,
    pub paw_expanded: bool,
}

impl Default for ShellSnapshot {
    fn default() -> Self {
        ShellState::default().snapshot()
    }
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            tab: Tab::Home,
            map_open: false,
            appearance: Appearance::Light,
            voice: VoicePhase::Listening,
            voice_folded: false,
            paw_visible: false,
            paw_expanded: false,
        }
    }
}

impl ShellState {
    pub fn snapshot(&self) -> ShellSnapshot {
        ShellSnapshot {
            tab: self.tab.as_str().into(),
            map_open: self.map_open,
            appearance: self.appearance.as_str().into(),
            voice_phase: self.voice.as_str().into(),
            voice_folded: self.voice_folded,
            paw_visible: self.paw_visible,
            paw_expanded: self.paw_expanded,
        }
    }

    pub fn apply(&mut self, request: &str) -> Result<(), String> {
        let action = request
            .split_once('|')
            .map_or(request, |(_, action)| action);
        match action {
            "snapshot" => {}
            "nav.home" => {
                self.tab = Tab::Home;
                self.map_open = false;
            }
            "nav.tasks" => {
                self.tab = Tab::Tasks;
                self.map_open = false;
            }
            "nav.conversation" => {
                self.tab = Tab::Conversation;
                self.map_open = false;
            }
            "nav.devices" => {
                self.tab = Tab::Devices;
                self.map_open = false;
            }
            "nav.me" => {
                self.tab = Tab::Me;
                self.map_open = false;
            }
            "appearance.toggle" => {
                self.appearance = match self.appearance {
                    Appearance::Light => Appearance::Dark,
                    Appearance::Dark => Appearance::Light,
                };
            }
            "map.open" => {
                self.map_open = true;
                self.paw_visible = self.voice != VoicePhase::Ended
                    && (self.voice_folded || self.voice == VoicePhase::Answering);
                self.paw_expanded = self.voice == VoicePhase::Answering;
            }
            "map.close" => self.map_open = false,
            "voice.fold" => {
                self.voice_folded = true;
                self.paw_visible = self.voice != VoicePhase::Ended;
                self.paw_expanded = false;
            }
            "voice.unfold" => self.voice_folded = false,
            "voice.mute" => {
                if matches!(self.voice, VoicePhase::Listening | VoicePhase::Answering) {
                    self.voice = VoicePhase::Muted;
                }
            }
            "voice.resume" => {
                if matches!(self.voice, VoicePhase::Muted | VoicePhase::Ended) {
                    self.voice = VoicePhase::Listening;
                    if self.map_open {
                        self.paw_visible = true;
                        self.paw_expanded = true;
                    }
                }
            }
            "voice.interrupt" => {
                if self.voice == VoicePhase::Answering {
                    self.voice = VoicePhase::Listening;
                }
            }
            "voice.end" => {
                self.voice = VoicePhase::Ended;
                self.paw_visible = false;
                self.paw_expanded = false;
            }
            "voice.answer" => {
                if self.voice == VoicePhase::Listening {
                    self.voice = VoicePhase::Answering;
                    if self.map_open {
                        self.paw_visible = true;
                        self.paw_expanded = true;
                    }
                }
            }
            "paw.toggle" => {
                if self.paw_visible {
                    self.paw_expanded = !self.paw_expanded;
                } else if self.voice != VoicePhase::Ended {
                    self.paw_visible = true;
                    self.paw_expanded = true;
                }
            }
            "paw.hide" => {
                self.paw_visible = false;
                self.paw_expanded = false;
            }
            _ => return Err(format!("unknown shell action: {action}")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_snapshot_has_no_fabricated_data() {
        let snapshot = ShellState::default().snapshot();
        assert_eq!(snapshot.tab, "home");
        assert_eq!(snapshot.appearance, "light");
        assert_eq!(snapshot.voice_phase, "listening");
        assert!(!snapshot.map_open);
        assert!(!snapshot.paw_visible);
        let debug = format!("{snapshot:?}");
        for forbidden in [
            "MacBook",
            "Redmi",
            "沙坡尾",
            "厦门",
            "21:00",
            "主对话",
            "01:23",
            "pending",
            "active",
        ] {
            assert!(!debug.contains(forbidden), "unexpected demo data: {forbidden}");
        }
    }

    #[test]
    fn removed_demo_actions_are_rejected() {
        let mut state = ShellState::default();
        for action in [
            "task.open:offline-map",
            "task.toggle:download-classify",
            "route.start",
            "route.stop",
        ] {
            assert!(state.apply(action).is_err(), "demo action accepted: {action}");
        }
    }

    #[test]
    fn voice_answering_and_paw_controls_share_state() {
        let mut state = ShellState::default();
        state.apply("1|map.open").unwrap();
        state.apply("2|voice.answer").unwrap();
        assert!(state.map_open);
        assert_eq!(state.voice, VoicePhase::Answering);
        assert!(state.paw_visible);
        assert!(state.paw_expanded);

        state.apply("3|voice.interrupt").unwrap();
        assert_eq!(state.voice, VoicePhase::Listening);
        state.apply("4|voice.mute").unwrap();
        assert_eq!(state.voice, VoicePhase::Muted);
        state.apply("5|voice.resume").unwrap();
        assert_eq!(state.voice, VoicePhase::Listening);
        state.apply("6|voice.end").unwrap();
        assert_eq!(state.voice, VoicePhase::Ended);
        assert!(!state.paw_visible);
    }

    #[test]
    fn nav_and_appearance_are_rust_state() {
        let mut state = ShellState::default();
        state.apply("1|nav.tasks").unwrap();
        assert_eq!(state.tab, Tab::Tasks);
        state.apply("2|appearance.toggle").unwrap();
        assert_eq!(state.snapshot().appearance, "dark");
        assert!(state.apply("3|not-a-shell-action").is_err());
    }

    #[test]
    fn paw_hide_keeps_voice_answering_and_can_reopen() {
        let mut state = ShellState::default();
        state.apply("1|map.open").unwrap();
        state.apply("2|voice.answer").unwrap();
        state.apply("3|paw.hide").unwrap();
        assert!(!state.paw_visible);
        assert_eq!(state.voice, VoicePhase::Answering);
        state.apply("4|paw.toggle").unwrap();
        assert!(state.paw_visible);
        assert!(state.paw_expanded);
    }

    #[test]
    fn folding_voice_exposes_the_collapsed_floating_paw() {
        let mut state = ShellState::default();
        state.apply("1|voice.fold").unwrap();
        let snapshot = state.snapshot();
        assert!(snapshot.voice_folded);
        assert!(snapshot.paw_visible);
        assert!(!snapshot.paw_expanded);
    }

    #[test]
    fn map_keeps_the_paw_hidden_until_folded_or_answering() {
        let mut state = ShellState::default();
        state.apply("1|map.open").unwrap();
        assert!(state.map_open);
        assert!(!state.paw_visible);
        assert!(!state.paw_expanded);

        state.apply("2|voice.fold").unwrap();
        state.apply("3|map.open").unwrap();
        assert!(state.paw_visible);
        assert!(!state.paw_expanded);

        state.apply("4|voice.answer").unwrap();
        assert!(state.paw_visible);
        assert!(state.paw_expanded);
    }

    #[test]
    fn appearance_switches_between_the_shared_light_and_dark_tokens() {
        let mut state = ShellState::default();
        state.apply("1|appearance.toggle").unwrap();
        assert_eq!(state.appearance, Appearance::Dark);
        state.apply("2|appearance.toggle").unwrap();
        assert_eq!(state.appearance, Appearance::Light);
    }
}
