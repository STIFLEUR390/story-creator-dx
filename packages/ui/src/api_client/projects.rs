use serde_json::json;

use api::error::ApiResult;
use api::models::{
    Character, CleanupReport, CreateCharacterInput, CreateLocationInput, CreateProjectInput,
    Location, Project, ProjectBible, ProjectOverview, UpdateCharacterInput, UpdateLocationInput,
    UpdateProjectBibleInput, UpdateProjectInput,
};

use super::tracked;

pub async fn projects_list() -> ApiResult<Vec<Project>> {
    tracked("projects_list", json!({}), ::api::projects_list()).await
}

pub async fn projects_overview() -> ApiResult<Vec<ProjectOverview>> {
    tracked("projects_overview", json!({}), ::api::projects_overview()).await
}

pub async fn project_get(id: String) -> ApiResult<Project> {
    let args = json!({ "id": &id });
    tracked("project_get", args, ::api::project_get(id)).await
}

pub async fn project_create(input: CreateProjectInput) -> ApiResult<Project> {
    let args = json!({ "input": &input });
    tracked("project_create", args, ::api::project_create(input)).await
}

pub async fn project_update(id: String, input: UpdateProjectInput) -> ApiResult<Project> {
    let args = json!({ "id": &id, "input": &input });
    tracked("project_update", args, ::api::project_update(id, input)).await
}

pub async fn project_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("project_delete", args, ::api::project_delete(id)).await
}

pub async fn project_duplicate(id: String) -> ApiResult<Project> {
    let args = json!({ "id": &id });
    tracked("project_duplicate", args, ::api::project_duplicate(id)).await
}

pub async fn project_set_archived(id: String, archived: bool) -> ApiResult<Project> {
    let args = json!({ "id": &id, "archived": archived });
    tracked(
        "project_set_archived",
        args,
        ::api::project_set_archived(id, archived),
    )
    .await
}

pub async fn project_export_zip(id: String, destination: String) -> ApiResult<String> {
    let args = json!({ "id": &id, "destination": &destination });
    tracked(
        "project_export_zip",
        args,
        ::api::project_export_zip(id, destination),
    )
    .await
}

pub async fn project_import_zip(zip_path: String) -> ApiResult<Project> {
    let args = json!({ "zipPath": &zip_path });
    tracked(
        "project_import_zip",
        args,
        ::api::project_import_zip(zip_path),
    )
    .await
}

pub async fn project_cleanup_orphans() -> ApiResult<CleanupReport> {
    tracked(
        "project_cleanup_orphans",
        json!({}),
        ::api::project_cleanup_orphans(),
    )
    .await
}

pub async fn project_bible_get(project_id: String) -> ApiResult<ProjectBible> {
    let args = json!({ "projectId": &project_id });
    tracked(
        "project_bible_get",
        args,
        ::api::project_bible_get(project_id),
    )
    .await
}

pub async fn project_bible_update(
    project_id: String,
    input: UpdateProjectBibleInput,
) -> ApiResult<ProjectBible> {
    let args = json!({ "projectId": &project_id, "input": &input });
    tracked(
        "project_bible_update",
        args,
        ::api::project_bible_update(project_id, input),
    )
    .await
}

pub async fn character_create(input: CreateCharacterInput) -> ApiResult<Character> {
    let args = json!({ "input": &input });
    tracked("character_create", args, ::api::character_create(input)).await
}

pub async fn character_update(id: String, input: UpdateCharacterInput) -> ApiResult<Character> {
    let args = json!({ "id": &id, "input": &input });
    tracked("character_update", args, ::api::character_update(id, input)).await
}

pub async fn character_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("character_delete", args, ::api::character_delete(id)).await
}

pub async fn locations_list(project_id: Option<String>) -> ApiResult<Vec<Location>> {
    let args = json!({ "projectId": &project_id });
    tracked("locations_list", args, ::api::locations_list(project_id)).await
}

pub async fn location_create(input: CreateLocationInput) -> ApiResult<Location> {
    let args = json!({ "input": &input });
    tracked("location_create", args, ::api::location_create(input)).await
}

pub async fn location_update(id: String, input: UpdateLocationInput) -> ApiResult<Location> {
    let args = json!({ "id": &id, "input": &input });
    tracked("location_update", args, ::api::location_update(id, input)).await
}

pub async fn location_delete(id: String) -> ApiResult<()> {
    let args = json!({ "id": &id });
    tracked("location_delete", args, ::api::location_delete(id)).await
}
