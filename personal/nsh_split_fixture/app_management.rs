//! Trusted experimental management panel for a host-selected installed split app.
use nsh_engine::{Bundle, HostChannel};
use nsh_package::PublicKey;
use pawko_personal_shared::{
    exclusive::ExclusiveHost, experimental_activation::ActivationHead, policy::Scope,
    recovery::TrustInput,
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub const ACTIONS: [(&str, &str); 3] = [
    ("pawko.app.status", "app.status"),
    ("pawko.app.disable", "app.disable"),
    ("pawko.app.reenable", "app.reenable"),
];

pub struct SelectedApp {
    /// Trusted installed app, authorization page and installed request. The guest cannot select any scope.
    pub scope: Scope,
    pub package_digest: String,
    pub trust_dir: PathBuf,
    pub root: PublicKey,
    pub approved: Option<Value>,
    pub runtime: String,
    pub head: Option<Arc<dyn ActivationHead + Send + Sync>>,
    /// Host-owned split view registrations.
    pub split_views: Vec<(String, HostChannel)>,
}

pub fn bundle(display_name: &str) -> Result<Bundle, String> {
    let source = include_str!("management_view.js")
        .replace("__PAWKO_MANAGEMENT_CONTROLS__", "true")
        .replace(
            "__PAWKO_STATUS_LABELS__",
            &json!([
                display_name,
                "停用将停止该应用的分账调用，保留本机草稿和安装版本"
            ])
            .to_string(),
        );
    let caps = json!({"host": ACTIONS.map(|(name, _)| name), "network": {"hosts": [], "http": []}});
    Bundle::source(source)
        .with_capabilities_json(Some(&caps.to_string()))
        .map_err(|e| e.to_string())
}

pub fn channel<T: Send + 'static>(
    owner: Arc<Mutex<T>>,
    host: fn(&mut T) -> &mut ExclusiveHost,
    selection: SelectedApp,
) -> HostChannel {
    let channel = HostChannel::new();
    let selection = Arc::new(selection);
    for (method, action) in ACTIONS {
        let owner = Arc::clone(&owner);
        let selection = Arc::clone(&selection);
        channel.handle(method, move |call| {
            if call.is_post() || !call.data().is_null() {
                call.reject("invalid app management call");
                return;
            }
            let result = owner
                .lock()
                .map_err(|_| "app host unavailable".to_owned())
                .and_then(|mut owner| perform(host(&mut owner), &selection, action));
            match result {
                Ok(receipt) => call.resolve(receipt),
                Err(error) => call.reject(error),
            }
        });
    }
    channel
}

fn perform(
    host: &mut ExclusiveHost,
    selected: &SelectedApp,
    action: &str,
) -> Result<Value, String> {
    let authorize = |host: &mut ExclusiveHost, action: &str| {
        let mut scope = selected.scope.clone();
        scope.action = action.into();
        host.execute(|s| Ok(s.authorize(scope)))?
    };
    let app = &selected.scope.resource;
    let ticket = authorize(host, action)?;
    let mut in_flight = 0;
    let status = match action {
        "app.disable" => {
            let status = host.disable_app(&ticket, app)?;
            for (_, channel) in selected.split_views.iter().filter(|(id, _)| id == app) {
                in_flight += channel.calls_in_flight();
                channel.remove_handler("pawko.split.open");
                channel.remove_handler("pawko.split.update");
            }
            status
        }
        "app.reenable" => {
            let t = TrustInput {
                directory: &selected.trust_dir,
                root: &selected.root,
                approved: &selected.approved,
                runtime: &selected.runtime,
            };
            let head = selected
                .head
                .as_deref()
                .map(|head| head as &dyn ActivationHead);
            host.reenable_app(&ticket, app, &selected.package_digest, &t, head)?;
            let status = authorize(host, "app.status")?;
            host.installed_app(&status, app)?
        }
        _ => host.installed_app(&ticket, app)?,
    };
    Ok(json!({
        "build": status.build, "disabled": status.disabled, "draft_retained": status.draft_retained,
        "startup_unconfirmed": status.startup_unconfirmed, "startup_failed": status.startup_failed,
        "in_flight": in_flight,
    }))
}
