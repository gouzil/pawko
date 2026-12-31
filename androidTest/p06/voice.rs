use nsh::{
    AppView, ComponentContext, Components, NativeComponent, SurfaceOptions,
    jni::{JNIEnv, objects::GlobalRef},
};
use nsh_core::JsonValue;
mod entry;
#[cfg(feature = "n05")]
mod n05;
#[cfg(feature = "n07")]
mod n07;
use serde_json::json;
use std::{fs, rc::Rc};
const ROOT: &str = "/data/user/0/com.example.pawkop06voice/files";

mod album;
mod session;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
static REVISION: AtomicUsize = AtomicUsize::new(0);

struct HostState {
    live: Option<session::Session>,
    // Deliberately no voice tickets, journal or runtime for a restored album.
    bound: Option<(album::Album, pawko_album::policy::Policy)>,
}
static SESSION: Mutex<HostState> = Mutex::new(HostState {
    live: None,
    bound: None,
});

fn handle(op: &str, source: &str) -> String {
    static DIAGNOSTIC: std::sync::Once = std::sync::Once::new();
    DIAGNOSTIC.call_once(|| {
        fs::create_dir_all(ROOT).unwrap();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = fs::write(format!("{ROOT}/fixture-error"), format!("{info}"));
            previous(info);
        }));
    });
    #[cfg(feature = "n07")]
    let observed =
        matches!(source, "page" | "launcher") && matches!(op, "interrupt" | "mute" | "stop");
    #[cfg(feature = "n07")]
    if observed {
        n07::mark("voice_request", json!({"op":op,"origin":source}));
    }
    let mut host = SESSION.lock().unwrap();
    #[cfg(feature = "n07")]
    if observed {
        n07::mark("voice_processing", json!({"op":op,"origin":source}));
    }
    let HostState { live: slot, bound } = &mut *host;
    if op == "new" && source == "page" && slot.as_ref().is_none_or(|s| s.done()) {
        *bound = None;
        *slot = Some(session::Session::new());
    }
    let mut state = match slot.as_mut() {
        Some(session) => session.apply(op, source),
        None => match session::Session::history(bound, op, source) {
            Some(history) => history,
            None => return "暂无合成会话".into(),
        },
    };
    #[cfg(feature = "n07")]
    if observed {
        n07::mark(
            "voice_result",
            json!({"op":op,"phase":state["phase"],"playing":state["playing"]}),
        );
    }
    state["sequence"] = json!(REVISION.fetch_add(1, Ordering::Relaxed) + 1);
    state["origin"] = json!(source);
    state["op"] = json!(op);
    state["pid"] = json!(std::process::id());
    fs::write(format!("{ROOT}/next"), state.to_string()).unwrap();
    fs::rename(format!("{ROOT}/next"), format!("{ROOT}/state")).unwrap();
    state["text"].as_str().unwrap().to_owned()
}

struct Host {
    view: AppView,
    context: ComponentContext,
    #[cfg(feature = "n05")]
    copy: n05::Fixture,
}

impl NativeComponent for Host {
    fn view(&self) -> &GlobalRef {
        self.view.view()
    }
    fn set_prop(&mut self, _: &mut JNIEnv<'_>, key: &str, value: Option<&JsonValue>) {
        if key != "action" {
            return;
        }
        let Some(command) = value.and_then(JsonValue::as_str) else {
            return;
        };
        let Some((_, action)) = command.split_once('|') else {
            return;
        };
        #[cfg(feature = "n05")]
        if let Some(action) = action.strip_prefix("n05-") {
            self.context.emit("state", json!(self.copy.apply(action)));
            return;
        }
        #[cfg(feature = "n07")]
        if let Some(value) = n07::command(action) {
            self.context.emit("state", json!(value));
            return;
        }
        let value = handle(action, "page");
        self.context.emit("state", json!(value));
    }
}
nsh::components!(|components: &Components| {
    #[cfg(feature = "n07")]
    components.register("test.n07.guest", Rc::new(n07::guest));
    components.register(
        "test.p06",
        Rc::new(|context: ComponentContext| -> Box<dyn NativeComponent> {
            let view = context
                .with_env(|env| {
                    AppView::new(
                        env,
                        context.android_context().as_obj(),
                        SurfaceOptions::default(),
                    )
                })
                .unwrap();
            Box::new(Host {
                view,
                context,
                #[cfg(feature = "n05")]
                copy: n05::Fixture::default(),
            })
        }),
    );
});
