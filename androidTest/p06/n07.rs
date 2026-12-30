//! One AppView with the SDK call budget, and an independent synthetic checklist.
use super::*;
use pawko_album::checklist::Checklist;
use serde_json::Value;
use std::{
    io::Write,
    sync::OnceLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const CHANNEL: &str = "pawko.fixture.n07";
const CAPS: &str = r#"{"host":["pawko.fixture.n07"]}"#;
static CLOCK: OnceLock<Instant> = OnceLock::new();
static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);
static NEXT_TRIAL: AtomicUsize = AtomicUsize::new(1);

struct Trial {
    id: usize,
    pulses: usize,
    checklist: Checklist,
}

fn record(trial: &Trial, event: &str, value: Value) {
    let us = CLOCK.get_or_init(Instant::now).elapsed().as_micros() as u64;
    let epoch_us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros() as u64;
    let row = json!({"case":trial.id,"pid":std::process::id(),"us":us,"epoch_ms":epoch_us/1000,
                     "epoch_us":epoch_us,"event":event,"data":value});
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(format!("{ROOT}/n07-trace"))
        .unwrap();
    file.write_all(format!("{row}\n").as_bytes()).unwrap();
}

pub fn mark(event: &str, data: Value) {
    if let Some(trial) = TRIAL.lock().unwrap().as_ref() {
        record(trial, event, data);
    }
}

fn advance(trial: &mut Trial, stage: &str) {
    let step = trial.checklist.step().unwrap();
    record(
        trial,
        "checklist",
        json!({
            "id":trial.checklist.task_id(),"stage":stage,"step":step.number,"done":step.done,
        }),
    );
}

pub fn command(action: &str) -> Option<String> {
    match action {
        "n07-prepare" => {
            let mut slot = TRIAL.lock().unwrap();
            let id = NEXT_TRIAL.fetch_add(1, Ordering::Relaxed);
            fs::write(format!("{ROOT}/n07-trace"), b"").unwrap();
            let mut trial = Trial {
                id,
                pulses: 0,
                checklist: Checklist::new(
                    "fixture",
                    "android-checklist",
                    &format!("checklist-{id}"),
                    "独立本机清单",
                    ["前置", "并行", "结束"].map(String::from).to_vec(),
                )
                .unwrap(),
            };
            advance(&mut trial, "before");
            *slot = Some(trial);
            Some("独立清单 1/3".into())
        }
        "n07-progress" => {
            let mut slot = TRIAL.lock().unwrap();
            let trial = slot.as_mut().unwrap();
            assert_eq!(trial.checklist.progress(), 2);
            advance(trial, "after");
            assert!(trial.checklist.step().is_none());
            Some("独立清单 3/3".into())
        }
        _ => None,
    }
}

struct Guest(AppView);

impl NativeComponent for Guest {
    fn view(&self) -> &GlobalRef {
        self.0.view()
    }

    fn set_prop(&mut self, _: &mut JNIEnv<'_>, _: &str, _: Option<&JsonValue>) {}
}

impl Drop for Guest {
    fn drop(&mut self) {
        mark("guest_close", json!({}));
    }
}

pub fn guest(context: ComponentContext) -> Box<dyn NativeComponent> {
    let mut options = SurfaceOptions::default();
    options.granted =
        Some(nsh::Capabilities::from_json(&serde_json::from_str(CAPS).unwrap()).unwrap());
    mark(
        "guest_open",
        json!({"call_budget_ms":options.limits.call_budget.as_millis() as u64}),
    );
    options.host.handle(CHANNEL, |call| {
        assert!(call.is_post());
        let event = call.data()["event"].as_str().unwrap();
        let js_ms = call.data()["epoch_ms"].as_u64().unwrap();
        let mut slot = TRIAL.lock().unwrap();
        let Some(trial) = slot.as_mut() else {
            return;
        };
        match event {
            "pulse" => {
                trial.pulses += 1;
                record(
                    trial,
                    event,
                    json!({"number":trial.pulses,"js_epoch_ms":js_ms}),
                );
                if trial.pulses == 1 {
                    let id = trial.id;
                    std::thread::spawn(move || {
                        let mut slot = TRIAL.lock().unwrap();
                        let trial = slot.as_mut().filter(|trial| trial.id == id).unwrap();
                        advance(trial, "during");
                    });
                }
            }
            "normal_begin" | "limit_begin" | "normal_returned" | "limit_returned" | "alive" => {
                record(trial, event, json!({"js_epoch_ms":js_ms}));
            }
            _ => panic!("unexpected guest probe event"),
        }
    });
    let view = context
        .with_env(|env| AppView::new(env, context.android_context().as_obj(), options))
        .unwrap();
    view.load(
        nsh::Bundle::source(include_str!("guest.js").to_owned())
            .with_capabilities_json(Some(CAPS))
            .unwrap(),
    );
    Box::new(Guest(view))
}
