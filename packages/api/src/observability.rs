//! Optional Sentry error reporting for server builds.
//!
//! Enabled only when a DSN is provided through `STORY_CREATOR_SENTRY_DSN` (or
//! the standard `SENTRY_DSN`). The returned guard must stay alive for the whole
//! process so queued events are flushed on shutdown.

/// Keeps the Sentry client (and its flush-on-drop guard) alive.
pub struct ObservabilityGuard {
    _guard: Option<sentry::ClientInitGuard>,
}

/// Initializes Sentry for the given service name, or returns a no-op guard when
/// no DSN is configured.
pub fn init(service: &str) -> ObservabilityGuard {
    let dsn = std::env::var("STORY_CREATOR_SENTRY_DSN")
        .ok()
        .or_else(|| std::env::var("SENTRY_DSN").ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let Some(dsn) = dsn else {
        return ObservabilityGuard { _guard: None };
    };
    let environment = std::env::var("STORY_CREATOR_ENVIRONMENT")
        .or_else(|_| std::env::var("SENTRY_ENVIRONMENT"))
        .unwrap_or_else(|_| {
            if cfg!(debug_assertions) {
                "development".to_string()
            } else {
                "production".to_string()
            }
        });
    let options = sentry::ClientOptions::new()
        .release(format!("story-creator@{}", env!("CARGO_PKG_VERSION")))
        .environment(environment)
        .attach_stacktrace(true)
        .send_default_pii(false);
    let guard = sentry::init((dsn, options));
    sentry::configure_scope(|scope| {
        scope.set_tag("service", service);
    });
    ObservabilityGuard {
        _guard: Some(guard),
    }
}
