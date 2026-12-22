use serde_json::json;

use api::error::ApiResult;
use api::models::{Job, JobLog};

use super::tracked;

pub async fn jobs_list(project_id: Option<String>) -> ApiResult<Vec<Job>> {
    let args = json!({ "projectId": &project_id });
    tracked("jobs_list", args, ::api::jobs_list(project_id)).await
}

pub async fn job_logs(id: String) -> ApiResult<Vec<JobLog>> {
    let args = json!({ "id": &id });
    tracked("job_logs", args, ::api::job_logs(id)).await
}

pub async fn job_cancel(id: String) -> ApiResult<Job> {
    let args = json!({ "id": &id });
    tracked("job_cancel", args, ::api::job_cancel(id)).await
}

pub async fn job_retry(id: String) -> ApiResult<Job> {
    let args = json!({ "id": &id });
    tracked("job_retry", args, ::api::job_retry(id)).await
}
