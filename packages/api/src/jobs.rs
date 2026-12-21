use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
#[cfg(test)]
use std::time::Duration;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::error::{ApiError, ApiResult};
use crate::models::{Job, JobLog, JobStatus};

pub const JOB_UPDATED_EVENT: &str = "job://updated";
pub const JOB_LOG_EVENT: &str = "job://log";
const DEFAULT_CONCURRENCY: usize = 4;

pub type EventEmitter = Arc<dyn Fn(&str, Value) + Send + Sync>;
pub type JobHandler = Arc<dyn Fn(JobContext) -> Result<Value, String> + Send + Sync>;

fn now() -> String {
    Utc::now().to_rfc3339()
}

fn job_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    let status_raw: String = row.get(4)?;
    let payload_raw: String = row.get(6)?;
    let result_raw: Option<String> = row.get(7)?;
    Ok(Job {
        id: row.get(0)?,
        project_id: row.get(1)?,
        episode_id: row.get(2)?,
        kind: row.get(3)?,
        status: JobStatus::parse(&status_raw).unwrap_or(JobStatus::Error),
        progress: row.get(5)?,
        payload: serde_json::from_str(&payload_raw).unwrap_or(Value::Null),
        result: result_raw.and_then(|raw| serde_json::from_str(&raw).ok()),
        error: row.get(8)?,
        created_at: row.get(9)?,
        started_at: row.get(10)?,
        finished_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

const JOB_COLUMNS: &str = "id, project_id, episode_id, kind, status, progress, payload_json, result_json, error, created_at, started_at, finished_at, updated_at";

pub fn get_job(connection: &Connection, job_id: &str) -> ApiResult<Job> {
    let sql = format!("SELECT {JOB_COLUMNS} FROM jobs WHERE id = ?1");
    connection
        .query_row(&sql, params![job_id], job_from_row)
        .optional()?
        .ok_or_else(|| ApiError::not_found(format!("Job '{job_id}' not found")))
}

pub fn list_jobs(connection: &Connection, project_id: Option<&str>) -> ApiResult<Vec<Job>> {
    let mut jobs = Vec::new();
    if let Some(project_id) = project_id {
        let sql = format!(
            "SELECT {JOB_COLUMNS} FROM jobs WHERE project_id = ?1 ORDER BY created_at DESC"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(params![project_id], job_from_row)?;
        for row in rows {
            jobs.push(row?);
        }
    } else {
        let sql = format!("SELECT {JOB_COLUMNS} FROM jobs ORDER BY created_at DESC");
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map([], job_from_row)?;
        for row in rows {
            jobs.push(row?);
        }
    }
    Ok(jobs)
}

pub fn list_job_logs(connection: &Connection, job_id: &str) -> ApiResult<Vec<JobLog>> {
    get_job(connection, job_id)?;
    let mut statement = connection.prepare(
        "SELECT id, job_id, level, message, created_at FROM job_logs WHERE job_id = ?1 ORDER BY id ASC",
    )?;
    let rows = statement.query_map(params![job_id], |row| {
        Ok(JobLog {
            id: row.get(0)?,
            job_id: row.get(1)?,
            level: row.get(2)?,
            message: row.get(3)?,
            created_at: row.get(4)?,
        })
    })?;
    let mut logs = Vec::new();
    for row in rows {
        logs.push(row?);
    }
    Ok(logs)
}

struct Semaphore {
    available: Mutex<usize>,
    condvar: Condvar,
}

impl Semaphore {
    fn new(permits: usize) -> Self {
        Self {
            available: Mutex::new(permits.max(1)),
            condvar: Condvar::new(),
        }
    }

    fn acquire(&self) -> SemaphorePermit<'_> {
        let mut available = self
            .available
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        while *available == 0 {
            available = self
                .condvar
                .wait(available)
                .unwrap_or_else(|poison| poison.into_inner());
        }
        *available -= 1;
        SemaphorePermit { semaphore: self }
    }

    fn release(&self) {
        let mut available = self
            .available
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        *available += 1;
        self.condvar.notify_one();
    }
}

struct SemaphorePermit<'a> {
    semaphore: &'a Semaphore,
}

impl Drop for SemaphorePermit<'_> {
    fn drop(&mut self) {
        self.semaphore.release();
    }
}

#[allow(dead_code)]
#[derive(Clone)]
pub struct JobContext {
    pub job_id: String,
    pub payload: Value,
    pub db: Arc<Mutex<Connection>>,
    cancel_flag: Arc<AtomicBool>,
    emitter: EventEmitter,
}

#[allow(dead_code)]
impl JobContext {
    pub fn cancelled(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }

    pub fn check_cancelled(&self) -> Result<(), String> {
        if self.cancelled() {
            Err("JOB_CANCELLED".to_string())
        } else {
            Ok(())
        }
    }

    pub fn progress(&self, percent: f64) {
        let clamped = percent.clamp(0.0, 100.0);
        let job = {
            let Ok(connection) = self.db.lock() else {
                return;
            };
            let timestamp = now();
            let changed = connection
                .execute(
                    "UPDATE jobs SET progress = ?1, updated_at = ?2 WHERE id = ?3 AND status = 'running'",
                    params![clamped, timestamp, self.job_id],
                )
                .unwrap_or(0);
            if changed == 0 {
                return;
            }
            get_job(&connection, &self.job_id).ok()
        };
        if let Some(job) = job {
            emit_job(&self.emitter, JOB_UPDATED_EVENT, &job);
        }
    }

    #[cfg(test)]
    pub fn test_instance() -> Self {
        Self {
            job_id: "test-job".to_string(),
            payload: Value::Null,
            db: Arc::new(Mutex::new(
                Connection::open_in_memory().expect("in-memory database"),
            )),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            emitter: Arc::new(|_, _| {}),
        }
    }

    #[cfg(test)]
    pub fn request_cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    pub fn log(&self, level: &str, message: &str) {
        let log = {
            let Ok(connection) = self.db.lock() else {
                return;
            };
            let timestamp = now();
            let id = connection
                .execute(
                    "INSERT INTO job_logs (job_id, level, message, created_at) VALUES (?1, ?2, ?3, ?4)",
                    params![self.job_id, level, message, timestamp],
                )
                .map(|_| connection.last_insert_rowid())
                .unwrap_or(-1);
            JobLog {
                id,
                job_id: self.job_id.clone(),
                level: level.to_string(),
                message: message.to_string(),
                created_at: timestamp,
            }
        };
        emit_job(&self.emitter, JOB_LOG_EVENT, &log);
    }
}

fn emit_job<T: serde::Serialize>(emitter: &EventEmitter, event: &str, payload: &T) {
    if let Ok(value) = serde_json::to_value(payload) {
        emitter(event, value);
    }
}

pub struct JobManager {
    db: Arc<Mutex<Connection>>,
    emitter: EventEmitter,
    handlers: Mutex<HashMap<String, JobHandler>>,
    cancel_flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
    semaphore: Arc<Semaphore>,
}

impl JobManager {
    pub fn new(db: Arc<Mutex<Connection>>, emitter: EventEmitter) -> Self {
        Self::with_concurrency(db, emitter, DEFAULT_CONCURRENCY)
    }

    pub fn with_concurrency(
        db: Arc<Mutex<Connection>>,
        emitter: EventEmitter,
        concurrency: usize,
    ) -> Self {
        Self {
            db,
            emitter,
            handlers: Mutex::new(HashMap::new()),
            cancel_flags: Mutex::new(HashMap::new()),
            semaphore: Arc::new(Semaphore::new(concurrency)),
        }
    }

    #[allow(dead_code)]
    pub fn register_handler<F>(&self, kind: &str, handler: F) -> ApiResult<()>
    where
        F: Fn(JobContext) -> Result<Value, String> + Send + Sync + 'static,
    {
        let kind = kind.trim();
        if kind.is_empty() {
            return Err(ApiError::validation("Job kind cannot be empty"));
        }
        self.handlers
            .lock()
            .map_err(|_| ApiError::internal("Job handler registry is poisoned"))?
            .insert(kind.to_string(), Arc::new(handler));
        Ok(())
    }

    #[allow(dead_code)]
    pub fn submit(
        self: &Arc<Self>,
        kind: &str,
        project_id: Option<String>,
        episode_id: Option<String>,
        payload: Value,
    ) -> ApiResult<Job> {
        let kind = kind.trim();
        if kind.is_empty() {
            return Err(ApiError::validation("Job kind cannot be empty"));
        }
        if payload.is_null() {
            return Err(ApiError::validation("Job payload cannot be null"));
        }
        let timestamp = now();
        let job = Job {
            id: uuid::Uuid::new_v4().to_string(),
            project_id,
            episode_id,
            kind: kind.to_string(),
            status: JobStatus::Queued,
            progress: 0.0,
            payload,
            result: None,
            error: None,
            created_at: timestamp.clone(),
            started_at: None,
            finished_at: None,
            updated_at: timestamp,
        };
        {
            let connection = self
                .db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            connection.execute(
                "INSERT INTO jobs (id, project_id, episode_id, kind, status, progress, payload_json, result_json, error, created_at, started_at, finished_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, ?8, NULL, NULL, ?9)",
                params![
                    job.id,
                    job.project_id,
                    job.episode_id,
                    job.kind,
                    job.status.as_str(),
                    job.progress,
                    serde_json::to_string(&job.payload)?,
                    job.created_at,
                    job.updated_at
                ],
            )?;
        }
        self.ensure_cancel_flag(&job.id);
        emit_job(&self.emitter, JOB_UPDATED_EVENT, &job);
        self.spawn_job(job.id.clone());
        Ok(job)
    }

    fn ensure_cancel_flag(&self, job_id: &str) -> Arc<AtomicBool> {
        let mut flags = self
            .cancel_flags
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        flags
            .entry(job_id.to_string())
            .or_insert_with(|| Arc::new(AtomicBool::new(false)))
            .clone()
    }

    fn spawn_job(self: &Arc<Self>, job_id: String) {
        let manager = Arc::clone(self);
        thread::spawn(move || {
            manager.run_job(&job_id);
        });
    }

    fn run_job(&self, job_id: &str) {
        let permit = self.semaphore.acquire();
        let flag = self.ensure_cancel_flag(job_id);

        if flag.load(Ordering::SeqCst) {
            self.finish_cancelled(job_id);
            drop(permit);
            self.cancel_flags
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(job_id);
            return;
        }

        let job = {
            let Ok(connection) = self.db.lock() else {
                return;
            };
            let timestamp = now();
            let changed = connection
                .execute(
                    "UPDATE jobs SET status = 'running', started_at = ?1, finished_at = NULL, error = NULL, updated_at = ?1 WHERE id = ?2 AND status = 'queued'",
                    params![timestamp, job_id],
                )
                .unwrap_or(0);
            if changed == 0 {
                None
            } else {
                get_job(&connection, job_id).ok()
            }
        };
        let Some(job) = job else {
            drop(permit);
            return;
        };
        emit_job(&self.emitter, JOB_UPDATED_EVENT, &job);
        if let Ok(connection) = self.db.lock() {
            let _ = connection.execute(
                "INSERT INTO job_logs (job_id, level, message, created_at) VALUES (?1, 'info', ?2, ?3)",
                params![job_id, format!("Job {} démarré", job.kind), now()],
            );
        }

        let handler = self
            .handlers
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .get(&job.kind)
            .cloned();

        let context = JobContext {
            job_id: job.id.clone(),
            payload: job.payload.clone(),
            db: Arc::clone(&self.db),
            cancel_flag: Arc::clone(&flag),
            emitter: Arc::clone(&self.emitter),
        };

        let outcome = match handler {
            Some(handler) => handler(context),
            None => Err(format!(
                "Aucun handler enregistré pour le type de job '{}'",
                job.kind
            )),
        };

        let final_job = {
            let Ok(connection) = self.db.lock() else {
                return;
            };
            let timestamp = now();
            if flag.load(Ordering::SeqCst)
                || matches!(&outcome, Err(message) if message == "JOB_CANCELLED")
            {
                let _ = connection.execute(
                    "UPDATE jobs SET status = 'cancelled', error = NULL, result_json = NULL, finished_at = ?1, updated_at = ?1 WHERE id = ?2",
                    params![timestamp, job_id],
                );
                let _ = connection.execute(
                    "INSERT INTO job_logs (job_id, level, message, created_at) VALUES (?1, 'warn', 'Job annulé', ?2)",
                    params![job_id, timestamp],
                );
            } else {
                match &outcome {
                    Ok(result) => {
                        let result_json =
                            serde_json::to_string(result).unwrap_or_else(|_| "null".to_string());
                        let _ = connection.execute(
                            "UPDATE jobs SET status = 'done', progress = 100, result_json = ?1, error = NULL, finished_at = ?2, updated_at = ?2 WHERE id = ?3",
                            params![result_json, timestamp, job_id],
                        );
                    }
                    Err(message) => {
                        let _ = connection.execute(
                            "UPDATE jobs SET status = 'error', error = ?1, result_json = NULL, finished_at = ?2, updated_at = ?2 WHERE id = ?3",
                            params![message, timestamp, job_id],
                        );
                        let _ = connection.execute(
                            "INSERT INTO job_logs (job_id, level, message, created_at) VALUES (?1, 'error', ?2, ?3)",
                            params![job_id, message, timestamp],
                        );
                    }
                }
            }
            get_job(&connection, job_id).ok()
        };

        if let Some(job) = final_job {
            emit_job(&self.emitter, JOB_UPDATED_EVENT, &job);
        }
        self.cancel_flags
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .remove(job_id);
        drop(permit);
    }

    fn finish_cancelled(&self, job_id: &str) {
        let job = {
            let Ok(connection) = self.db.lock() else {
                return;
            };
            let timestamp = now();
            let _ = connection.execute(
                "UPDATE jobs SET status = 'cancelled', finished_at = ?1, updated_at = ?1 WHERE id = ?2 AND status = 'queued'",
                params![timestamp, job_id],
            );
            get_job(&connection, job_id).ok()
        };
        if let Some(job) = job {
            emit_job(&self.emitter, JOB_UPDATED_EVENT, &job);
        }
    }

    pub fn cancel(&self, job_id: &str) -> ApiResult<Job> {
        let current = {
            let connection = self
                .db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            get_job(&connection, job_id)?
        };
        match current.status {
            JobStatus::Done | JobStatus::Error | JobStatus::Cancelled => Err(ApiError::conflict(
                format!("Job '{job_id}' is already {}", current.status.as_str()),
            )),
            JobStatus::Queued | JobStatus::Running => {
                let flag = self.ensure_cancel_flag(job_id);
                flag.store(true, Ordering::SeqCst);
                if current.status == JobStatus::Queued {
                    let updated = {
                        let connection = self
                            .db
                            .lock()
                            .map_err(|_| ApiError::internal("Database lock poisoned"))?;
                        let timestamp = now();
                        connection.execute(
                            "UPDATE jobs SET status = 'cancelled', finished_at = ?1, updated_at = ?1 WHERE id = ?2 AND status = 'queued'",
                            params![timestamp, job_id],
                        )?;
                        get_job(&connection, job_id)?
                    };
                    emit_job(&self.emitter, JOB_UPDATED_EVENT, &updated);
                    return Ok(updated);
                }
                Ok(current)
            }
        }
    }

    pub fn retry(self: &Arc<Self>, job_id: &str) -> ApiResult<Job> {
        let current = {
            let connection = self
                .db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            get_job(&connection, job_id)?
        };
        if !matches!(current.status, JobStatus::Error | JobStatus::Cancelled) {
            return Err(ApiError::conflict(format!(
                "Only failed or cancelled jobs can be retried (current: {})",
                current.status.as_str()
            )));
        }
        let updated = {
            let connection = self
                .db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            let timestamp = now();
            connection.execute(
                "UPDATE jobs SET status = 'queued', progress = 0, result_json = NULL, error = NULL, started_at = NULL, finished_at = NULL, updated_at = ?1 WHERE id = ?2",
                params![timestamp, job_id],
            )?;
            get_job(&connection, job_id)?
        };
        {
            let mut flags = self
                .cancel_flags
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            flags.insert(job_id.to_string(), Arc::new(AtomicBool::new(false)));
        }
        emit_job(&self.emitter, JOB_UPDATED_EVENT, &updated);
        self.spawn_job(updated.id.clone());
        Ok(updated)
    }

    pub fn recover(self: &Arc<Self>) -> ApiResult<Vec<String>> {
        let queued_ids = {
            let connection = self
                .db
                .lock()
                .map_err(|_| ApiError::internal("Database lock poisoned"))?;
            let timestamp = now();
            connection.execute(
                "UPDATE jobs SET status = 'queued', progress = 0, started_at = NULL, error = NULL, updated_at = ?1 WHERE status = 'running'",
                params![timestamp],
            )?;
            let mut statement =
                connection.prepare("SELECT id FROM jobs WHERE status = 'queued'")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row?);
            }
            ids
        };

        for job_id in &queued_ids {
            self.ensure_cancel_flag(job_id);
            self.spawn_job(job_id.clone());
        }
        Ok(queued_ids)
    }
}

#[cfg(test)]
pub fn wait_for_status(
    db: &Arc<Mutex<Connection>>,
    job_id: &str,
    expected: JobStatus,
    timeout: Duration,
) -> Job {
    let start = std::time::Instant::now();
    loop {
        let job = {
            let connection = db.lock().unwrap();
            get_job(&connection, job_id).unwrap()
        };
        if job.status == expected || start.elapsed() >= timeout {
            return job;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_database;
    use crate::storage::StoragePaths;
    use serde_json::json;
    use std::sync::atomic::AtomicUsize;
    use tempfile::tempdir;

    type TestEvents = Arc<Mutex<Vec<(String, Value)>>>;

    fn setup() -> (tempfile::TempDir, Arc<Mutex<Connection>>, TestEvents) {
        let dir = tempdir().unwrap();
        let paths = StoragePaths::new(dir.path().join("app-data"));
        let connection = open_database(&paths.db_path).unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        (dir, Arc::new(Mutex::new(connection)), events)
    }

    fn manager_with_events(
        db: Arc<Mutex<Connection>>,
        events: Arc<Mutex<Vec<(String, Value)>>>,
        concurrency: usize,
    ) -> Arc<JobManager> {
        let emitter: EventEmitter = Arc::new(move |event, payload| {
            events.lock().unwrap().push((event.to_string(), payload));
        });
        Arc::new(JobManager::with_concurrency(db, emitter, concurrency))
    }

    #[test]
    fn runs_three_jobs_in_parallel_with_progress_logs_and_events() {
        let (_dir, db, events) = setup();
        let manager = manager_with_events(Arc::clone(&db), Arc::clone(&events), 4);
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));

        for kind in ["render", "render", "image"] {
            let active = Arc::clone(&active);
            let max_active = Arc::clone(&max_active);
            manager
                .register_handler(kind, move |ctx| {
                    let current = active.fetch_add(1, Ordering::SeqCst) + 1;
                    max_active.fetch_max(current, Ordering::SeqCst);
                    ctx.log("info", "starting");
                    thread::sleep(Duration::from_millis(80));
                    ctx.check_cancelled()?;
                    ctx.progress(50.0);
                    thread::sleep(Duration::from_millis(80));
                    active.fetch_sub(1, Ordering::SeqCst);
                    Ok(json!({ "ok": true }))
                })
                .unwrap();
        }

        let jobs: Vec<Job> = ["render", "render", "image"]
            .iter()
            .map(|kind| manager.submit(kind, None, None, json!({})).unwrap())
            .collect();

        for job in &jobs {
            let done = wait_for_status(&db, &job.id, JobStatus::Done, Duration::from_secs(5));
            assert_eq!(done.status, JobStatus::Done, "job error: {:?}", done.error);
            assert_eq!(done.progress, 100.0);
            assert_eq!(done.result, Some(json!({ "ok": true })));
        }
        assert!(
            max_active.load(Ordering::SeqCst) >= 3,
            "jobs did not run in parallel"
        );

        let logs = {
            let connection = db.lock().unwrap();
            list_job_logs(&connection, &jobs[0].id).unwrap()
        };
        assert!(logs.iter().any(|log| log.message == "starting"));

        let events = events.lock().unwrap();
        assert!(events.iter().any(|(event, _)| event == JOB_UPDATED_EVENT));
        assert!(events.iter().any(|(event, _)| event == JOB_LOG_EVENT));
    }

    #[test]
    fn supports_cancel_and_retry() {
        let (_dir, db, events) = setup();
        let manager = manager_with_events(Arc::clone(&db), Arc::clone(&events), 2);
        manager
            .register_handler("long", |ctx| {
                ctx.log("info", "loop");
                while !ctx.cancelled() {
                    thread::sleep(Duration::from_millis(5));
                }
                Err("JOB_CANCELLED".to_string())
            })
            .unwrap();

        let job = manager.submit("long", None, None, json!({})).unwrap();
        thread::sleep(Duration::from_millis(40));
        manager.cancel(&job.id).unwrap();
        let cancelled = wait_for_status(&db, &job.id, JobStatus::Cancelled, Duration::from_secs(3));
        assert_eq!(cancelled.status, JobStatus::Cancelled);

        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = Arc::clone(&attempts);
        manager
            .register_handler("retryable", move |_ctx| {
                let attempt = attempts_ref.fetch_add(1, Ordering::SeqCst);
                if attempt == 0 {
                    Err("transient".to_string())
                } else {
                    Ok(json!({ "attempt": attempt + 1 }))
                }
            })
            .unwrap();
        let failed = manager.submit("retryable", None, None, json!({})).unwrap();
        let errored = wait_for_status(&db, &failed.id, JobStatus::Error, Duration::from_secs(3));
        assert_eq!(errored.status, JobStatus::Error);
        assert_eq!(errored.error.as_deref(), Some("transient"));

        manager.retry(&failed.id).unwrap();
        let done = wait_for_status(&db, &failed.id, JobStatus::Done, Duration::from_secs(3));
        assert_eq!(done.status, JobStatus::Done);
        assert_eq!(done.result, Some(json!({ "attempt": 2 })));
    }

    #[test]
    fn recovers_queued_and_running_jobs_after_restart() {
        let (_dir, db, events) = setup();
        let timestamp = now();
        {
            let connection = db.lock().unwrap();
            connection
                .execute(
                    "INSERT INTO jobs (id, kind, status, progress, payload_json, created_at, updated_at) VALUES ('queued-1', 'resume', 'queued', 0, '{}', ?1, ?1), ('running-1', 'resume', 'running', 50, '{}', ?1, ?1)",
                    params![timestamp],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO jobs (id, kind, status, progress, payload_json, created_at, updated_at) VALUES ('missing-handler', 'unknown', 'queued', 0, '{}', ?1, ?1)",
                    params![timestamp],
                )
                .unwrap();
        }

        let manager = manager_with_events(Arc::clone(&db), Arc::clone(&events), 4);
        manager
            .register_handler("resume", |ctx| {
                ctx.progress(100.0);
                Ok(json!({ "resumed": ctx.job_id }))
            })
            .unwrap();
        let recovered = manager.recover().unwrap();
        assert!(recovered.contains(&"queued-1".to_string()));
        assert!(recovered.contains(&"running-1".to_string()));

        let done = wait_for_status(&db, "running-1", JobStatus::Done, Duration::from_secs(3));
        assert_eq!(done.status, JobStatus::Done);
        let failed = wait_for_status(
            &db,
            "missing-handler",
            JobStatus::Error,
            Duration::from_secs(3),
        );
        assert_eq!(failed.status, JobStatus::Error);
        assert!(failed.error.unwrap().contains("Aucun handler"));
    }

    #[test]
    fn validates_submit_inputs() {
        let (_dir, db, events) = setup();
        let manager = manager_with_events(db, events, 2);
        assert_eq!(
            manager
                .submit("  ", None, None, json!({}))
                .unwrap_err()
                .code,
            "VALIDATION_ERROR"
        );
        assert_eq!(
            manager
                .submit("kind", None, None, Value::Null)
                .unwrap_err()
                .code,
            "VALIDATION_ERROR"
        );
    }
}
