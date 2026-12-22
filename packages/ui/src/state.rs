//! Shared reactive UI state (context) and preference persistence.

use dioxus::prelude::*;

use crate::api_client;
use crate::redaction::redact;
use crate::utils::{next_id, sleep_ms};

pub const KEY_THEME: &str = "ui_theme";
pub const KEY_LANG: &str = "ui_lang";
pub const KEY_ANIMATIONS: &str = "ui_animations_enabled";
pub const KEY_NOTIFICATIONS: &str = "ui_notifications_enabled";
pub const KEY_PROJECT: &str = "ui_current_project_id";
pub const KEY_EPISODE: &str = "ui_current_episode_id";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub message: String,
}

#[derive(Clone, Copy)]
pub struct AppUi {
    pub theme: Signal<String>,
    pub lang: Signal<String>,
    pub animations_enabled: Signal<bool>,
    pub notifications_enabled: Signal<bool>,
    pub current_project_id: Signal<Option<String>>,
    pub current_episode_id: Signal<Option<String>>,
    pub toasts: Signal<Vec<Toast>>,
}

impl AppUi {
    pub fn theme(&self) -> String {
        self.theme.read().clone()
    }
    pub fn lang(&self) -> String {
        self.lang.read().clone()
    }
    pub fn animations_enabled(&self) -> bool {
        *self.animations_enabled.read()
    }
    pub fn notifications_enabled(&self) -> bool {
        *self.notifications_enabled.read()
    }
    pub fn current_project_id(&self) -> Option<String> {
        self.current_project_id.read().clone()
    }
    pub fn current_episode_id(&self) -> Option<String> {
        self.current_episode_id.read().clone()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct LoadedPrefs {
    pub theme: String,
    pub lang: String,
    pub animations_enabled: bool,
    pub notifications_enabled: bool,
    pub current_project_id: Option<String>,
    pub current_episode_id: Option<String>,
}

impl Default for LoadedPrefs {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            lang: "fr".to_string(),
            animations_enabled: true,
            notifications_enabled: false,
            current_project_id: None,
            current_episode_id: None,
        }
    }
}

/// Hydrate preferences from the SQLite settings table.
pub async fn load_prefs() -> LoadedPrefs {
    let mut prefs = LoadedPrefs::default();
    if let Ok(Some(value)) = api_client::settings_get(KEY_THEME.to_string()).await {
        if matches!(value.as_str(), "dark" | "light" | "system") {
            prefs.theme = value;
        }
    }
    if let Ok(Some(value)) = api_client::settings_get(KEY_LANG.to_string()).await {
        if matches!(value.as_str(), "fr" | "en") {
            prefs.lang = value;
        }
    }
    if let Ok(Some(value)) = api_client::settings_get(KEY_ANIMATIONS.to_string()).await {
        prefs.animations_enabled = value != "false";
    }
    if let Ok(Some(value)) = api_client::settings_get(KEY_NOTIFICATIONS.to_string()).await {
        prefs.notifications_enabled = value == "true";
    }
    if let Ok(Some(value)) = api_client::settings_get(KEY_PROJECT.to_string()).await {
        if !value.trim().is_empty() {
            prefs.current_project_id = Some(value);
        }
    }
    if let Ok(Some(value)) = api_client::settings_get(KEY_EPISODE.to_string()).await {
        if !value.trim().is_empty() {
            prefs.current_episode_id = Some(value);
        }
    }
    prefs
}

pub fn save_setting(key: &'static str, value: String) {
    spawn(async move {
        let _ = api_client::settings_set(key.to_string(), value).await;
    });
}

pub fn notify(mut ui: AppUi, kind: ToastKind, message: impl Into<String>) {
    let message = redact(&message.into(), &[]);
    crate::debug::record_event("toast", &message);
    let toast = Toast {
        id: next_id(),
        kind,
        message,
    };
    ui.toasts.write().push(toast.clone());
    spawn(async move {
        sleep_ms(4200).await;
        ui.toasts.write().retain(|t| t.id != toast.id);
    });
}

pub fn dismiss_toast(mut ui: AppUi, id: u64) {
    ui.toasts.write().retain(|t| t.id != id);
}

pub fn set_current_project(mut ui: AppUi, project_id: Option<String>) {
    ui.current_project_id.set(project_id.clone());
    ui.current_episode_id.set(None);
    save_setting(KEY_PROJECT, project_id.clone().unwrap_or_default());
    save_setting(KEY_EPISODE, String::new());
}

pub fn set_current_episode(mut ui: AppUi, episode_id: Option<String>) {
    ui.current_episode_id.set(episode_id.clone());
    save_setting(KEY_EPISODE, episode_id.unwrap_or_default());
}

pub fn set_theme(mut ui: AppUi, theme: String) {
    crate::debug::record_event("theme", &theme);
    ui.theme.set(theme.clone());
    save_setting(KEY_THEME, theme);
}

pub fn set_lang(mut ui: AppUi, lang: String) {
    ui.lang.set(lang.clone());
    save_setting(KEY_LANG, lang);
}

pub fn set_animations_enabled(mut ui: AppUi, enabled: bool) {
    ui.animations_enabled.set(enabled);
    save_setting(KEY_ANIMATIONS, enabled.to_string());
}

pub fn set_notifications_enabled(mut ui: AppUi, enabled: bool) {
    ui.notifications_enabled.set(enabled);
    save_setting(KEY_NOTIFICATIONS, enabled.to_string());
}
