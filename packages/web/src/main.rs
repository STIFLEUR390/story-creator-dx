//! Web entry point: wasm client (`web` feature) and Axum server (`server`
//! feature) serving the SSR app, static assets and server functions.

#[cfg(not(feature = "server"))]
fn main() {
    dioxus::launch(ui::App);
}

/// A state-changing request is accepted when the browser's `Origin` authority
/// matches the request `Host`. Requests without `Origin` (curl, non-browser
/// clients) are allowed; `Origin: null` is rejected.
#[cfg(feature = "server")]
fn origin_allowed(origin: Option<&str>, host: Option<&str>) -> bool {
    let Some(origin) = origin else {
        return true;
    };
    let Some(host) = host else {
        return false;
    };
    origin
        .split_once("://")
        .map(|(_, authority)| authority.trim_end_matches('/') == host)
        .unwrap_or(false)
}

#[cfg(feature = "server")]
#[tokio::main]
async fn main() {
    use axum::http::{header, HeaderName, HeaderValue, Method};
    use axum::response::IntoResponse;
    use dioxus::prelude::{DioxusRouterExt, ServeConfig};
    use tower_http::set_header::SetResponseHeaderLayer;

    // `unsafe-inline` is required by the SSR hydration scripts Dioxus injects
    // inline; `unsafe-eval` by the wasm interpreter. Everything else is
    // same-origin only.
    const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval' 'unsafe-eval'; \
        style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; \
        connect-src 'self'; worker-src 'self' blob:; font-src 'self' data:; object-src 'none'; \
        base-uri 'self'; form-action 'self'; frame-ancestors 'none'";
    // 64 MiB of base64 payload plus JSON envelope for web imports.
    const MAX_BODY_BYTES: usize = 96 * 1024 * 1024;

    fn header_layer(
        name: &'static str,
        value: &'static str,
    ) -> SetResponseHeaderLayer<HeaderValue> {
        SetResponseHeaderLayer::overriding(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        )
    }

    let _observability = api::observability::init("web");
    let address = dioxus::cli_config::fullstack_address_or_localhost();
    let router = axum::Router::new()
        .serve_dioxus_application(ServeConfig::new(), ui::App)
        .layer(axum::extract::DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(
            MAX_BODY_BYTES,
        ))
        .layer(header_layer("content-security-policy", CSP))
        .layer(header_layer("x-content-type-options", "nosniff"))
        .layer(header_layer("x-frame-options", "DENY"))
        .layer(header_layer("referrer-policy", "no-referrer"))
        .layer(header_layer(
            "strict-transport-security",
            "max-age=31536000; includeSubDomains",
        ))
        .layer(header_layer(
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ))
        .layer(header_layer("cross-origin-opener-policy", "same-origin"))
        .layer(header_layer("cross-origin-resource-policy", "same-origin"))
        // Axum applies layers in reverse order: HTTP layer before the Hub layer.
        .layer(sentry_tower::SentryHttpLayer::new().enable_transaction())
        .layer(sentry_tower::NewSentryLayer::<axum::extract::Request>::new_from_top())
        // Cross-site POSTs (CSRF) are rejected when the browser sends an Origin.
        .layer(axum::middleware::from_fn(
            |request: axum::extract::Request, next: axum::middleware::Next| async move {
                if matches!(
                    *request.method(),
                    Method::GET | Method::HEAD | Method::OPTIONS
                ) {
                    return next.run(request).await;
                }
                let origin_ok = origin_allowed(
                    request
                        .headers()
                        .get(header::ORIGIN)
                        .and_then(|value| value.to_str().ok()),
                    request
                        .headers()
                        .get(header::HOST)
                        .and_then(|value| value.to_str().ok()),
                );
                if origin_ok {
                    next.run(request).await
                } else {
                    (
                        axum::http::StatusCode::FORBIDDEN,
                        "Origine de requête refusée",
                    )
                        .into_response()
                }
            },
        ));

    let listener = tokio::net::TcpListener::bind(address)
        .await
        .unwrap_or_else(|error| panic!("Écoute impossible sur {address}: {error}"));
    axum::serve(listener, router)
        .await
        .unwrap_or_else(|error| panic!("Serveur Axum: {error}"));
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::origin_allowed;

    #[test]
    fn accepts_same_origin_and_missing_origin_only() {
        assert!(origin_allowed(None, Some("127.0.0.1:8123")));
        assert!(origin_allowed(
            Some("http://127.0.0.1:8123"),
            Some("127.0.0.1:8123")
        ));
        assert!(origin_allowed(
            Some("https://story.example.com"),
            Some("story.example.com")
        ));
        assert!(!origin_allowed(
            Some("https://evil.example"),
            Some("story.example.com")
        ));
        assert!(!origin_allowed(
            Some("https://story.example.com.evil.example"),
            Some("story.example.com")
        ));
        assert!(!origin_allowed(Some("null"), Some("story.example.com")));
        assert!(!origin_allowed(Some("https://story.example.com"), None));
    }
}
