use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use dioxus::prelude::*;

use api::models::{Job, JobStatus};

use crate::api_client;
use crate::components::{Button, Chip, Icon, ProgressBar};
use crate::state::{notify, AppUi, ToastKind};
#[cfg(not(feature = "server"))]
use crate::utils::sleep_ms;

fn first_terminal_notification(job_id: &str) -> bool {
    static NOTIFIED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let set = NOTIFIED.get_or_init(|| Mutex::new(HashSet::new()));
    set.lock()
        .map(|mut set| set.insert(job_id.to_string()))
        .unwrap_or(true)
}

#[component]
pub fn JobQueue(
    #[props(default)] project_id: Option<String>,
    #[props(default)] compact: bool,
) -> Element {
    let ui = use_context::<AppUi>();
    let mut tick = use_signal(|| 0u64);
    let mut seen_statuses = use_signal(HashMap::<String, JobStatus>::new);
    let mut seen_initialized = use_signal(|| false);

    let jobs = use_resource(move || {
        let _ = tick();
        let project_id = project_id.clone();
        async move { api_client::jobs_list(project_id).await }
    });

    // Coopérative polling while the queue is mounted (client side only).
    use_future(move || async move {
        #[cfg(not(feature = "server"))]
        {
            let mut tick = tick;
            loop {
                sleep_ms(1500).await;
                tick.set(tick() + 1);
            }
        }
        #[cfg(feature = "server")]
        {
            let _ = &mut tick;
        }
    });

    use_effect(move || {
        let snapshot = jobs.read().clone();
        let Some(Ok(list)) = snapshot else {
            return;
        };
        let initialized = *seen_initialized.peek();
        let previous = seen_statuses.peek().clone();
        let notifications_enabled = ui.notifications_enabled();
        let mut next = previous.clone();
        for job in &list {
            let prior = previous.get(&job.id).copied();
            next.insert(job.id.clone(), job.status);
            if initialized
                && notifications_enabled
                && prior != Some(job.status)
                && matches!(job.status, JobStatus::Done | JobStatus::Error)
            {
                let (title, body) = if job.status == JobStatus::Done {
                    (
                        "Rendu terminé",
                        format!("Le job « {} » est terminé.", job.kind),
                    )
                } else {
                    (
                        "Échec du rendu",
                        job.error
                            .clone()
                            .unwrap_or_else(|| format!("Le job « {} » a échoué.", job.kind)),
                    )
                };
                if first_terminal_notification(&job.id) {
                    spawn(async move {
                        let _ = crate::utils::send_notification(title, &body).await;
                    });
                }
            }
        }
        if next != previous {
            seen_statuses.set(next);
        }
        if !initialized {
            seen_initialized.set(true);
        }
    });

    let snapshot = jobs.read().clone();
    let list: Vec<Job> = match snapshot {
        None => {
            return rsx! {
                div { class: "loading-box", "Chargement de la file de jobs…" }
            };
        }
        Some(Err(error)) => {
            return rsx! {
                p { class: "error-text", "Impossible de charger les jobs : {error.message}" }
            };
        }
        Some(Ok(list)) => list,
    };

    if list.is_empty() {
        return rsx! {
            p { class: "muted text-sm", "Aucun job pour le moment. Lancez une génération pour voir la file." }
        };
    }

    rsx! {
        div { class: "flex flex-col gap-3",
            div { class: "flex items-center justify-between gap-2",
                span { class: "muted text-xs", "{list.len()} job(s)" }
                Button {
                    variant: "ghost".to_string(),
                    small: true,
                    icon: Some("refresh".to_string()),
                    onclick: move |_| tick.set(tick() + 1),
                    "Actualiser"
                }
            }
            ul { class: "job-list",
                for job in list.iter() {
                    {
                        let job_id = job.id.clone();
                        let retry_id = job.id.clone();
                        let cancel_id = job.id.clone();
                        let status = job.status;
                        let (tone, label) = match status {
                            JobStatus::Queued => ("neutral", "En attente"),
                            JobStatus::Running => ("accent", "En cours"),
                            JobStatus::Done => ("ok", "Terminé"),
                            JobStatus::Error => ("danger", "Échec"),
                            JobStatus::Cancelled => ("warn", "Annulé"),
                        };
                        let icon = match job.kind.as_str() {
                            "image" | "images" => "image",
                            "voice" => "mic",
                            "render" => "film",
                            "soundtrack" => "music",
                            _ => "sparkles",
                        };
                        let progress = job.progress.clamp(0.0, 100.0);
                        let show_logs = !compact;
                        rsx! {
                            li { key: "{job.id}", class: "job-card",
                                div { class: "job-head",
                                    div { class: "job-title",
                                        span { style: "color: var(--accent);", Icon { name: icon, size: "16px".to_string() } }
                                        span { class: "truncate text-sm font-semibold", "{job.kind}" }
                                        Chip { tone: tone.to_string(), "{label}" }
                                    }
                                    div { class: "flex items-center gap-1",
                                        if status == JobStatus::Running {
                                            Button {
                                                variant: "danger".to_string(),
                                                small: true,
                                                icon: Some("stop".to_string()),
                                                onclick: move |_| {
                                                    let id = cancel_id.clone();
                                                    let mut tick_for_cancel = tick;
                                                    spawn(async move {
                                                        match api_client::job_cancel(id).await {
                                                            Ok(_) => {
                                                                notify(ui, ToastKind::Info, "Job annulé");
                                                                tick_for_cancel.set(tick_for_cancel() + 1);
                                                            }
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                                "Annuler"
                                            }
                                        }
                                        if matches!(status, JobStatus::Error | JobStatus::Cancelled) {
                                            Button {
                                                small: true,
                                                icon: Some("refresh".to_string()),
                                                onclick: move |_| {
                                                    let id = retry_id.clone();
                                                    let mut tick_for_retry = tick;
                                                    spawn(async move {
                                                        match api_client::job_retry(id).await {
                                                            Ok(_) => {
                                                                notify(ui, ToastKind::Info, "Job relancé");
                                                                tick_for_retry.set(tick_for_retry() + 1);
                                                            }
                                                            Err(error) => notify(ui, ToastKind::Error, error.message),
                                                        }
                                                    });
                                                },
                                                "Reprendre"
                                            }
                                        }
                                    }
                                }
                                div { class: "mt-2",
                                    ProgressBar { value: progress, label: format!("Progression {}", job.kind) }
                                }
                                div { class: "job-meta",
                                    span { "{progress:.0}%" }
                                    span { "Créé le {crate::utils::format_date(&job.created_at)}" }
                                }
                                if let Some(error) = job.error.clone() {
                                    p { class: "error-text", "{error}" }
                                }
                                if show_logs {
                                    JobLogs { job_id: job_id }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn JobLogs(job_id: String) -> Element {
    let logs = use_resource(move || {
        let id = job_id.clone();
        async move { api_client::job_logs(id).await }
    });
    let snapshot = logs.read().clone();
    let entries = match snapshot {
        Some(Ok(logs)) => logs,
        Some(Err(error)) => {
            return rsx! { p { class: "error-text", "Logs indisponibles : {error.message}" } };
        }
        None => return rsx! {},
    };
    if entries.is_empty() {
        return rsx! {};
    }
    let text = entries
        .iter()
        .map(|log| {
            let level = log.level.to_uppercase();
            let time = log.created_at.get(11..19).unwrap_or("");
            format!(
                "[{time}] {level} {}",
                crate::redaction::redact(&log.message, &[])
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    rsx! {
        details { class: "mt-2",
            summary { class: "muted text-xs", style: "cursor: pointer;", "Logs ({entries.len()})" }
            pre { class: "job-log", "{text}" }
        }
    }
}
