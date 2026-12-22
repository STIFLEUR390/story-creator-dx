use dioxus::prelude::*;

use crate::components::Button;
use crate::utils::{format_duration, sleep_ms};

#[derive(Clone, PartialEq, Debug)]
pub struct PreviewPlan {
    pub scene_id: String,
    pub image_url: String,
    pub duration_sec: f64,
    pub text: String,
    pub label: String,
}

#[component]
pub fn SubtitleOverlay(
    text: String,
    #[props(default = "base".to_string())] template: String,
) -> Element {
    if text.is_empty() {
        return rsx! {};
    }
    match template.as_str() {
        "highlight" | "surlignage" => rsx! {
            div { class: "subtitle-overlay",
                span { class: "subtitle-highlight", "{text}" }
            }
        },
        "kinetic" | "kinetique" => rsx! {
            div { class: "subtitle-overlay subtitle-kinetic",
                for (index, word) in text.split(' ').enumerate() {
                    span {
                        key: "{index}-{word}",
                        class: "subtitle-word animate-in",
                        "{word}"
                    }
                }
            }
        },
        _ => rsx! {
            div { class: "subtitle-overlay", "{text}" }
        },
    }
}

#[component]
pub fn VideoPreview916(
    plans: Vec<PreviewPlan>,
    #[props(default = "base".to_string())] template: String,
    #[props(default)] show_safe_zone: bool,
) -> Element {
    let mut playing = use_signal(|| false);
    let mut index = use_signal(|| 0usize);
    let mut generation = use_signal(|| 0u64);

    let count = plans.len();
    let safe_index = if count == 0 { 0 } else { index() % count };
    let current = plans.get(safe_index).cloned();
    let total_ms: i64 = plans
        .iter()
        .map(|plan| ((plan.duration_sec * 1000.0).clamp(1200.0, 6000.0)) as i64)
        .sum();
    let before_ms: i64 = plans
        .iter()
        .take(safe_index)
        .map(|plan| ((plan.duration_sec * 1000.0).clamp(1200.0, 6000.0)) as i64)
        .sum();

    let plans_for_effect = plans.clone();
    use_effect(move || {
        let is_playing = playing();
        let current_gen = *generation.peek() + 1;
        generation.set(current_gen);
        if !is_playing || plans_for_effect.is_empty() {
            return;
        }
        let delay =
            ((plans_for_effect[safe_index].duration_sec * 1000.0).clamp(1200.0, 6000.0)) as u64;
        spawn(async move {
            sleep_ms(delay).await;
            if playing() && *generation.peek() == current_gen {
                let next = if count == 0 {
                    0
                } else {
                    (safe_index + 1) % count
                };
                index.set(next);
            }
        });
    });

    let prev = move |_| {
        if count > 0 {
            index.set((safe_index + count - 1) % count);
        }
    };
    let next = move |_| {
        if count > 0 {
            index.set((safe_index + 1) % count);
        }
    };

    let image_class = if playing() {
        "preview-image preview-image-playing"
    } else {
        "preview-image"
    };
    let playing_now = playing();
    let duration_label = format!(
        "{} / {}",
        format_duration(before_ms),
        format_duration(total_ms)
    );
    let counter = if count == 0 {
        "00 / 00".to_string()
    } else {
        format!("{:02} / {:02}", safe_index + 1, count)
    };
    let current_text = current
        .as_ref()
        .map(|plan| plan.text.clone())
        .unwrap_or_default();
    let current_image = current
        .as_ref()
        .map(|plan| plan.image_url.clone())
        .unwrap_or_default();
    let current_label = current
        .as_ref()
        .map(|plan| plan.label.clone())
        .unwrap_or_default();
    let stage_label = if count == 0 {
        "Aperçu vidéo 9:16, aucun plan".to_string()
    } else {
        format!("Aperçu vidéo 9:16, plan {} sur {}", safe_index + 1, count)
    };

    rsx! {
        div { class: "preview-wrap",
            div {
                class: "preview-stage",
                role: "img",
                aria_label: "{stage_label}",
                tabindex: "0",
                onkeydown: move |event| match event.key() {
                    Key::ArrowRight => {
                        if count > 0 {
                            index.set((safe_index + 1) % count);
                        }
                    }
                    Key::ArrowLeft => {
                        if count > 0 {
                            index.set((safe_index + count - 1) % count);
                        }
                    }
                    Key::Enter => playing.toggle(),
                    Key::Character(ref ch) if ch == " " => playing.toggle(),
                    _ => {}
                },
                if current_image.is_empty() {
                    div { class: "preview-empty",
                        if count == 0 { "Aucun plan disponible" } else { "Image du plan manquante" }
                    }
                } else {
                    img {
                        key: "{safe_index}-{current_label}",
                        class: "{image_class}",
                        src: "{current_image}",
                        alt: "Plan {safe_index + 1}",
                        style: "animation-duration: {current_duration_sec(&plans, safe_index)}s;",
                    }
                }
                if show_safe_zone {
                    div { class: "safe-zone", aria_hidden: "true" }
                }
                SubtitleOverlay { text: current_text, template: template }
                div { class: "preview-counter", "{counter}" }
            }
            div { class: "preview-controls",
                Button {
                    variant: "primary".to_string(),
                    small: true,
                    icon: Some(if playing_now { "pause".to_string() } else { "play".to_string() }),
                    disabled: count == 0,
                    onclick: move |_| playing.toggle(),
                    if playing_now { "Pause" } else { "Lecture" }
                }
                Button { small: true, icon: Some("left".to_string()), aria_label: Some("Plan précédent".to_string()), disabled: count == 0, onclick: prev }
                Button { small: true, icon: Some("right".to_string()), aria_label: Some("Plan suivant".to_string()), disabled: count == 0, onclick: next }
                span { class: "muted text-xs ml-auto", "{duration_label}" }
            }
        }
    }
}

fn current_duration_sec(plans: &[PreviewPlan], index: usize) -> String {
    let duration = plans
        .get(index)
        .map(|plan| plan.duration_sec.clamp(1.2, 6.0))
        .unwrap_or(3.6);
    format!("{duration:.2}")
}
