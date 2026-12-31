//! Built-in synthetic checklist task for isolated native hosts.
//!
//! This compiled-in minimal capability stands in for the PRD checklist task during
//! D01-D08 local scenarios. It accepts only built-in text items and owns no storage,
//! authorization, network, audio or plugin loading. The trusted host persists the
//! value, checks identity and executes each returned step. Pause needs an explicit
//! confirmation before new steps stop; resume continues from the next item.

use serde::{Deserialize, Serialize};

pub const MAX_ITEMS: usize = 60;
pub const MAX_ITEM_LEN: usize = 512;
pub const MAX_TITLE_LEN: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    PausePending,
    Paused,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub number: u32,
    pub item: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checklist {
    task_id: String,
    owner: String,
    executor: String,
    title: String,
    items: Vec<String>,
    progress: u32,
    state: State,
    revision: u64,
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.contains('\0')
}

impl Checklist {
    pub fn new(
        owner: &str,
        executor: &str,
        task_id: &str,
        title: &str,
        items: Vec<String>,
    ) -> Option<Self> {
        if !valid_text(owner, 256)
            || !valid_text(executor, 256)
            || !valid_text(task_id, 256)
            || !valid_text(title, MAX_TITLE_LEN)
            || items.is_empty()
            || items.len() > MAX_ITEMS
            || items.iter().any(|item| !valid_text(item, MAX_ITEM_LEN))
        {
            return None;
        }
        Some(Self {
            task_id: task_id.into(),
            owner: owner.into(),
            executor: executor.into(),
            title: title.into(),
            items,
            progress: 0,
            state: State::Running,
            revision: 1,
        })
    }

    pub fn task_id(&self) -> &str {
        &self.task_id
    }
    pub fn owner(&self) -> &str {
        &self.owner
    }
    pub fn executor(&self) -> &str {
        &self.executor
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn items(&self) -> &[String] {
        &self.items
    }
    pub fn progress(&self) -> u32 {
        self.progress
    }
    pub fn count(&self) -> u32 {
        self.items.len() as u32
    }
    pub fn state(&self) -> State {
        self.state
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn valid(&self) -> bool {
        valid_text(&self.owner, 256)
            && valid_text(&self.executor, 256)
            && valid_text(&self.task_id, 256)
            && valid_text(&self.title, MAX_TITLE_LEN)
            && !self.items.is_empty()
            && self.items.len() <= MAX_ITEMS
            && self.items.iter().all(|item| valid_text(item, MAX_ITEM_LEN))
            && self.progress <= self.count()
            && (self.state != State::Done || self.progress == self.count())
            && self.revision > 0
    }

    fn advance(&mut self) -> Option<()> {
        self.revision = self.revision.checked_add(1)?;
        Some(())
    }

    /// Advance exactly one synthetic item while Running. Pending or confirmed pause
    /// and done tasks perform no work and return None.
    pub fn step(&mut self) -> Option<Step> {
        if self.state != State::Running || self.progress >= self.count() {
            return None;
        }
        let index = self.progress as usize;
        let number = self.progress.checked_add(1)?;
        self.advance()?;
        self.progress = number;
        if self.progress == self.count() {
            self.state = State::Done;
        }
        Some(Step {
            number,
            item: self.items[index].clone(),
            done: self.state == State::Done,
        })
    }

    pub fn request_pause(&mut self) -> bool {
        if self.state == State::Running && self.progress < self.count() && self.advance().is_some() {
            self.state = State::PausePending;
            true
        } else {
            false
        }
    }

    pub fn confirm_pause(&mut self) -> bool {
        if self.state == State::PausePending && self.advance().is_some() {
            self.state = State::Paused;
            true
        } else {
            false
        }
    }

    pub fn resume(&mut self) -> bool {
        if self.state == State::Paused && self.advance().is_some() {
            self.state = State::Running;
            true
        } else {
            false
        }
    }

    /// Immediate local halt for a stop-all request; old queued commands must not resume it.
    pub fn halt(&mut self) -> bool {
        if self.state != State::Paused && self.progress < self.count() && self.advance().is_some() {
            self.state = State::Paused;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(count: usize) -> Vec<String> {
        (1..=count).map(|number| format!("条目 {number}")).collect()
    }

    #[test]
    fn checklist_pause_requires_confirmation_and_resumes_at_next_item() {
        let mut list = Checklist::new("甲", "甲Mac", "list-1", "旅行清单", items(3)).unwrap();
        assert_eq!(list.step().unwrap().item, "条目 1");
        assert_eq!(list.progress(), 1);
        assert!(list.request_pause());
        assert_eq!(list.state(), State::PausePending);
        assert_eq!(list.step(), None);
        assert!(list.confirm_pause());
        assert_eq!(list.state(), State::Paused);
        assert_eq!(list.step(), None);
        let revision = list.revision();
        assert!(list.resume());
        assert_eq!(list.state(), State::Running);
        assert_eq!(list.revision(), revision + 1);
        assert_eq!(list.step().unwrap().item, "条目 2");
        let done = list.step().unwrap();
        assert_eq!(done.number, 3);
        assert!(done.done);
        assert_eq!(list.state(), State::Done);
        assert_eq!(list.step(), None);
        assert!(!list.resume());
        assert!(list.valid());
    }

    #[test]
    fn checklist_rejects_empty_oversized_and_invalid_state() {
        assert!(Checklist::new("", "d", "t", "title", vec!["a".into()]).is_none());
        assert!(Checklist::new("o", "d", "t", "title", vec![]).is_none());
        assert!(Checklist::new("o", "d", "t", "title", vec!["a".into(); 61]).is_none());
        assert!(Checklist::new("o", "d", "t", "title", vec!["".into()]).is_none());
        let mut list = Checklist::new("o", "d", "t", "title", vec!["a".into()]).unwrap();
        assert!(list.halt());
        assert!(!list.halt());
        assert_eq!(list.resume(), true);
        assert_eq!(list.progress(), 0);
        list.state = State::Done;
        assert!(!list.valid());
    }
}
