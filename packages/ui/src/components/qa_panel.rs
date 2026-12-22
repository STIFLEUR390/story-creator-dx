use dioxus::prelude::*;

use api::models::RenderQaReport;

use crate::components::{Chip, Icon};

#[component]
pub fn QaPanel(
    #[props(default)] report: Option<RenderQaReport>,
    #[props(default)] loading: bool,
    #[props(default)] message: Option<String>,
) -> Element {
    if loading {
        return rsx! {
            div { class: "loading-box", "Validation du rendu en cours…" }
        };
    }
    let Some(report) = report else {
        return rsx! {
            div { class: "flex flex-col gap-3",
                p { class: "muted text-sm",
                    {message.unwrap_or_else(|| "Lancez un rendu puis validez-le pour obtenir le rapport QA réel.".to_string())}
                }
                ul { class: "qa-list",
                    li { class: "qa-item",
                        Icon { name: "shield", size: "16px".to_string() }
                        span { class: "qa-label", "Contrôles ffprobe, frames clés, plans noirs, images figées, silences" }
                        span { class: "qa-detail", "En attente de rendu" }
                    }
                }
            }
        };
    };
    let errors_count = report.errors.len();
    let warnings_count = report.warnings.len();
    let ok_checks = report.checks.iter().filter(|check| check.ok).count();
    let failed_checks = report.checks.len().saturating_sub(ok_checks);
    let probe = report.probe.clone();
    let faststart_label = if probe.faststart { "oui" } else { "non" };
    let duration_label = format_duration(&probe.duration_ms);

    rsx! {
        div { class: "flex flex-col gap-3",
            div { class: "qa-summary",
                Chip { tone: if report.ok { "ok".to_string() } else { "danger".to_string() },
                    if report.ok { "QA validé" } else { "QA en échec" }
                }
                Chip { tone: if failed_checks > 0 { "danger".to_string() } else { "neutral".to_string() },
                    "{failed_checks} contrôle(s) en échec"
                }
                Chip { tone: if warnings_count > 0 { "warn".to_string() } else { "neutral".to_string() },
                    "{warnings_count} avertissement(s)"
                }
                if errors_count > 0 {
                    Chip { tone: "danger".to_string(), "{errors_count} erreur(s)" }
                }
            }
            div { class: "panel-flat text-xs",
                div { class: "flex flex-wrap gap-3",
                    span { "Durée : {duration_label}" }
                    span { "{probe.width}×{probe.height}" }
                    span { "{probe.fps:.2} fps" }
                    span { "Débit : {probe.bitrate_kbps} kb/s" }
                    span { "Faststart : {faststart_label}" }
                }
                div { class: "flex flex-wrap gap-3 mt-1 muted",
                    if let Some(codec) = probe.video_codec.clone() {
                        span { "Vidéo : {codec}" }
                    }
                    if let Some(codec) = probe.audio_codec.clone() {
                        span { "Audio : {codec}" }
                    }
                }
            }
            ul { class: "qa-list",
                for check in report.checks.iter() {
                    {
                        let check_icon: &'static str = if check.ok { "check" } else { "alert" };
                        rsx! {
                    li { key: "{check.name}", class: "qa-item",
                        span { class: if check.ok { "text-ok" } else { "text-danger" },
                            Icon { name: check_icon, size: "16px".to_string() }
                        }
                        span { class: "qa-label", "{check.name}" }
                        span { class: "qa-detail", "{check.message}" }
                    }
                        }
                    }
                }
            }
            if !report.errors.is_empty() {
                div { class: "error-banner",
                    for error in report.errors.iter() {
                        p { "{error}" }
                    }
                }
            }
            if !report.warnings.is_empty() {
                ul { class: "qa-list",
                    for warning in report.warnings.iter() {
                        li { class: "qa-item",
                            span { class: "text-warn", Icon { name: "alert", size: "16px".to_string() } }
                            span { class: "qa-label", "{warning}" }
                        }
                    }
                }
            }
            if !report.frames.is_empty() {
                p { class: "muted text-xs", "{report.frames.len()} frames clés analysées." }
            }
        }
    }
}

fn format_duration(ms: &i64) -> String {
    crate::utils::format_duration(*ms)
}
