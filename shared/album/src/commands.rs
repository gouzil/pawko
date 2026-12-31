//! Built-in synthetic interaction commands and stop ordering for D01-D08 scenarios.
//!
//! Input is a fixed scripted text utterance matched against an allowlist; this is
//! not speech recognition, audio capture, model inference, network transport or a
//! platform authorization API. Playback stores text markers only and produces no
//! audio. Stop-all delivery is an ordering model for the synthetic control channel.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    StopSpeaking,
    PauseAlbum,
    ResumeAlbum,
    StopAll,
    HandOffToPhone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unrecognized,
    Forbidden,
}

/// Match only the listed scripted phrases after removing spaces and common punctuation.
pub fn parse_scripted_command(text: &str) -> Result<Command, Refusal> {
    let normalized: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && !"，。！？,.!?、；;：:".contains(*c))
        .collect();
    if normalized.is_empty() || normalized.len() > 128 {
        return Err(Refusal::Unrecognized);
    }
    let command = match normalized.as_str() {
        "别说话" | "别说了" | "停止播报" | "安静" => Command::StopSpeaking,
        "暂停相册" => Command::PauseAlbum,
        "继续相册" => Command::ResumeAlbum,
        "全部停下" | "全部停止" | "全停" => Command::StopAll,
        "交给手机继续" => Command::HandOffToPhone,
        _ => {
            return Err(if ["删除", "分享", "发送", "覆盖", "外发", "发群"]
                .iter()
                .any(|word| normalized.contains(word))
            {
                Refusal::Forbidden
            } else {
                Refusal::Unrecognized
            })
        }
    };
    Ok(command)
}

/// Text-only playback model. A round identifier fences late audio; interrupting
/// advances the generation so old replies are discarded while new rounds can speak.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Playback {
    generation: u64,
    heard: Vec<String>,
    rejected: u64,
}

impl Playback {
    pub fn begin_round(&mut self) -> Option<u64> {
        self.generation = self.generation.checked_add(1)?;
        Some(self.generation)
    }
    /// Best-effort stop for the current reply. The next explicit round is heard again.
    pub fn interrupt(&mut self) -> Option<u64> {
        self.begin_round()
    }
    pub fn say(&mut self, round: u64, text: &str) -> bool {
        if self.generation > 0
            && round == self.generation
            && !text.is_empty()
            && text.len() <= 4096
        {
            self.heard.push(text.into());
            true
        } else {
            self.rejected += 1;
            false
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn heard(&self) -> &[String] {
        &self.heard
    }
    pub fn rejected(&self) -> u64 {
        self.rejected
    }
}

/// Local side of a stop-all request. `peer_ack` is absent while the disconnected
/// peer has not yet processed the stop notice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllStop {
    notice: u64,
    local_stopped: bool,
    peer_ack: Option<u64>,
}

impl AllStop {
    pub fn issue(notice: u64) -> Option<Self> {
        if notice == 0 {
            None
        } else {
            Some(Self {
                notice,
                local_stopped: true,
                peer_ack: None,
            })
        }
    }
    pub fn notice(&self) -> u64 {
        self.notice
    }
    pub fn local_stopped(&self) -> bool {
        self.local_stopped
    }
    pub fn peer_confirmed(&self) -> bool {
        self.peer_ack == Some(self.notice)
    }
    pub fn acknowledge(&mut self, notice: u64) -> bool {
        if self.local_stopped && notice == self.notice && self.peer_ack.is_none() {
            self.peer_ack = Some(notice);
            true
        } else {
            false
        }
    }
    pub fn report(&self, local: &str, peer: &str) -> String {
        if self.peer_confirmed() {
            format!("{local} 已停止新动作 · {peer} 已回执")
        } else {
            format!("{local} 已停止新动作 · {peer} 尚未确认停止")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FencedCommand {
    pub sequence: u64,
    pub command: Command,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconnectOutcome {
    pub stop_notice: u64,
    pub peer_stopped: bool,
    pub applied: Vec<Command>,
    pub rejected_old: usize,
}

/// Reconnect delivery: process stop notices first, then reject every queued command
/// at or below the stop fence. Only later commands may run.
pub fn deliver_after_disconnect(
    notices: &[u64],
    queued: &[FencedCommand],
) -> ReconnectOutcome {
    let stop_notice = notices.iter().copied().filter(|notice| *notice > 0).max().unwrap_or(0);
    let mut applied = Vec::new();
    let mut rejected_old = 0;
    for item in queued {
        if stop_notice > 0 && item.sequence <= stop_notice {
            rejected_old += 1;
        } else {
            applied.push(item.command);
        }
    }
    ReconnectOutcome {
        stop_notice,
        peer_stopped: stop_notice > 0,
        applied,
        rejected_old,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_is_an_allowlist_and_refuses_destructive_phrases() {
        assert_eq!(parse_scripted_command("别说话"), Ok(Command::StopSpeaking));
        assert_eq!(parse_scripted_command(" 安静！"), Ok(Command::StopSpeaking));
        assert_eq!(parse_scripted_command("暂停相册"), Ok(Command::PauseAlbum));
        assert_eq!(parse_scripted_command("继续相册"), Ok(Command::ResumeAlbum));
        assert_eq!(parse_scripted_command("全部停下"), Ok(Command::StopAll));
        assert_eq!(parse_scripted_command("交给手机继续"), Ok(Command::HandOffToPhone));
        assert_eq!(parse_scripted_command("暂停"), Err(Refusal::Unrecognized));
        assert_eq!(parse_scripted_command("帮我删除相册"), Err(Refusal::Forbidden));
        assert_eq!(parse_scripted_command(""), Err(Refusal::Unrecognized));
    }

    #[test]
    fn playback_drops_interrupted_round_but_hears_next_round() {
        let mut playback = Playback::default();
        let old = playback.begin_round().unwrap();
        playback.interrupt().unwrap();
        assert!(!playback.say(old, "旧音"));
        assert_eq!(playback.rejected(), 1);
        assert!(playback.heard().is_empty());
        let fresh = playback.begin_round().unwrap();
        assert!(playback.say(fresh, "新答"));
        assert_eq!(playback.heard(), ["新答"]);
        assert!(!playback.say(0, "无轮次"));
    }

    #[test]
    fn stop_notice_is_processed_before_older_queued_commands() {
        let mut stop = AllStop::issue(7).unwrap();
        assert!(!stop.peer_confirmed());
        assert_eq!(stop.report("甲Mac", "甲手机"), "甲Mac 已停止新动作 · 甲手机 尚未确认停止");
        let outcome = deliver_after_disconnect(
            &[7],
            &[
                FencedCommand { sequence: 6, command: Command::ResumeAlbum },
                FencedCommand { sequence: 5, command: Command::PauseAlbum },
            ],
        );
        assert_eq!(outcome.stop_notice, 7);
        assert!(outcome.peer_stopped);
        assert_eq!(outcome.rejected_old, 2);
        assert!(outcome.applied.is_empty());
        assert!(stop.acknowledge(7));
        assert!(!stop.acknowledge(7));
        assert_eq!(stop.report("甲Mac", "甲手机"), "甲Mac 已停止新动作 · 甲手机 已回执");
        let later = deliver_after_disconnect(
            &[7],
            &[FencedCommand { sequence: 8, command: Command::ResumeAlbum }],
        );
        assert_eq!(later.applied, [Command::ResumeAlbum]);
        assert_eq!(later.rejected_old, 0);
    }
}
