//! Development-only DebugPanel: logs API calls/events with secret redaction.
//! In release builds (`not(debug_assertions)`) everything here is a no-op.

#[cfg(debug_assertions)]
mod imp {
    use dioxus::prelude::*;
    use serde::Serialize;
    use serde_json::{json, Value};

    use crate::api_client::normalize_error;
    use crate::components::{Chip, Modal};
    use crate::redaction::redact_json;
    use crate::state::AppUi;
    use crate::utils::next_id;

    #[derive(Clone, PartialEq)]
    pub struct DebugEntry {
        pub id: u64,
        pub name: String,
        pub args: Value,
        pub ok: bool,
        pub result: Option<Value>,
        pub error: Option<String>,
    }

    pub static LOGS: GlobalSignal<Vec<DebugEntry>> = Signal::global(Vec::new);

    fn sanitize(value: Value) -> Value {
        match value {
            Value::String(text) if text.chars().count() > 400 => {
                Value::String(format!("[{} caractères omis]", text.chars().count()))
            }
            Value::Array(items) => Value::Array(items.into_iter().map(sanitize).collect()),
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(key, value)| {
                        let lowered = key.to_lowercase();
                        if lowered.contains("dataurl")
                            || lowered.contains("data_url")
                            || lowered.contains("apikey")
                            || lowered.contains("password")
                            || lowered.contains("token")
                        {
                            (key, Value::String("[REDACTED]".to_string()))
                        } else {
                            (key, sanitize(value))
                        }
                    })
                    .collect(),
            ),
            other => other,
        }
    }

    fn push_entry(entry: DebugEntry) {
        let mut logs = LOGS.write();
        logs.insert(0, entry);
        logs.truncate(120);
    }

    pub fn record_api<T: Serialize>(
        name: &'static str,
        args: Value,
        result: &api::error::ApiResult<T>,
    ) {
        let entry = match result {
            Ok(value) => DebugEntry {
                id: next_id(),
                name: format!("api:{name}"),
                args: sanitize(redact_json(&args)),
                ok: true,
                result: serde_json::to_value(value)
                    .ok()
                    .map(|value| sanitize(redact_json(&value))),
                error: None,
            },
            Err(error) => DebugEntry {
                id: next_id(),
                name: format!("api:{name}"),
                args: sanitize(redact_json(&args)),
                ok: false,
                result: None,
                error: Some(normalize_error(error).message),
            },
        };
        push_entry(entry);
    }

    pub fn record_event(name: &'static str, detail: &str) {
        push_entry(DebugEntry {
            id: next_id(),
            name: format!("event:{name}"),
            args: sanitize(redact_json(&json!({ "detail": detail }))),
            ok: true,
            result: None,
            error: None,
        });
    }

    #[component]
    pub fn DebugPanel() -> Element {
        let ui = use_context::<AppUi>();
        let mut open = use_signal(|| false);
        let mut section = use_signal(|| "api".to_string());

        use_effect(move || {
            #[cfg(not(feature = "server"))]
            {
                let mut eval = document::eval(
                    r#"
                    window.addEventListener('keydown', (event) => {
                        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'd') {
                            event.preventDefault();
                            dioxus.send('toggle');
                        }
                    });
                    "#,
                );
                spawn(async move {
                    while let Ok(message) = eval.recv::<String>().await {
                        if message == "toggle" {
                            open.toggle();
                        }
                    }
                });
            }
        });

        let logs = LOGS.read().clone();
        let settings_snapshot = json!({
            "theme": ui.theme(),
            "lang": ui.lang(),
            "animationsEnabled": ui.animations_enabled(),
            "notificationsEnabled": ui.notifications_enabled(),
            "currentProjectId": ui.current_project_id(),
            "currentEpisodeId": ui.current_episode_id(),
        });
        let settings_pretty = serde_json::to_string_pretty(&redact_json(&settings_snapshot))
            .unwrap_or_else(|_| "{}".to_string());

        rsx! {
            Modal {
                open: open(),
                title: "Debug (développement)".to_string(),
                description: Some("Les valeurs sensibles sont systématiquement masquées. Raccourci : Ctrl/⌘ + D.".to_string()),
                wide: true,
                on_close: move |()| open.set(false),
                div { class: "tabs",
                    button {
                        class: if section() == "api" { "tab tab-active" } else { "tab" },
                        r#type: "button",
                        onclick: move |_| section.set("api".to_string()),
                        "Journal API ({logs.len()})"
                    }
                    button {
                        class: if section() == "settings" { "tab tab-active" } else { "tab" },
                        r#type: "button",
                        onclick: move |_| section.set("settings".to_string()),
                        "Réglages"
                    }
                }
                if section() == "api" {
                    if logs.is_empty() {
                        p { class: "muted text-sm", "Aucun appel API enregistré pour le moment." }
                    } else {
                        div { class: "flex flex-col gap-2",
                            for entry in logs.iter() {
                                div { key: "{entry.id}", class: "panel-flat",
                                    div { class: "flex flex-wrap items-center gap-2",
                                        Chip { tone: if entry.ok { "ok".to_string() } else { "danger".to_string() },
                                            if entry.ok { "OK" } else { "ERREUR" }
                                        }
                                        strong { class: "text-sm", {entry.name.clone()} }
                                    }
                                    if let Some(error) = entry.error.clone() {
                                        p { class: "error-text", {error} }
                                    }
                                    pre { class: "job-log",
                                        {serde_json::to_string_pretty(&entry.args).unwrap_or_default()}
                                    }
                                    if let Some(result) = entry.result.clone() {
                                        pre { class: "job-log",
                                            {serde_json::to_string_pretty(&result).unwrap_or_default()}
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else {
                    p { class: "section-title", "État des préférences (redacté)" }
                    pre { class: "job-log", style: "max-height: 320px;", {settings_pretty} }
                }
            }
        }
    }
}

#[cfg(debug_assertions)]
pub use imp::{record_api, record_event, DebugPanel};

#[cfg(not(debug_assertions))]
pub fn DebugPanel() -> dioxus::prelude::Element {
    use dioxus::prelude::*;
    rsx! {}
}

#[cfg(not(debug_assertions))]
pub fn record_api<T: serde::Serialize>(
    _name: &'static str,
    _args: serde_json::Value,
    _result: &api::error::ApiResult<T>,
) {
}

#[cfg(not(debug_assertions))]
pub fn record_event(_name: &'static str, _detail: &str) {}
