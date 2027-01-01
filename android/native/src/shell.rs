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
    Idle,
    Listening,
    Answering,
    Muted,
    Ended,
}

impl VoicePhase {
    fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Listening => "listening",
            Self::Answering => "answering",
            Self::Muted => "muted",
            Self::Ended => "ended",
        }
    }

    fn is_connected(self) -> bool {
        !matches!(self, Self::Idle | Self::Ended)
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
            voice: VoicePhase::Idle,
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
                self.paw_visible = self.voice.is_connected()
                    && (self.voice_folded || self.voice == VoicePhase::Answering);
                self.paw_expanded = self.voice == VoicePhase::Answering;
            }
            "map.close" => self.map_open = false,
            "voice.fold" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                self.voice_folded = true;
                self.paw_visible = true;
                self.paw_expanded = false;
            }
            "voice.unfold" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                self.voice_folded = false;
            }
            "voice.mute" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                if matches!(self.voice, VoicePhase::Listening | VoicePhase::Answering) {
                    self.voice = VoicePhase::Muted;
                }
            }
            "voice.resume" => {
                if self.voice != VoicePhase::Muted {
                    return Err("voice cannot resume without a host state".into());
                }
                self.voice = VoicePhase::Listening;
                if self.map_open {
                    self.paw_visible = true;
                    self.paw_expanded = true;
                }
            }
            "voice.interrupt" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                if self.voice == VoicePhase::Answering {
                    self.voice = VoicePhase::Listening;
                }
            }
            "voice.end" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                self.voice = VoicePhase::Ended;
                self.paw_visible = false;
                self.paw_expanded = false;
            }
            "paw.toggle" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                if self.paw_visible {
                    self.paw_expanded = !self.paw_expanded;
                } else {
                    self.paw_visible = true;
                    self.paw_expanded = true;
                }
            }
            "paw.hide" => {
                if !self.voice.is_connected() {
                    return Err("voice is not connected".into());
                }
                self.paw_visible = false;
                self.paw_expanded = false;
            }
            #[cfg(pawko_shell_test)]
            "test.listen" => {
                self.voice = VoicePhase::Listening;
                self.voice_folded = false;
                self.paw_visible = false;
                self.paw_expanded = false;
            }
            #[cfg(pawko_shell_test)]
            "test.answer" => {
                self.voice = VoicePhase::Answering;
                self.voice_folded = false;
                self.paw_visible = self.map_open;
                self.paw_expanded = self.map_open;
            }
            #[cfg(pawko_shell_test)]
            "test.idle" => {
                self.voice = VoicePhase::Idle;
                self.voice_folded = false;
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
    fn default_snapshot_is_idle_and_has_no_fabricated_data() {
        let snapshot = ShellState::default().snapshot();
        assert_eq!(snapshot.tab, "home");
        assert_eq!(snapshot.appearance, "light");
        assert_eq!(snapshot.voice_phase, "idle");
        assert!(!snapshot.map_open);
        assert!(!snapshot.voice_folded);
        assert!(!snapshot.paw_visible);
        assert!(!snapshot.paw_expanded);
        let debug = format!("{snapshot:?}");
        for forbidden in [
            "listening",
            "answering",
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
            assert!(!debug.contains(forbidden), "unexpected demo state: {forbidden}");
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
            "voice.answer",
        ] {
            assert!(state.apply(action).is_err(), "demo action accepted: {action}");
        }
    }

    #[test]
    fn idle_voice_has_no_controls_or_floating_paw() {
        let mut state = ShellState::default();
        for action in [
            "voice.fold",
            "voice.unfold",
            "voice.mute",
            "voice.resume",
            "voice.interrupt",
            "voice.end",
            "paw.toggle",
            "paw.hide",
        ] {
            assert!(state.apply(action).is_err(), "idle voice accepted: {action}");
        }
        state.apply("map.open").unwrap();
        assert!(state.map_open);
        assert!(!state.paw_visible);
        assert!(!state.paw_expanded);
        assert_eq!(state.snapshot().voice_phase, "idle");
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
    fn appearance_switches_between_the_shared_light_and_dark_tokens() {
        let mut state = ShellState::default();
        state.apply("1|appearance.toggle").unwrap();
        assert_eq!(state.appearance, Appearance::Dark);
        state.apply("2|appearance.toggle").unwrap();
        assert_eq!(state.appearance, Appearance::Light);
    }

    #[cfg(pawko_shell_test)]
    #[test]
    fn test_entry_controls_voice_and_paw_states() {
        let mut state = ShellState::default();
        state.apply("test.listen").unwrap();
        assert_eq!(state.voice, VoicePhase::Listening);
        state.apply("map.open").unwrap();
        assert!(!state.paw_visible);
        state.apply("test.answer").unwrap();
        assert_eq!(state.voice, VoicePhase::Answering);
        assert!(state.paw_visible);
        assert!(state.paw_expanded);
        state.apply("voice.interrupt").unwrap();
        assert_eq!(state.voice, VoicePhase::Listening);
        state.apply("voice.mute").unwrap();
        assert_eq!(state.voice, VoicePhase::Muted);
        state.apply("voice.resume").unwrap();
        assert_eq!(state.voice, VoicePhase::Listening);
        state.apply("voice.end").unwrap();
        assert_eq!(state.voice, VoicePhase::Ended);
        assert!(!state.paw_visible);
        assert!(state.apply("voice.resume").is_err());
        state.apply("test.idle").unwrap();
        assert_eq!(state.voice, VoicePhase::Idle);
    }

    #[cfg(pawko_shell_test)]
    #[test]
    fn folding_voice_exposes_the_collapsed_floating_paw() {
        let mut state = ShellState::default();
        state.apply("test.listen").unwrap();
        state.apply("voice.fold").unwrap();
        let snapshot = state.snapshot();
        assert!(snapshot.voice_folded);
        assert!(snapshot.paw_visible);
        assert!(!snapshot.paw_expanded);
    }

    #[cfg(pawko_shell_test)]
    #[test]
    fn ended_voice_is_terminal_without_resume_or_end_controls() {
        let mut state = ShellState::default();
        state.apply("test.listen").unwrap();
        state.apply("voice.end").unwrap();
        assert_eq!(state.voice, VoicePhase::Ended);
        assert!(!state.paw_visible);
        assert!(!state.paw_expanded);
        for action in [
            "voice.resume",
            "voice.end",
            "voice.interrupt",
            "voice.unfold",
            "voice.fold",
            "voice.mute",
            "paw.toggle",
            "paw.hide",
        ] {
            assert!(state.apply(action).is_err(), "ended voice accepted: {action}");
        }
        assert_eq!(state.voice, VoicePhase::Ended);
        state.apply("test.idle").unwrap();
        assert_eq!(state.voice, VoicePhase::Idle);
    }

    #[cfg(pawko_shell_test)]
    #[test]
    fn paw_hide_keeps_voice_answering_and_can_reopen() {
        let mut state = ShellState::default();
        state.apply("test.listen").unwrap();
        state.apply("map.open").unwrap();
        state.apply("test.answer").unwrap();
        state.apply("paw.hide").unwrap();
        assert!(!state.paw_visible);
        assert_eq!(state.voice, VoicePhase::Answering);
        state.apply("paw.toggle").unwrap();
        assert!(state.paw_visible);
        assert!(state.paw_expanded);
    }

    #[cfg(pawko_shell_test)]
    #[test]
    fn map_keeps_the_paw_hidden_until_folded_or_answering() {
        let mut state = ShellState::default();
        state.apply("test.listen").unwrap();
        state.apply("map.open").unwrap();
        assert!(state.map_open);
        assert!(!state.paw_visible);
        assert!(!state.paw_expanded);

        state.apply("voice.fold").unwrap();
        state.apply("map.open").unwrap();
        assert!(state.paw_visible);
        assert!(!state.paw_expanded);

        state.apply("test.answer").unwrap();
        assert!(state.paw_visible);
        assert!(state.paw_expanded);
    }

    #[cfg(not(pawko_shell_test))]
    #[test]
    fn test_actions_are_absent_in_product_builds() {
        let mut state = ShellState::default();
        for action in ["test.listen", "test.answer", "test.idle"] {
            assert!(state.apply(action).is_err(), "test action accepted: {action}");
        }
        assert_eq!(state.voice, VoicePhase::Idle);
    }
}
