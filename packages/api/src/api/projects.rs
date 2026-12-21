use dioxus::prelude::*;

use crate::error::ApiResult;
use crate::models::{
    CleanupReport, CreateProjectInput, Job, JobLog, Project, ProjectOverview, UpdateProjectInput,
};

#[post("/api/projects_list")]
pub async fn projects_list() -> ApiResult<Vec<Project>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::list_projects(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/projects_overview")]
pub async fn projects_overview() -> ApiResult<Vec<ProjectOverview>> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::list_projects_overview(&connection)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_get")]
pub async fn project_get(id: String) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::get_project(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_create")]
pub async fn project_create(input: CreateProjectInput) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::create_project(&connection, &state.paths, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = input;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_update")]
pub async fn project_update(id: String, input: UpdateProjectInput) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::update_project(&connection, &state.paths, &id, input)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, input);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_delete")]
pub async fn project_delete(id: String) -> ApiResult<()> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::delete_project(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_duplicate")]
pub async fn project_duplicate(id: String) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::duplicate_project(&connection, &state.paths, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_export_zip")]
pub async fn project_export_zip(id: String, destination: String) -> ApiResult<String> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::export_project_zip(&connection, &state.paths, &id, &destination)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, destination);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_import_zip")]
pub async fn project_import_zip(zip_path: String) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::import_project_zip(&connection, &state.paths, &zip_path)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = zip_path;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_cleanup_orphans")]
pub async fn project_cleanup_orphans() -> ApiResult<CleanupReport> {
    #[cfg(feature = "server")]
    {
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::cleanup_orphans(&connection, &state.paths)
    }
    #[cfg(not(feature = "server"))]
    {
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_set_archived")]
pub async fn project_set_archived(id: String, archived: bool) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::set_project_archived(&connection, &state.paths, &id, archived)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, archived);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/project_set_provider")]
pub async fn project_set_provider(id: String, provider_id: Option<String>) -> ApiResult<Project> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::storage::set_project_provider(&connection, &state.paths, &id, provider_id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = (id, provider_id);
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/jobs_list")]
pub async fn jobs_list(project_id: Option<String>) -> ApiResult<Vec<Job>> {
    #[cfg(feature = "server")]
    {
        if let Some(project_id) = project_id.as_deref() {
            crate::security::validate_id_component(project_id)?;
        }
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::jobs::list_jobs(&connection, project_id.as_deref())
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = project_id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/job_get")]
pub async fn job_get(id: String) -> ApiResult<Job> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::jobs::get_job(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/job_logs")]
pub async fn job_logs(id: String) -> ApiResult<Vec<JobLog>> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        let connection = state.lock_db()?;
        crate::jobs::list_job_logs(&connection, &id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/job_cancel")]
pub async fn job_cancel(id: String) -> ApiResult<Job> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        state.jobs.cancel(&id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[post("/api/job_retry")]
pub async fn job_retry(id: String) -> ApiResult<Job> {
    #[cfg(feature = "server")]
    {
        crate::security::validate_id_component(&id)?;
        let state = crate::state::state()?;
        state.jobs.retry(&id)
    }
    #[cfg(not(feature = "server"))]
    {
        let _ = id;
        Err(crate::error::ApiError::internal(
            "Server function called without the server feature",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CreateLocationInput, PromptBuildInput};
    use crate::{
        location_create, location_delete, locations_list, prompt_build_image,
        provider_generate_text, provider_reset_defaults, provider_test_connection, providers_list,
        settings_binaries_diagnostic, settings_delete, settings_get, settings_set,
        settings_set_binary_path, settings_system_diagnostic, style_presets_list, tts_list_voices,
        voice_profiles_list,
    };

    #[test]
    fn job_id_validation_rejects_traversal() {
        assert!(crate::security::validate_id_component("../etc").is_err());
    }

    #[tokio::test]
    async fn server_functions_roundtrip_on_isolated_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::env::set_var("STORY_CREATOR_DATA_DIR", dir.path().join("app-data"));

        let project = project_create(CreateProjectInput {
            name: "Conte serveur".into(),
            source_text: Some("Il était une fois".into()),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(projects_list().await.unwrap().len(), 1);
        assert_eq!(
            projects_overview().await.unwrap()[0].status_code,
            "script_pending"
        );

        let styles = style_presets_list().await.unwrap();
        assert_eq!(styles.len(), 5);
        let providers = providers_list().await.unwrap();
        assert!(providers.iter().any(|provider| provider.id == "freellmapi"));
        assert!(providers
            .iter()
            .all(|provider| !provider.has_api_key
                || provider.api_key_source.as_deref() == Some("env")));
        assert!(
            provider_test_connection("local-kokoro".into())
                .await
                .unwrap()
                .ok
        );
        assert!(provider_generate_text(crate::models::ProviderTextRequest {
            prompt: "  ".into(),
            ..Default::default()
        })
        .await
        .is_err());
        assert!(provider_reset_defaults().await.unwrap().len() >= 3);
        assert!(!tts_list_voices().await.unwrap().is_empty());
        assert!(!voice_profiles_list(None).await.unwrap().is_empty());

        let location = location_create(CreateLocationInput {
            project_id: project.id.clone(),
            name: "Village".into(),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(
            locations_list(Some(project.id.clone()))
                .await
                .unwrap()
                .len(),
            1
        );
        let built = prompt_build_image(PromptBuildInput {
            project_id: project.id.clone(),
            description: "Awa marche vers le fleuve".into(),
            ..Default::default()
        })
        .await
        .unwrap();
        assert!(built.prompt.contains("Composition verticale 9:16"));
        assert!(built.prompt.contains("Village"));
        location_delete(location.id).await.unwrap();

        let updated = project_update(
            project.id.clone(),
            UpdateProjectInput {
                name: Some("Conte modifié".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(updated.name, "Conte modifié");
        assert!(project_get("missing".into()).await.is_err());

        settings_set("ui_theme".into(), "dark".into())
            .await
            .unwrap();
        assert_eq!(
            settings_get("ui_theme".into()).await.unwrap(),
            Some("dark".into())
        );
        settings_delete("ui_theme".into()).await.unwrap();
        assert_eq!(settings_get("ui_theme".into()).await.unwrap(), None);
        assert!(settings_get("api_key_test".into()).await.is_err());
        assert!(settings_set_binary_path("unknown".into(), None)
            .await
            .is_err());

        let _diagnostic = settings_binaries_diagnostic().await.unwrap();
        let _system = settings_system_diagnostic().await.unwrap();
        assert!(jobs_list(None).await.unwrap().is_empty());
        assert_eq!(
            job_get("missing".into()).await.unwrap_err().code,
            "NOT_FOUND"
        );

        project_set_archived(project.id.clone(), true)
            .await
            .unwrap();
        project_delete(project.id.clone()).await.unwrap();
        assert!(projects_list().await.unwrap().is_empty());
    }
}
