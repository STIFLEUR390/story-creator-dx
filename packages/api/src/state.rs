use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use rusqlite::Connection;

use crate::error::{ApiError, ApiResult};
use crate::jobs::{EventEmitter, JobManager};
use crate::storage::StoragePaths;

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub paths: StoragePaths,
    pub jobs: Arc<JobManager>,
    pub http: reqwest::Client,
    pub downloads: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl AppState {
    pub fn open(data_dir: PathBuf) -> ApiResult<Self> {
        let paths = StoragePaths::new(data_dir);
        let connection = crate::db::open_database(&paths.db_path)?;
        let db = Arc::new(Mutex::new(connection));
        let emitter: EventEmitter = Arc::new(|_, _| {});
        let jobs = Arc::new(JobManager::new(Arc::clone(&db), emitter));
        let render_paths = paths.clone();
        jobs.register_handler("render", move |context| {
            crate::render::run_render_job(&context, &render_paths)
        })
        .map_err(|error| ApiError::internal(format!("Handler render: {}", error.message)))?;
        let http = crate::ai_http::ai_http_client()
            .map_err(|error| ApiError::internal(format!("Client HTTP: {error}")))?;
        Ok(Self {
            db,
            paths,
            jobs,
            http,
            downloads: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn lock_db(&self) -> ApiResult<MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| ApiError::internal("Database lock poisoned"))
    }
}

/// Resolves the app data directory: `STORY_CREATOR_DATA_DIR` wins, otherwise
/// the OS data directory for `story-creator`.
pub fn resolve_data_dir() -> ApiResult<PathBuf> {
    if let Ok(value) = std::env::var("STORY_CREATOR_DATA_DIR") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    directories::ProjectDirs::from("", "", "story-creator")
        .map(|dirs| dirs.data_dir().to_path_buf())
        .ok_or_else(|| ApiError::internal("Impossible de déterminer le dossier de données"))
}

fn initialize() -> ApiResult<AppState> {
    let state = AppState::open(resolve_data_dir()?)?;
    if let Err(error) = state.jobs.recover() {
        eprintln!("Job recovery failed: {error}");
    }
    Ok(state)
}

static STATE: OnceLock<Result<AppState, String>> = OnceLock::new();

pub fn state() -> ApiResult<&'static AppState> {
    STATE
        .get_or_init(|| initialize().map_err(|error| error.to_string()))
        .as_ref()
        .map_err(|error| ApiError::internal(format!("Initialisation du backend: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_state_in_temp_dir_and_runs_migrations() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path().join("app-data")).unwrap();
        let connection = state.lock_db().unwrap();
        assert_eq!(crate::db::schema_version(&connection).unwrap(), 7);
        assert!(state.paths.db_path.is_file());
    }
}
