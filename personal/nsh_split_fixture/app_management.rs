//! Trusted experimental management panel for a host-selected installed split app.
use nsh_engine::{Bundle, HostChannel};
use nsh_package::PublicKey;
use pawko_personal_shared::{
    Ticket, exclusive::ExclusiveHost, experimental_activation::ActivationHead, policy::Scope,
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
const REMOVAL_ACTIONS: [&str; 4] = [
    "pawko.app.uninstall.preview",
    "pawko.app.uninstall.cancel",
    "pawko.app.uninstall",
    "pawko.app.reinstall",
];

pub struct ReinstallSelection {
    /// A separate host approval scope; the panel cannot create a grant for it.
    pub approval: Scope,
    pub signed_package: Vec<u8>,
}

pub struct SelectedApp {
    /// Trusted installed app, authorization page and installed request. The guest cannot select any scope.
    pub scope: Scope,
    pub package_digest: String,
    pub trust_dir: PathBuf,
    pub root: PublicKey,
    pub approved: Option<Value>,
    pub runtime: String,
    pub head: Option<Arc<dyn ActivationHead + Send + Sync>>,
    pub reinstall: Option<ReinstallSelection>,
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
    let methods: Vec<_> = ACTIONS
        .into_iter()
        .map(|(method, _)| method)
        .chain(REMOVAL_ACTIONS)
        .collect();
    let caps = json!({"host": methods, "network": {"hosts": [], "http": []}});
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
    let preview = Arc::new(Mutex::new(None));
    for method in ACTIONS
        .into_iter()
        .map(|(method, _)| method)
        .chain(REMOVAL_ACTIONS)
    {
        let owner = Arc::clone(&owner);
        let selection = Arc::clone(&selection);
        let preview = Arc::clone(&preview);
        channel.handle(method, move |call| {
            if call.is_post() || !call.data().is_null() {
                call.reject("invalid app management call");
                return;
            }
            let result = owner
                .lock()
                .map_err(|_| "app host unavailable".to_owned())
                .and_then(|mut owner| perform(host(&mut owner), &selection, method, &preview));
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
    method: &str,
    preview: &Mutex<Option<Ticket>>,
) -> Result<Value, String> {
    let authorize = |host: &mut ExclusiveHost, action: &str| {
        let mut scope = selected.scope.clone();
        scope.action = action.into();
        host.execute(|s| Ok(s.authorize(scope)))?
    };
    let app = &selected.scope.resource;
    let mut in_flight = 0;
    let trust = TrustInput {
        directory: &selected.trust_dir,
        root: &selected.root,
        approved: &selected.approved,
        runtime: &selected.runtime,
    };
    let head = selected
        .head
        .as_deref()
        .map(|head| head as &dyn ActivationHead);
    let status = match method {
        "pawko.app.uninstall.preview" => {
            let status_ticket = authorize(host, "app.status")?;
            let status = host.installed_app(&status_ticket, app)?;
            *preview
                .lock()
                .map_err(|_| "uninstall preview unavailable")? =
                Some(authorize(host, "app.uninstall")?);
            in_flight = selected
                .split_views
                .iter()
                .filter(|(id, _)| id == app)
                .map(|(_, channel)| channel.calls_in_flight())
                .sum();
            status
        }
        "pawko.app.uninstall.cancel" => {
            preview
                .lock()
                .map_err(|_| "uninstall preview unavailable")?
                .take();
            let ticket = authorize(host, "app.status")?;
            host.installed_app(&ticket, app)?
        }
        "pawko.app.uninstall" => {
            let ticket = preview
                .lock()
                .map_err(|_| "uninstall preview unavailable")?
                .take()
                .ok_or("uninstall preview required")?;
            let status = match head {
                Some(head) => host.uninstall_retaining_data_experimental(
                    &ticket,
                    app,
                    &selected.package_digest,
                    &trust,
                    head,
                )?,
                None => host.uninstall_retaining_data(&ticket, app, &selected.package_digest)?,
            };
            in_flight = retire_views(selected, app);
            status
        }
        "pawko.app.reinstall" => {
            let candidate = selected
                .reinstall
                .as_ref()
                .ok_or("reinstall selection unavailable")?;
            let ticket = host.execute(|s| Ok(s.authorize(candidate.approval.clone())))??;
            match head {
                Some(head) => host.reinstall_retained_app_experimental(
                    &ticket,
                    app,
                    &candidate.signed_package,
                    &trust,
                    head,
                )?,
                None => {
                    host.reinstall_retained_app(&ticket, app, &candidate.signed_package, &trust)?
                }
            }
        }
        "pawko.app.disable" => {
            let ticket = authorize(host, "app.disable")?;
            let status = host.disable_app(&ticket, app)?;
            in_flight = retire_views(selected, app);
            status
        }
        "pawko.app.reenable" => {
            let ticket = authorize(host, "app.reenable")?;
            host.reenable_app(&ticket, app, &selected.package_digest, &trust, head)?;
            let status = authorize(host, "app.status")?;
            host.installed_app(&status, app)?
        }
        _ => {
            let ticket = authorize(host, "app.status")?;
            host.installed_app(&ticket, app)?
        }
    };
    Ok(json!({
        "build": status.build, "installed": status.installed, "disabled": status.disabled,
        "draft_retained": status.draft_retained, "uninstall_receipt": status.uninstall_receipt.map(|id| id.to_string()),
        "startup_unconfirmed": status.startup_unconfirmed, "startup_failed": status.startup_failed,
        "in_flight": in_flight,
    }))
}

fn retire_views(selected: &SelectedApp, app: &str) -> usize {
    let mut pending = 0;
    for (_, channel) in selected.split_views.iter().filter(|(id, _)| id == app) {
        pending += channel.calls_in_flight();
        channel.remove_handler("pawko.split.open");
        channel.remove_handler("pawko.split.update");
    }
    pending
}
