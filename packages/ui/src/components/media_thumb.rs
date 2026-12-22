use dioxus::prelude::*;

use crate::api_client;
use crate::components::Icon;

#[component]
pub fn MediaThumb(
    asset_id: String,
    #[props(default = String::new())] class: String,
    #[props(default)] alt: String,
) -> Element {
    let preview = use_resource(move || {
        let id = asset_id.clone();
        async move { api_client::media_preview(id).await }
    });
    let snapshot = preview.read().clone();
    match snapshot {
        Some(Ok(preview)) => rsx! {
            img { class: "{class}", src: "{preview.data_url}", alt: "{alt}", loading: "lazy" }
        },
        Some(Err(_)) => rsx! {
            div { class: "storyboard-thumb-empty", "Aperçu indisponible" }
        },
        None => rsx! {
            div { class: "storyboard-thumb-empty",
                Icon { name: "image", size: "18px".to_string() }
            }
        },
    }
}
