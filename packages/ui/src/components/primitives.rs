use dioxus::prelude::*;

use super::icon::Icon;

#[component]
pub fn Card(
    #[props(default)] interactive: bool,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let class = if interactive {
        format!("card card-interactive {class}")
    } else {
        format!("card {class}")
    };
    rsx! {
        div { class: "{class}", {children} }
    }
}

#[component]
pub fn Chip(
    #[props(default = "neutral".to_string())] tone: String,
    #[props(default)] title: Option<String>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let tone_class = match tone.as_str() {
        "accent" => "chip-accent",
        "ok" => "chip-ok",
        "warn" => "chip-warn",
        "danger" => "chip-danger",
        _ => "",
    };
    let class = format!("chip {tone_class} {class}");
    rsx! {
        span { class: "{class}", title: title, {children} }
    }
}

#[component]
pub fn Field(
    label: String,
    #[props(default)] hint: Option<String>,
    #[props(default)] error: Option<String>,
    #[props(default)] html_for: Option<String>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "{class}",
            label { class: "label", r#for: html_for.clone().unwrap_or_default(), "{label}" }
            {children}
            if let Some(message) = error {
                span { class: "error-text", role: "alert", "{message}" }
            } else if let Some(message) = hint {
                span { class: "hint", "{message}" }
            }
        }
    }
}

#[component]
pub fn ProgressBar(
    value: f64,
    #[props(default = "Progression".to_string())] label: String,
) -> Element {
    let clamped = value.clamp(0.0, 100.0);
    let width = format!("{clamped:.0}%");
    rsx! {
        div {
            class: "progress",
            role: "progressbar",
            aria_valuenow: format!("{clamped:.0}"),
            aria_valuemin: "0",
            aria_valuemax: "100",
            aria_label: "{label}",
            i { style: "width: {width};" }
        }
    }
}

#[component]
pub fn EmptyState(
    #[props(default = "folder".to_string())] icon: String,
    title: String,
    description: String,
    #[props(default)] action: Option<Element>,
) -> Element {
    let icon_name: &'static str = match icon.as_str() {
        "film" => "film",
        "search" => "search",
        "image" => "image",
        "mic" => "mic",
        "grid" => "grid",
        _ => "folder",
    };
    rsx! {
        div { class: "empty-state",
            div { class: "empty-state-inner",
                div { class: "empty-icon", Icon { name: icon_name, size: "24px".to_string() } }
                h3 { "{title}" }
                p { class: "muted text-sm", "{description}" }
                if let Some(action) = action {
                    div { class: "mt-5 flex justify-center", {action} }
                }
            }
        }
    }
}

#[component]
pub fn Stepper(steps: Vec<String>, current: usize, on_select: EventHandler<usize>) -> Element {
    rsx! {
        ol { class: "steps-list", aria_label: "Étapes de création",
            for (index, label) in steps.iter().enumerate() {
                li { key: "{index}",
                    {
                        let state = if index == current { "current" } else if index < current { "done" } else { "todo" };
                        let class = if state == "current" { "step-btn step-btn-current" } else if state == "done" { "step-btn step-done" } else { "step-btn" };
                        rsx! {
                            button {
                                r#type: "button",
                                class: "{class}",
                                aria_current: if state == "current" { Some("step".to_string()) } else { None },
                                onclick: move |_| on_select.call(index),
                                span { class: "step-num",
                                    if state == "done" { Icon { name: "check", size: "12px".to_string() } } else { "{index + 1}" }
                                }
                                span { "{label}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ToastHost() -> Element {
    let ui = use_context::<crate::state::AppUi>();
    let toasts = ui.toasts.read().clone();
    if toasts.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "toast-host", role: "status", aria_live: "polite",
            for toast in toasts.iter() {
                {
                    let (class, icon) = match toast.kind {
                        crate::state::ToastKind::Error => ("toast toast-error", "alert"),
                        crate::state::ToastKind::Success => ("toast toast-success", "check"),
                        crate::state::ToastKind::Info => ("toast toast-info", "info"),
                    };
                    let id = toast.id;
                    rsx! {
                        div { key: "{toast.id}", class: "{class}",
                            Icon { name: icon, size: "18px".to_string() }
                            span { class: "toast-message", "{toast.message}" }
                            button {
                                r#type: "button",
                                class: "btn btn-ghost btn-sm btn-icon",
                                aria_label: "Fermer la notification",
                                onclick: move |_| crate::state::dismiss_toast(ui, id),
                                Icon { name: "x", size: "14px".to_string() }
                            }
                        }
                    }
                }
            }
        }
    }
}
