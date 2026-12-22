//! Formatting, filesystem-free download helpers and small utilities.

#[cfg(not(feature = "server"))]
use dioxus::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

/// Format a byte count in human readable form.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["o", "Ko", "Mo", "Go"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Format a duration in milliseconds as m:ss.
pub fn format_duration(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Show the date part of an RFC 3339 timestamp without pulling a date library.
pub fn format_date(value: &str) -> String {
    let date = value.get(..10).unwrap_or(value);
    date.to_string()
}

pub fn slugify(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for c in value.chars() {
        let base = c.to_lowercase().next().unwrap_or(c);
        let folded = match base {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' | 'ì' => 'i',
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ÿ' => 'y',
            'ñ' => 'n',
            'œ' => 'o',
            other => other,
        };
        if folded.is_ascii_alphanumeric() {
            out.push(folded.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "projet".to_string()
    } else {
        out
    }
}

pub fn truncate(value: &str, max: usize) -> String {
    value.chars().take(max).collect()
}

/// Download a generated blob from the browser (web and desktop webview).
pub fn download_text(filename: &str, content: &str, mime: &str) {
    #[cfg(not(feature = "server"))]
    {
        let filename = serde_json::to_string(filename).unwrap_or_else(|_| "\"export\"".to_string());
        let content = serde_json::to_string(content).unwrap_or_else(|_| "\"\"".to_string());
        let mime = serde_json::to_string(mime).unwrap_or_else(|_| "\"text/plain\"".to_string());
        let script = format!(
            r#"
            (function() {{
                const blob = new Blob([{content}], {{ type: {mime} }});
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = {filename};
                document.body.appendChild(a);
                a.click();
                a.remove();
                setTimeout(() => URL.revokeObjectURL(url), 1200);
            }})();
            "#
        );
        document::eval(&script);
    }
    #[cfg(feature = "server")]
    {
        let _ = (filename, content, mime);
    }
}

async fn pick_text_file_browser() -> Option<String> {
    #[cfg(not(feature = "server"))]
    {
        let mut eval = document::eval(
            r#"
            (function() {
                const input = document.createElement('input');
                input.type = 'file';
                input.accept = '.txt,.md,.json,text/plain,text/markdown';
                input.oncancel = () => dioxus.send(null);
                input.onchange = async () => {
                    const file = input.files && input.files[0];
                    if (!file) { dioxus.send(null); return; }
                    try { dioxus.send(await file.text()); }
                    catch (_) { dioxus.send(null); }
                };
                input.click();
            })();
            "#,
        );
        eval.recv::<Option<String>>().await.ok().flatten()
    }
    #[cfg(feature = "server")]
    {
        None
    }
}

/// Let the user pick a local text file (native `rfd` dialog on desktop, file
/// input in the browser on web).
pub async fn pick_text_file() -> Option<String> {
    match crate::api_client::dialog_pick_text_file().await {
        Ok(Some(selection)) => Some(selection.content),
        Ok(None) => None,
        Err(error) if error.code == "DESKTOP_ONLY" => pick_text_file_browser().await,
        Err(_) => None,
    }
}

/// Pick a pronunciation lexicon JSON file with the desktop filter when available.
pub async fn pick_lexicon_file() -> Result<Option<String>, String> {
    match crate::api_client::dialog_pick_lexicon_file().await {
        Ok(Some(selection)) => Ok(Some(selection.content)),
        Ok(None) => Ok(None),
        Err(error) if error.code == "DESKTOP_ONLY" => Ok(pick_text_file_browser().await),
        Err(error) => Err(error.message),
    }
}

/// Open an external URL natively on desktop, or in a new browser tab on web.
pub async fn open_external_url(url: &str) -> Result<(), String> {
    match crate::api_client::open_external_url(url.to_string()).await {
        Ok(()) => Ok(()),
        Err(error) if error.code == "DESKTOP_ONLY" => {
            #[cfg(not(feature = "server"))]
            {
                let url = serde_json::to_string(url).unwrap_or_else(|_| "\"\"".to_string());
                document::eval(&format!("window.open({url}, '_blank', 'noopener');"));
                Ok(())
            }
            #[cfg(feature = "server")]
            {
                Err(error.message)
            }
        }
        Err(error) => Err(error.message),
    }
}

/// Send a desktop notification through the native backend, or fall back to the
/// browser Notification API on the web.
pub async fn send_notification(title: &str, body: &str) -> Result<(), String> {
    match crate::api_client::notification_request_permission().await {
        Ok(permission) if permission == "granted" => {
            match crate::api_client::notification_send(title.to_string(), body.to_string()).await {
                Ok(()) => Ok(()),
                Err(error) if error.code == "DESKTOP_ONLY" => {
                    browser_notify(title, body);
                    Ok(())
                }
                Err(error) => Err(error.message),
            }
        }
        Ok(_) => Err("Notifications refusées par le système".to_string()),
        Err(error) if error.code == "DESKTOP_ONLY" => {
            browser_notify(title, body);
            Ok(())
        }
        Err(error) => Err(error.message),
    }
}

pub fn browser_notify(title: &str, body: &str) {
    #[cfg(not(feature = "server"))]
    {
        let title =
            serde_json::to_string(title).unwrap_or_else(|_| "\"Story Creator\"".to_string());
        let body = serde_json::to_string(body).unwrap_or_else(|_| "\"\"".to_string());
        let script = format!(
            r#"
            (async function() {{
                if (!('Notification' in window)) return;
                try {{
                    if (Notification.permission === 'default') {{
                        await Notification.requestPermission();
                    }}
                    if (Notification.permission === 'granted') {{
                        new Notification({title}, {{ body: {body} }});
                    }}
                }} catch (_) {{}}
            }})();
            "#
        );
        document::eval(&script);
    }
    #[cfg(feature = "server")]
    {
        let _ = (title, body);
    }
}

/// Let the user pick a local image and return a data URL.
pub async fn pick_image_data_url() -> Option<String> {
    #[cfg(not(feature = "server"))]
    {
        let mut eval = document::eval(
            r#"
            (function() {
                const input = document.createElement('input');
                input.type = 'file';
                input.accept = 'image/*';
                input.onchange = () => {
                    const file = input.files && input.files[0];
                    if (!file) { dioxus.send(null); return; }
                    const reader = new FileReader();
                    reader.onload = () => dioxus.send(typeof reader.result === 'string' ? reader.result : null);
                    reader.onerror = () => dioxus.send(null);
                    reader.readAsDataURL(file);
                };
                input.click();
            })();
            "#,
        );
        eval.recv::<Option<String>>().await.ok().flatten()
    }
    #[cfg(feature = "server")]
    {
        None
    }
}

/// Let the user pick a file in the browser and return its name and content
/// encoded as base64 (web fallback when native dialogs are unavailable).
pub async fn pick_file_base64(accept: &str) -> Option<(String, String)> {
    #[cfg(not(feature = "server"))]
    {
        let accept = serde_json::to_string(accept).unwrap_or_else(|_| "\"\"".to_string());
        let mut eval = document::eval(&format!(
            r#"
            (function() {{
                const input = document.createElement('input');
                input.type = 'file';
                input.accept = {accept};
                input.oncancel = () => dioxus.send(null);
                input.onchange = () => {{
                    const file = input.files && input.files[0];
                    if (!file) {{ dioxus.send(null); return; }}
                    const reader = new FileReader();
                    reader.onload = () => {{
                        const result = typeof reader.result === 'string' ? reader.result : '';
                        const comma = result.indexOf(',');
                        dioxus.send(comma >= 0 ? [file.name, result.slice(comma + 1)] : null);
                    }};
                    reader.onerror = () => dioxus.send(null);
                    reader.readAsDataURL(file);
                }};
                input.click();
            }})();
            "#
        ));
        eval.recv::<Option<(String, String)>>().await.ok().flatten()
    }
    #[cfg(feature = "server")]
    {
        let _ = accept;
        None
    }
}

/// Browser fallback for native file dialogs: pick a file, send it to the
/// backend staging directory and return the staged server path.
pub async fn stage_browser_file(accept: &str) -> Result<Option<String>, String> {
    let Some((name, data)) = pick_file_base64(accept).await else {
        return Ok(None);
    };
    match crate::api_client::upload_stage_file(name, data).await {
        Ok(upload) => Ok(Some(upload.path)),
        Err(error) => Err(error.message),
    }
}

/// Remove a staged upload once the import consumed it (best effort).
pub async fn discard_staged_file(path: String) {
    let _ = crate::api_client::upload_discard_file(path).await;
}

/// Download base64 bytes from the browser (web export fallback).
pub fn download_base64(filename: &str, data_base64: &str, mime: &str) {
    #[cfg(not(feature = "server"))]
    {
        let filename = serde_json::to_string(filename).unwrap_or_else(|_| "\"export\"".to_string());
        let data = serde_json::to_string(data_base64).unwrap_or_else(|_| "\"\"".to_string());
        let mime = serde_json::to_string(mime)
            .unwrap_or_else(|_| "\"application/octet-stream\"".to_string());
        let script = format!(
            r#"
            (function() {{
                const binary = atob({data});
                const bytes = new Uint8Array(binary.length);
                for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
                const blob = new Blob([bytes], {{ type: {mime} }});
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = {filename};
                document.body.appendChild(a);
                a.click();
                a.remove();
                setTimeout(() => URL.revokeObjectURL(url), 1200);
            }})();
            "#
        );
        document::eval(&script);
    }
    #[cfg(feature = "server")]
    {
        let _ = (filename, data_base64, mime);
    }
}

pub async fn sleep_ms(ms: u64) {
    #[cfg(not(feature = "server"))]
    {
        let mut eval = document::eval(&format!(
            "await new Promise((resolve) => setTimeout(resolve, {ms})); dioxus.send(true);"
        ));
        let _ = eval.recv::<bool>().await;
    }
    #[cfg(feature = "server")]
    {
        let _ = ms;
    }
}

pub fn apply_theme(theme: &str) {
    #[cfg(not(feature = "server"))]
    {
        let theme = serde_json::to_string(theme).unwrap_or_else(|_| "\"system\"".to_string());
        document::eval(&format!(
            r#"
            (function() {{
                const requested = {theme};
                const media = window.matchMedia ? window.matchMedia('(prefers-color-scheme: light)') : null;
                const resolve = () => requested === 'system'
                    ? (media && media.matches ? 'light' : 'dark')
                    : requested;
                const apply = () => {{
                    const resolved = resolve();
                    document.documentElement.dataset.theme = resolved;
                    document.documentElement.style.colorScheme = resolved;
                }};
                apply();
                if (window.__storyThemeCleanup) window.__storyThemeCleanup();
                if (requested === 'system' && media) {{
                    const listener = () => apply();
                    const add = media.addEventListener
                        ? () => media.addEventListener('change', listener)
                        : () => media.addListener(listener);
                    const remove = media.removeEventListener
                        ? () => media.removeEventListener('change', listener)
                        : () => media.removeListener(listener);
                    add();
                    window.__storyThemeCleanup = remove;
                }} else {{
                    window.__storyThemeCleanup = null;
                }}
            }})();
            "#
        ));
    }
    #[cfg(feature = "server")]
    {
        let _ = theme;
    }
}

pub fn apply_motion(enabled: bool) {
    #[cfg(not(feature = "server"))]
    {
        let value = if enabled { "on" } else { "off" };
        document::eval(&format!(
            "document.documentElement.dataset.motion = '{value}';"
        ));
    }
    #[cfg(feature = "server")]
    {
        let _ = enabled;
    }
}

pub fn local_hash(input: &str) -> u32 {
    let mut hash: u32 = 2166136261;
    for byte in input.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16777619);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_durations_and_bytes() {
        assert_eq!(format_duration(0), "0:00");
        assert_eq!(format_duration(65_000), "1:05");
        assert_eq!(format_bytes(512), "512 o");
        assert_eq!(format_bytes(1536), "1.5 Ko");
        assert_eq!(
            slugify("Le Corbeau et le Renard"),
            "le-corbeau-et-le-renard"
        );
        assert_eq!(slugify("Été !"), "ete");
    }
}
