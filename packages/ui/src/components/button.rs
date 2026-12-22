use dioxus::prelude::*;

use super::icon::Icon;

#[component]
pub fn Button(
    #[props(default = "default".to_string())] variant: String,
    #[props(default)] icon: Option<String>,
    #[props(default)] small: bool,
    #[props(default)] loading: bool,
    #[props(default)] disabled: bool,
    #[props(default)] autofocus: bool,
    #[props(default)] aria_label: Option<String>,
    #[props(default)] title: Option<String>,
    #[props(default)] class: String,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let variant_class = match variant.as_str() {
        "primary" => "btn-primary",
        "danger" => "btn-danger",
        "ghost" => "btn-ghost",
        _ => "",
    };
    let size_class = if small { "btn-sm" } else { "" };
    let class = format!("btn {variant_class} {size_class} {class}");
    let is_disabled = disabled || loading;
    let onclick = onclick;
    rsx! {
        button {
            r#type: "button",
            class: "{class}",
            disabled: is_disabled,
            autofocus: autofocus,
            aria_label: aria_label,
            title: title,
            onclick: move |event| {
                if !is_disabled {
                    if let Some(handler) = onclick {
                        handler.call(event);
                    }
                }
            },
            if loading {
                span { class: "btn-loading-spin", aria_hidden: "true" }
            } else if let Some(icon_name) = icon {
                Icon { name: leak_icon(&icon_name), size: if small { "14px".to_string() } else { "16px".to_string() } }
            }
            {children}
        }
    }
}

/// Icons are a fixed set; map dynamic names back to the static table.
fn leak_icon(name: &str) -> &'static str {
    match name {
        "plus" => "plus",
        "search" => "search",
        "play" => "play",
        "pause" => "pause",
        "stop" => "stop",
        "download" => "download",
        "upload" => "upload",
        "trash" => "trash",
        "copy" => "copy",
        "archive" => "archive",
        "settings" => "settings",
        "film" => "film",
        "sparkles" => "sparkles",
        "check" => "check",
        "x" => "x",
        "left" => "left",
        "right" => "right",
        "up" => "up",
        "down" => "down",
        "alert" => "alert",
        "refresh" => "refresh",
        "image" => "image",
        "mic" => "mic",
        "clock" => "clock",
        "folder" => "folder",
        "grid" => "grid",
        "sliders" => "sliders",
        "info" => "info",
        "edit" => "edit",
        "star" => "star",
        "monitor" => "monitor",
        "moon" => "moon",
        "sun" => "sun",
        "file" => "file",
        "key" => "key",
        "wave" => "wave",
        "news" => "news",
        "shield" => "shield",
        "music" => "music",
        "eye" => "eye",
        "plug" => "plug",
        _ => "info",
    }
}
