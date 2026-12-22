use dioxus::prelude::*;

use super::button::Button;

#[component]
pub fn Modal(
    open: bool,
    title: String,
    #[props(default)] description: Option<String>,
    #[props(default)] wide: bool,
    #[props(default)] on_close: Option<EventHandler<()>>,
    #[props(default)] footer: Option<Element>,
    children: Element,
) -> Element {
    use_effect(move || {
        #[cfg(not(feature = "server"))]
        {
            if open {
                document::eval(
                    "setTimeout(() => { const el = document.querySelector('.modal [data-autofocus], .modal button, .modal input, .modal textarea, .modal select'); if (el) el.focus(); }, 0);",
                );
            }
        }
    });

    if !open {
        return rsx! {};
    }

    let close = on_close;
    let close2 = on_close;
    let class = if wide { "modal modal-wide" } else { "modal" };
    rsx! {
        div {
            class: "modal-backdrop",
            onclick: move |_| {
                if let Some(handler) = close {
                    handler.call(());
                }
            },
            div {
                class: "{class}",
                role: "dialog",
                aria_modal: "true",
                aria_label: "{title}",
                tabindex: "-1",
                onclick: move |event| event.stop_propagation(),
                onkeydown: move |event| {
                    if event.key() == Key::Escape {
                        if let Some(handler) = close2 {
                            handler.call(());
                        }
                    }
                },
                div { class: "modal-inner",
                    div { class: "modal-header",
                        div {
                            h2 { class: "modal-title", "{title}" }
                            if let Some(description) = description {
                                p { class: "modal-desc", "{description}" }
                            }
                        }
                        Button {
                            variant: "ghost".to_string(),
                            small: true,
                            icon: Some("x".to_string()),
                            aria_label: Some("Fermer".to_string()),
                            onclick: move |_| {
                                if let Some(handler) = on_close {
                                    handler.call(());
                                }
                            },
                        }
                    }
                    div { class: "modal-body", {children} }
                    if let Some(footer) = footer {
                        div { class: "modal-footer", {footer} }
                    }
                }
            }
        }
    }
}

#[component]
pub fn ConfirmDialog(
    open: bool,
    title: String,
    #[props(default)] description: Option<String>,
    #[props(default = "Confirmer".to_string())] confirm_label: String,
    #[props(default)] danger: bool,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
    children: Element,
) -> Element {
    let variant = if danger { "danger" } else { "primary" };
    let footer = rsx! {
        Button {
            variant: "ghost".to_string(),
            onclick: move |_| on_cancel.call(()),
            "Annuler"
        }
        Button {
            variant: variant.to_string(),
            onclick: move |_| on_confirm.call(()),
            "{confirm_label}"
        }
    };
    rsx! {
        Modal {
            open: open,
            title: title,
            description: description,
            on_close: move |()| on_cancel.call(()),
            footer: footer,
            {children}
        }
    }
}
