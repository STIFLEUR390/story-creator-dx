use dioxus::prelude::*;

#[component]
pub fn Icon(
    name: &'static str,
    #[props(default = "1em".to_string())] size: String,
    #[props(default = String::new())] class: String,
) -> Element {
    let shapes: Element = match name {
        "plus" => rsx! { path { d: "M12 5v14M5 12h14" } },
        "search" => rsx! {
            circle { cx: "11", cy: "11", r: "7" }
            path { d: "m20 20-3.5-3.5" }
        },
        "play" => rsx! { path { d: "M8 5v14l11-7z", fill: "currentColor", stroke: "none" } },
        "pause" => rsx! { path { d: "M9 5v14M15 5v14" } },
        "stop" => {
            rsx! { rect { x: "6", y: "6", width: "12", height: "12", rx: "2", fill: "currentColor", stroke: "none" } }
        }
        "download" => rsx! { path { d: "M12 3v12m0 0 4-4m-4 4-4-4M4 18v2h16v-2" } },
        "upload" => rsx! { path { d: "M12 17V5m0 0 4 4m-4-4L8 9M4 19h16" } },
        "trash" => rsx! { path { d: "M4 7h16M9 7V4h6v3m-9 0 1 13h10l1-13M10 11v6m4-6v6" } },
        "copy" => rsx! {
            rect { x: "8", y: "8", width: "12", height: "12", rx: "2" }
            path { d: "M16 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h3" }
        },
        "archive" => rsx! {
            rect { x: "3", y: "4", width: "18", height: "4", rx: "1" }
            path { d: "M5 8v11h14V8M10 12h4" }
        },
        "settings" => rsx! {
            circle { cx: "12", cy: "12", r: "3" }
            path { d: "M12 2v3m0 14v3M2 12h3m14 0h3M4.9 4.9 7 7m10 10 2.1 2.1M19.1 4.9 17 7M7 17l-2.1 2.1" }
        },
        "film" => rsx! {
            rect { x: "3", y: "4", width: "18", height: "16", rx: "2" }
            path { d: "M7 4v16M17 4v16M3 9h4m10 0h4M3 15h4m10 0h4" }
        },
        "sparkles" => {
            rsx! { path { d: "m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3ZM19 16l.7 2.3L22 19l-2.3.7L19 22l-.7-2.3L16 19l2.3-.7L19 16Z" } }
        }
        "check" => rsx! { path { d: "m5 12 4 4L19 6" } },
        "x" => rsx! { path { d: "M6 6l12 12M18 6 6 18" } },
        "left" => rsx! { path { d: "m15 5-7 7 7 7" } },
        "right" => rsx! { path { d: "m9 5 7 7-7 7" } },
        "up" => rsx! { path { d: "m5 15 7-7 7 7" } },
        "down" => rsx! { path { d: "m5 9 7 7 7-7" } },
        "alert" => rsx! {
            path { d: "M12 3 2 20h20L12 3Z" }
            path { d: "M12 9v5m0 3h.01" }
        },
        "refresh" => rsx! { path { d: "M20 11a8 8 0 1 0-2.3 6.4M20 5v6h-6" } },
        "image" => rsx! {
            rect { x: "3", y: "4", width: "18", height: "16", rx: "2" }
            circle { cx: "8.5", cy: "9.5", r: "1.5" }
            path { d: "m4 17 5-5 4 4 3-3 4 4" }
        },
        "mic" => rsx! {
            rect { x: "9", y: "3", width: "6", height: "11", rx: "3" }
            path { d: "M5 11a7 7 0 0 0 14 0m-7 7v3m-3 0h6" }
        },
        "clock" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            path { d: "M12 7v5l3 2" }
        },
        "folder" => {
            rsx! { path { d: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" } }
        }
        "grid" => rsx! {
            rect { x: "3", y: "3", width: "7", height: "7", rx: "1" }
            rect { x: "14", y: "3", width: "7", height: "7", rx: "1" }
            rect { x: "3", y: "14", width: "7", height: "7", rx: "1" }
            rect { x: "14", y: "14", width: "7", height: "7", rx: "1" }
        },
        "sliders" => rsx! {
            path { d: "M4 7h10m4 0h2M4 17h2m4 0h10" }
            circle { cx: "16", cy: "7", r: "2" }
            circle { cx: "8", cy: "17", r: "2" }
        },
        "info" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            path { d: "M12 11v6m0-10h.01" }
        },
        "edit" => rsx! {
            path { d: "m4 16-.5 4.5L8 20l11-11-4-4L4 16Z" }
            path { d: "m13 7 4 4" }
        },
        "star" => {
            rsx! { path { d: "m12 3 2.7 5.8 6.3.8-4.6 4.4 1.2 6.2L12 17.2 6.4 20.2l1.2-6.2L3 9.6l6.3-.8L12 3Z" } }
        }
        "monitor" => rsx! {
            rect { x: "3", y: "4", width: "18", height: "13", rx: "2" }
            path { d: "M8 21h8m-4-4v4" }
        },
        "moon" => rsx! { path { d: "M20 14.5A8.5 8.5 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5Z" } },
        "sun" => rsx! {
            circle { cx: "12", cy: "12", r: "4" }
            path { d: "M12 2v2m0 16v2M2 12h2m16 0h2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M19.1 4.9l-1.4 1.4M6.3 17.7l-1.4 1.4" }
        },
        "file" => rsx! {
            path { d: "M6 3h8l4 4v14H6z" }
            path { d: "M14 3v5h4" }
        },
        "key" => rsx! {
            circle { cx: "8", cy: "15", r: "4" }
            path { d: "m11 12 8-8 2 2-2 2 1.5 1.5-2 2L17 8.5 15 10.5" }
        },
        "wave" => rsx! { path { d: "M3 12h2m2-4v8m3-11v14m3-10v6m3-8v10m3-7v4m2-3h1" } },
        "news" => rsx! {
            rect { x: "3", y: "5", width: "18", height: "14", rx: "2" }
            path { d: "M7 9h5m-5 4h5m-5 3h10m0-7v7" }
        },
        "shield" => rsx! {
            path { d: "M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6l-8-3Z" }
            path { d: "m9 12 2 2 4-4" }
        },
        "music" => rsx! {
            path { d: "M9 18V6l10-2v12" }
            circle { cx: "6", cy: "18", r: "3" }
            circle { cx: "16", cy: "16", r: "3" }
        },
        "eye" => rsx! {
            path { d: "M2 12s3.5-6 10-6 10 6 10 6-3.5 6-10 6-10-6-10-6Z" }
            circle { cx: "12", cy: "12", r: "2.5" }
        },
        "plug" => rsx! { path { d: "M9 3v5m6-5v5M6 8h12v3a6 6 0 0 1-12 0V8Zm6 9v4" } },
        _ => rsx! { circle { cx: "12", cy: "12", r: "9" } },
    };
    let style = format!("width:{size};height:{size}");
    let class = format!("icon {class}");
    rsx! {
        svg {
            class: "{class}",
            style: "{style}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.75",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            {shapes}
        }
    }
}
