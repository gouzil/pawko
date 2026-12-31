//! Isolated NSH component. The controller can replace synthetic observations, never executable code.
use nsh::{
    AppView, ComponentContext, Components, NativeComponent, SurfaceOptions,
    jni::{JNIEnv, objects::GlobalRef},
};
use nsh_core::JsonValue;
use pawko_album::{
    discovery::{RemoteReport, Selection, discover},
    policy::{Policy, Scope},
    services::{
        AlbumRuntime, AlbumTicket, Availability, Capability, Location, built_in_album_declarations,
        inspect,
    },
};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, io, path::Path, rc::Rc};

const ROOT: &str = "/data/user/0/com.example.pawkop01catalog/files";

struct Catalog {
    runtime: AlbumRuntime,
    policy: Policy,
    ticket: Option<AlbumTicket>,
    checked: bool,
    selected: Option<Selection>,
    revision: u32,
}

impl Catalog {
    fn snapshot(&mut self, action: &str) -> io::Result<Value> {
        let root = Path::new(ROOT);
        fs::create_dir_all(root)?;
        let invalid = || io::Error::other("invalid synthetic inventory");
        let profile = fs::read_to_string(root.join("profile"))?;
        if !matches!(
            profile.as_str(),
            "normal" | "disabled" | "incompatible" | "offline" | "only-mac"
        ) {
            self.selected = None;
            return Err(invalid());
        }
        let mut local = built_in_album_declarations();
        let cap = local[0].service.capability.clone();
        let exporter = local[0].service.package.clone();
        local[0].service.required.push(Capability {
            name: "album.auth".into(),
            version: 1,
        });
        local[0].service.optional.push(Capability {
            name: "album.notes".into(),
            version: 1,
        });
        let mut legacy = local[1].clone();
        legacy.compatible = false;
        local[1].enabled = false;
        let mac = local[0].clone();
        local[0].enabled = profile != "disabled";
        local[0].compatible = profile != "incompatible";
        let available = local[0].enabled && local[0].compatible && profile != "only-mac";
        if (!available || action == "stop") && self.ticket.is_some() {
            self.runtime.disable();
            // Retain the old ticket to observe invalidation through current() and effective().
        }
        if profile == "only-mac" {
            local.remove(0);
        }
        if action == "probe" || action == "stop" {
            self.checked = true;
        }
        if action == "activate" && available {
            // A reconciliation ticket cannot authorize reading a source file or exporting it.
            let scope = Scope {
                user: "fixture-user".into(),
                device: "fixture-phone".into(),
                page: "album".into(),
                task: "catalog-test".into(),
                resource: "private-album".into(),
                action: "export.reconcile".into(),
            };
            self.policy.grant(scope.clone());
            self.ticket = Some(
                self.runtime
                    .activate_recovery(&exporter, &self.policy, &scope)
                    .ok_or_else(invalid)?,
            );
            self.checked = true;
        }
        let current = self
            .ticket
            .as_ref()
            .and_then(|t| self.runtime.effective(t, &self.policy));
        let mut observed = HashMap::new();
        if self.checked {
            observed.insert(
                cap.clone(),
                current.map(|b| b.package.clone()).unwrap_or_default(),
            );
        }
        let remote = [
            RemoteReport {
                device: "Mac".into(),
                services: vec![mac],
                observed: if profile == "offline" {
                    HashMap::new()
                } else {
                    HashMap::from([(cap.clone(), exporter.clone())])
                },
            },
            RemoteReport {
                device: "Alt".into(),
                services: vec![legacy],
                observed: HashMap::new(),
            },
        ];
        let mut declarations = local.clone();
        for r in &remote {
            for mut d in r.services.clone() {
                d.location = Location::Remote(r.device.clone());
                declarations.push(d);
            }
        }
        let statuses = inspect(&declarations, &HashMap::new(), &observed);
        let entries =
            discover(&local, &observed, &remote, self.selected.as_ref()).map_err(|_| invalid())?;
        if entries.len() != statuses.len() {
            return Err(invalid());
        }
        let mut selected = None;
        let mut rows = Vec::new();
        for (entry, status) in entries.into_iter().zip(statuses) {
            let d = entry.declaration;
            let package = &d.service.package;
            let (device, online) = match &d.location {
                Location::Local => ("本机", true),
                Location::Remote(id) => (id.as_str(), id == "Mac" && profile != "offline"),
            };
            if d.location != status.declaration.location
                || package != &status.declaration.service.package
                || entry.installed_locally && status.effective != entry.actual
            {
                return Err(invalid());
            }
            let state = match status.availability {
                Availability::Disabled => "未启用",
                Availability::Incompatible => "平台不兼容",
                Availability::Remote if !online => "离线",
                Availability::Remote => "仅远端",
                Availability::Available => "已启用",
            };
            let eligible = matches!(status.availability, Availability::Available)
                || (matches!(status.availability, Availability::Remote)
                    && online
                    && entry.actual == Some(true));
            let id = format!("{device}/{package}");
            let wanted = if let Some(click) = action.strip_prefix("choose:") {
                click == id
            } else {
                entry.selected
            };
            let chosen = eligible && wanted;
            if chosen {
                selected = Some(Selection {
                    capability: cap.clone(),
                    package: package.clone(),
                    location: d.location.clone(),
                });
            }
            let dependencies = |items: &[Capability]| {
                if items.is_empty() {
                    return "无".to_owned();
                }
                items
                    .iter()
                    .map(|c| format!("{}@{}", c.name, c.version))
                    .collect::<Vec<_>>()
                    .join("、")
            };
            let observation = match entry.actual {
                None => "未观测",
                Some(false) => "未生效",
                Some(true) if entry.installed_locally => "本机生效",
                Some(true) => "远端报告生效",
            };
            let origin = if d.source == "built-in" {
                "内置"
            } else {
                return Err(invalid());
            };
            let place = if entry.installed_locally {
                "本机已装"
            } else {
                "本机未装"
            };
            let picked = if chosen { "已选" } else { "未选" };
            rows.push(json!({"id":id,"actual":entry.actual,"selected":chosen,"installed":entry.installed_locally,
                "title":format!("{} · {} · {} · {}",id,origin,d.package_version,place),
                "deps":format!("必需 {} · 可选 {}",dependencies(&d.service.required),dependencies(&d.service.optional)),
                "summary":format!("{picked} · {state} · {observation}")}));
        }
        self.selected = selected;
        self.revision += 1;
        let snapshot = json!({"rows":rows,"revision":self.revision,"profile":profile,
            "provider":current.map(|b| &b.package),"probed":self.checked,
            "ticket_current":self.ticket.as_ref().is_some_and(|t|self.runtime.current(t,&self.policy))});
        fs::write(root.join("observation.tmp"), serde_json::to_vec(&snapshot)?)?;
        fs::rename(root.join("observation.tmp"), root.join("observation"))?;
        Ok(snapshot)
    }
}

struct Host {
    view: AppView,
    context: ComponentContext,
    catalog: Catalog,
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
        let value = self
            .catalog
            .snapshot(action)
            .unwrap_or_else(|_| json!({"rows":[],"error":true}));
        self.context.emit("state", json!(value.to_string()));
    }
}
nsh::components!(|components: &Components| {
    components.register(
        "test.p01",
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
            let catalog = Catalog {
                runtime: AlbumRuntime::new().unwrap(),
                policy: Policy::default(),
                ticket: None,
                checked: false,
                selected: None,
                revision: 0,
            };
            Box::new(Host {
                view,
                context,
                catalog,
            })
        }),
    );
});
