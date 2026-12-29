use super::{publish_record, Head, HeadReader, HeadStore, PublishError::*, Scope};
use std::{cell::Cell, collections::HashMap, sync::Mutex};

#[derive(Default, Clone, Copy)]
enum Fault {
    #[default]
    Normal,
    Missing,
    CompetingWriter,
    BeforeCommit,
    LostAck,
    Readback,
}

#[derive(Default)]
struct Protected {
    slots: Mutex<HashMap<Scope, Head>>,
    fault: Cell<Fault>,
    attempts: Cell<usize>,
}
impl HeadReader for Protected {
    fn load(&self, key: &Scope) -> Result<Option<Head>, ()> {
        if matches!(self.fault.get(), Fault::Missing) {
            return Err(());
        }
        Ok(self.slots.lock().unwrap().get(key).cloned())
    }
}
impl HeadStore for Protected {
    fn advance(&self, key: &Scope, expected: Option<&Head>, candidate: &Head) -> Result<(), ()> {
        let mut values = self.slots.lock().unwrap();
        self.attempts.set(self.attempts.get() + 1);
        let fault = self.fault.replace(Fault::Normal);
        if matches!(fault, Fault::CompetingWriter) {
            values.insert(key.clone(), Head::Current { version: 2, digest: [77; 32] });
        }
        if values.get(key) != expected || matches!(fault, Fault::BeforeCommit) {
            return Err(());
        }
        values.insert(key.clone(), candidate.clone());
        if matches!(fault, Fault::LostAck) {
            return Err(());
        }
        if matches!(fault, Fault::Readback) {
            self.fault.set(Fault::Missing);
        }
        Ok(())
    }
}

fn scope() -> Scope {
    Scope {
        user: "synthetic".into(),
        device: "fixture-device".into(),
        page: "protected-record".into(),
        action: "record.head".into(),
        task: "personal-build.v1".into(),
        resource: "fixture-app".into(),
    }
}

#[test]
fn isolated_record_heads_compare_version_and_digest_before_publish() {
    let store = Protected::default();
    let key = scope();
    let first = publish_record(&store, &key, None, [1; 32]).unwrap();
    assert_eq!(first, Head::Current { version: 1, digest: [1; 32] });
    let other = Scope { resource: "other-app".into(), ..key.clone() };
    let wrong = Head::Current { version: 1, digest: [2; 32] };
    assert_eq!(publish_record(&store, &key, None, [2; 32]), Err(Conflict));
    assert_eq!(publish_record(&store, &key, Some(&wrong), [2; 32]), Err(Conflict));
    assert_eq!(publish_record(&store, &other, Some(&first), [2; 32]), Err(Unavailable));
    for action in ["snapshot.head", "task.read", "auth.replay"] {
        let bad = Scope { action: action.into(), ..key.clone() };
        assert_eq!(publish_record(&store, &bad, None, [2; 32]), Err(Unavailable));
    }
    assert_eq!(store.attempts.get(), 1);
    let second = publish_record(&store, &key, Some(&first), [2; 32]).unwrap();
    assert_eq!(second, Head::Current { version: 2, digest: [2; 32] });
    assert_eq!(publish_record(&store, &key, Some(&first), [3; 32]), Err(Conflict));
    assert_eq!(
        publish_record(&store, &other, None, [9; 32]).unwrap(),
        Head::Current { version: 1, digest: [9; 32] }
    );
    assert_eq!(store.load(&key), Ok(Some(second)));
    assert_eq!(store.attempts.get(), 3);
}

#[test]
fn isolated_record_heads_block_loss_and_never_repeat_uncertain_cas() {
    let key = scope();
    let store = Protected::default();
    store.fault.set(Fault::Missing);
    assert_eq!(publish_record(&store, &key, None, [9; 32]), Err(Unavailable));
    store.fault.set(Fault::Normal);
    for head in [
        Head::Pending { version: 2 },
        Head::Current { version: 0, digest: [4; 32] },
        Head::Current { version: u64::MAX, digest: [3; 32] },
    ] {
        store.slots.lock().unwrap().insert(key.clone(), head.clone());
        assert!(publish_record(&store, &key, Some(&head), [0; 32]).is_err());
    }
    assert_eq!(store.attempts.get(), 0);

    for (fault, expected) in
        [(Fault::BeforeCommit, 1), (Fault::LostAck, 2), (Fault::Readback, 2), (Fault::CompetingWriter, 77)]
    {
        let store = Protected::default();
        let old = publish_record(&store, &key, None, [1; 32]).unwrap();
        store.fault.set(fault);
        assert_eq!(publish_record(&store, &key, Some(&old), [2; 32]), Err(Unknown));
        assert_eq!(store.attempts.get(), 2);
        store.fault.set(Fault::Normal);
        let actual = store.load(&key).unwrap().unwrap();
        assert_eq!(
            actual,
            Head::Current { version: if expected == 1 { 1 } else { 2 }, digest: [expected; 32] }
        );
    }
}
