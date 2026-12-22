//! Runtime bridge for desktop-only native integrations. The desktop server
//! binary registers implementations from `packages/desktop` at startup; the web
//! server leaves the registry empty and the corresponding server functions
//! return a clear error.

use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use crate::error::ApiResult;
use crate::models::{TextFileSelection, UpdateCheckResult};

pub type BoxApiFuture<T> = Pin<Box<dyn Future<Output = ApiResult<T>> + Send + 'static>>;

#[derive(Clone, Copy)]
pub struct DesktopOps {
    pub pick_file: fn(&str) -> ApiResult<Option<String>>,
    pub pick_text_file: fn(usize) -> ApiResult<Option<TextFileSelection>>,
    pub pick_lexicon_file: fn(usize) -> ApiResult<Option<TextFileSelection>>,
    pub save_file: fn(&str, &str) -> ApiResult<Option<String>>,
    pub open_url: fn(&str) -> ApiResult<()>,
    pub notification_permission: fn() -> ApiResult<String>,
    pub notification_request_permission: fn() -> ApiResult<String>,
    pub notification_send: fn(&str, &str) -> ApiResult<()>,
    pub update_check: fn() -> BoxApiFuture<UpdateCheckResult>,
    pub update_install: fn() -> BoxApiFuture<()>,
}

static OPS: OnceLock<DesktopOps> = OnceLock::new();

pub fn register_desktop_ops(ops: DesktopOps) {
    let _ = OPS.set(ops);
}

pub fn desktop_ops() -> Option<&'static DesktopOps> {
    OPS.get()
}
