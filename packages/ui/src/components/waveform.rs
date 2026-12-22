use dioxus::prelude::*;

use crate::components::{Button, Icon};
use crate::utils::local_hash;

#[component]
pub fn Waveform(
    #[props(default)] url: Option<String>,
    #[props(default)] duration_ms: i64,
    #[props(default)] seed: String,
    #[props(default)] busy: bool,
    #[props(default)] on_regenerate: Option<EventHandler<()>>,
) -> Element {
    let hash = local_hash(&seed);
    let bars: Vec<u32> = (0..34u32)
        .map(|i| {
            let v = 20 + ((hash >> (i % 16)) & 15) * 5 + ((i * 7 + hash) % 18);
            v.min(100)
        })
        .collect();
    let duration = format!("{:.1} s", duration_ms as f64 / 1000.0);
    rsx! {
        div { class: "waveform",
            if let Some(url) = url {
                span { style: "color: var(--accent);", Icon { name: "wave", size: "16px".to_string() } }
                div { class: "waveform-bars", aria_hidden: "true",
                    for (index, height) in bars.iter().enumerate() {
                        span { key: "{index}", class: "wave-bar wave-bar-active", style: "height: {height}%;" }
                    }
                }
                span { class: "muted text-xs", "{duration}" }
                audio { controls: true, preload: "none", src: "{url}", style: "max-width: 220px;" }
            } else {
                span { class: "muted", Icon { name: "mic", size: "16px".to_string() } }
                div { class: "waveform-bars", aria_hidden: "true",
                    for (index, height) in bars.iter().enumerate() {
                        span { key: "{index}", class: "wave-bar", style: "height: {height}%;" }
                    }
                }
                span { class: "muted text-xs", "Audio à générer" }
            }
            if let Some(handler) = on_regenerate {
                Button {
                    small: true,
                    variant: "ghost".to_string(),
                    icon: Some("refresh".to_string()),
                    loading: busy,
                    aria_label: Some("Régénérer la voix".to_string()),
                    onclick: move |_| handler.call(()),
                }
            }
        }
    }
}
