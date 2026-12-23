use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub language: String,
    pub source_text: Option<String>,
    pub style_preset_id: Option<String>,
    pub platform_preset_id: Option<String>,
    pub voice_profile_id: Option<String>,
    pub provider_id: Option<String>,
    pub tone: Option<String>,
    pub era: Option<String>,
    pub palette: Option<String>,
    pub animation_preset_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub is_archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOverview {
    pub project: Project,
    pub platform_names: Vec<String>,
    pub status: String,
    pub status_code: String,
    pub cover_asset_id: Option<String>,
    pub episodes_count: i64,
    pub scenes_count: i64,
    pub lines_count: i64,
    pub shots_count: i64,
    pub images_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemDiagnostic {
    pub app_data_dir: String,
    pub available_bytes: u64,
    pub total_bytes: u64,
    pub app_data_writable: bool,
    pub cache_writable: bool,
    pub temp_writable: bool,
    pub platform: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub source_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub language: Option<String>,
    pub source_text: Option<String>,
    pub tone: Option<String>,
    pub era: Option<String>,
    pub palette: Option<String>,
    pub style_preset_id: Option<String>,
    pub platform_preset_id: Option<String>,
    pub voice_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub removed_project_dirs: Vec<String>,
    pub removed_files: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Queued,
    Running,
    Done,
    Error,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            "error" => Some(Self::Error),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub project_id: Option<String>,
    pub episode_id: Option<String>,
    pub kind: String,
    pub status: JobStatus,
    pub progress: f64,
    pub payload: Value,
    pub result: Option<Value>,
    pub error: Option<String>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobLog {
    pub id: i64,
    pub job_id: String,
    pub level: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BinaryInfo {
    pub name: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub available: bool,
    pub source: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct H264Encoders {
    pub libx264: bool,
    pub libopenh264: bool,
    pub h264_vaapi: bool,
    pub h264_nvenc: bool,
    pub h264_qsv: bool,
    pub h264_videotoolbox: bool,
    pub h264_amf: bool,
}

impl H264Encoders {
    pub fn available(&self) -> Vec<String> {
        let mut names = Vec::new();
        if self.libx264 {
            names.push("libx264".to_string());
        }
        if self.libopenh264 {
            names.push("libopenh264".to_string());
        }
        if self.h264_videotoolbox {
            names.push("h264_videotoolbox".to_string());
        }
        if self.h264_nvenc {
            names.push("h264_nvenc".to_string());
        }
        if self.h264_qsv {
            names.push("h264_qsv".to_string());
        }
        if self.h264_amf {
            names.push("h264_amf".to_string());
        }
        if self.h264_vaapi {
            names.push("h264_vaapi".to_string());
        }
        names
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BinariesDiagnostic {
    pub ffmpeg: BinaryInfo,
    pub ffprobe: BinaryInfo,
    pub h264_encoders: Vec<String>,
    pub hardware_encoders: H264Encoders,
    pub ready: bool,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderModels {
    pub text: Vec<String>,
    pub image: Vec<String>,
    pub tts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderCapabilities {
    pub text: bool,
    pub image: bool,
    pub tts: bool,
    pub vision: bool,
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        Self {
            text: true,
            image: true,
            tts: true,
            vision: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub kind: String,
    pub models: ProviderModels,
    pub capabilities: ProviderCapabilities,
    pub priority: i64,
    pub enabled: bool,
    pub is_default: bool,
    pub has_api_key: bool,
    pub api_key_source: Option<String>,
    pub api_key_error: Option<String>,
    pub env_var: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateProviderInput {
    pub id: Option<String>,
    pub name: String,
    pub base_url: String,
    pub kind: Option<String>,
    pub models: Option<ProviderModels>,
    pub capabilities: Option<ProviderCapabilities>,
    pub priority: Option<i64>,
    pub enabled: Option<bool>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateProviderInput {
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub kind: Option<String>,
    pub models: Option<ProviderModels>,
    pub capabilities: Option<ProviderCapabilities>,
    pub priority: Option<i64>,
    pub enabled: Option<bool>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelValidation {
    pub model: String,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModelValidation {
    pub text: Vec<ModelValidation>,
    pub image: Vec<ModelValidation>,
    pub tts: Vec<ModelValidation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConnectionTest {
    pub ok: bool,
    pub provider_id: String,
    pub status: Option<u16>,
    pub latency_ms: u64,
    pub message: String,
    pub models_count: usize,
    pub available_models: Vec<String>,
    pub validation: ProviderModelValidation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JsonSchemaSpec {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderTextRequest {
    pub project_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub system: Option<String>,
    pub prompt: String,
    pub json_schema: Option<JsonSchemaSpec>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAttempt {
    pub provider_id: String,
    pub model: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTextResponse {
    pub text: String,
    pub json: Option<Value>,
    pub provider_id: String,
    pub model: String,
    pub attempts: Vec<ProviderAttempt>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StylePreset {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub prompt_prefix: String,
    pub prompt_suffix: String,
    pub is_builtin: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateStylePresetInput {
    pub name: String,
    pub description: Option<String>,
    pub prompt_prefix: String,
    pub prompt_suffix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateStylePresetInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub prompt_prefix: Option<String>,
    pub prompt_suffix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PromptBuildInput {
    pub project_id: String,
    pub style_preset_id: Option<String>,
    pub description: String,
    pub character_ids: Option<Vec<String>>,
    pub location_id: Option<String>,
    pub extra_instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PromptReference {
    pub id: String,
    pub name: String,
    pub fragment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PromptBuildResult {
    pub prompt: String,
    pub style_preset_id: String,
    pub style_name: String,
    pub characters: Vec<PromptReference>,
    pub location: Option<PromptReference>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceProfile {
    pub id: String,
    pub project_id: Option<String>,
    pub name: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub voice: Option<String>,
    pub language: String,
    pub instructions: Option<String>,
    pub params: Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateVoiceProfileInput {
    pub project_id: Option<String>,
    pub name: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub instructions: Option<String>,
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateVoiceProfileInput {
    pub name: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub instructions: Option<String>,
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoiceOption {
    pub id: String,
    pub label: String,
    pub language: String,
    pub family: String,
    pub model_hint: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TtsSynthesizeInput {
    pub project_id: Option<String>,
    pub provider_id: Option<String>,
    pub voice_profile_id: Option<String>,
    pub model: Option<String>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub instructions: Option<String>,
    pub text: String,
    pub response_format: Option<String>,
    pub speed: Option<f32>,
    #[serde(default)]
    pub phoneme_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TtsSynthesizeResult {
    pub provider_id: String,
    pub model: String,
    pub voice: String,
    pub format: String,
    pub path: String,
    pub relative_path: Option<String>,
    pub duration_ms: i64,
    pub bytes: usize,
    pub cached: bool,
    pub cache_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageBatchInput {
    pub project_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub prompts: Vec<String>,
    pub aspect_ratio: Option<String>,
    pub resolution: Option<String>,
    pub response_format: Option<String>,
    pub input_references: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageGenerationResult {
    pub prompt: String,
    pub provider_id: String,
    pub model: String,
    pub path: String,
    pub relative_path: Option<String>,
    pub mime_type: String,
    pub bytes: usize,
    pub cached: bool,
    pub cache_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageBatchItem {
    pub prompt: String,
    pub ok: bool,
    pub result: Option<ImageGenerationResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageBatchResult {
    pub items: Vec<ImageBatchItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateLocationInput {
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateLocationInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Character {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
    pub voice_profile_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateCharacterInput {
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
    pub voice_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateCharacterInput {
    pub name: Option<String>,
    pub description: Option<String>,
    pub visual_markers: Option<String>,
    pub voice_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateProjectBibleInput {
    pub tone: Option<String>,
    pub era: Option<String>,
    pub palette: Option<String>,
    pub style_preset_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBible {
    pub project: Project,
    pub style_preset: Option<StylePreset>,
    pub characters: Vec<Character>,
    pub locations: Vec<Location>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScriptLine {
    pub id: String,
    pub episode_id: String,
    pub scene_id: Option<String>,
    pub position: i64,
    pub text: String,
    pub speaker_character_id: Option<String>,
    pub speaker_name: Option<String>,
    pub audio_asset_id: Option<String>,
    pub audio_path: Option<String>,
    pub duration_ms: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScriptScene {
    pub id: String,
    pub episode_id: String,
    pub position: i64,
    pub title: String,
    pub description: Option<String>,
    pub image_prompt: Option<String>,
    pub lines: Vec<ScriptLine>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScriptEpisode {
    pub id: String,
    pub project_id: String,
    pub number: i64,
    pub title: String,
    pub summary: Option<String>,
    pub estimated_duration_ms: i64,
    pub scenes: Vec<ScriptScene>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScriptManifest {
    pub project_id: String,
    pub episodes: Vec<ScriptEpisode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ScriptSplitInput {
    pub project_id: String,
    pub text: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateEpisodeInput {
    pub title: Option<String>,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateSceneInput {
    pub episode_id: String,
    pub title: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSceneInput {
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateLineInput {
    pub episode_id: String,
    pub scene_id: Option<String>,
    pub text: String,
    pub speaker_character_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateLineInput {
    pub text: Option<String>,
    pub scene_id: Option<String>,
    pub speaker_character_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RegenerateLineInput {
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardShot {
    pub id: String,
    pub episode_id: String,
    pub scene_id: Option<String>,
    pub scene_title: Option<String>,
    pub position: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub duration_ms: i64,
    pub description: String,
    pub prompt: String,
    pub prompt_hash: String,
    pub image_asset_id: Option<String>,
    pub image_path: Option<String>,
    pub image_generated_prompt_hash: Option<String>,
    pub needs_regeneration: bool,
    pub crop_focus_x: f64,
    pub crop_focus_y: f64,
    pub review_status: String,
    pub review_flags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardResult {
    pub episode_id: String,
    pub total_duration_ms: i64,
    pub image_count: usize,
    pub shots: Vec<StoryboardShot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateShotInput {
    pub description: Option<String>,
    pub prompt: Option<String>,
    pub crop_focus_x: Option<f64>,
    pub crop_focus_y: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RegenerateShotImageInput {
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub input_references: Option<Vec<String>>,
    pub resolution: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub kind: String,
    pub relative_path: String,
    pub path: String,
    pub mime_type: Option<String>,
    pub bytes: Option<i64>,
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub hash: Option<String>,
    pub metadata: Value,
    pub favorite: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportMediaInput {
    pub project_id: String,
    pub source_path: String,
    pub kind: Option<String>,
    pub episode_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MediaPreview {
    pub asset_id: String,
    pub mime_type: String,
    pub data_url: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceGenerateInput {
    pub voice_profile_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub force: Option<bool>,
    pub line_ids: Option<Vec<String>>,
    #[serde(default)]
    pub use_phonetic_llm: Option<bool>,
    #[serde(default)]
    pub phonetic_provider_id: Option<String>,
    #[serde(default)]
    pub phonetic_model: Option<String>,
    #[serde(default)]
    pub phonetic_instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PronunciationRule {
    pub id: String,
    pub project_id: String,
    pub source: String,
    pub replacement: String,
    pub mode: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PronunciationRuleInput {
    pub id: Option<String>,
    pub source: String,
    pub replacement: String,
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppliedPronunciationRule {
    pub source: String,
    pub replacement: String,
    pub mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PronunciationPreview {
    pub original: String,
    pub transformed: String,
    pub applied_rules: Vec<AppliedPronunciationRule>,
    pub candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PronunciationSynthesizePreview {
    pub original: String,
    pub transformed: String,
    pub applied_rules: Vec<AppliedPronunciationRule>,
    pub result: TtsSynthesizeResult,
    pub mime_type: String,
    pub data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceLineOutcome {
    pub line_id: String,
    pub position: i64,
    pub ok: bool,
    pub skipped: bool,
    pub audio_path: Option<String>,
    pub relative_path: Option<String>,
    pub duration_ms: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineTiming {
    pub line_id: String,
    pub position: i64,
    pub text: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub duration_ms: i64,
    pub audio_asset_id: Option<String>,
    pub audio_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeTimings {
    pub episode_id: String,
    pub total_duration_ms: i64,
    pub lines: Vec<LineTiming>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGenerationResult {
    pub episode_id: String,
    pub episode_number: i64,
    pub total: usize,
    pub generated: usize,
    pub skipped: usize,
    pub failed: usize,
    pub items: Vec<VoiceLineOutcome>,
    pub timings: EpisodeTimings,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EpisodeImageRequest {
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub resolution: Option<String>,
    pub input_references: Option<Vec<String>>,
    pub shot_ids: Option<Vec<String>>,
    pub force: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeImageItem {
    pub shot_id: String,
    pub position: i64,
    pub ok: bool,
    pub cached: bool,
    pub relative_path: Option<String>,
    pub path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeImagesResult {
    pub episode_id: String,
    pub episode_number: i64,
    pub total_shots: usize,
    pub requested: usize,
    pub generated: usize,
    pub cached: usize,
    pub failed: usize,
    pub items: Vec<EpisodeImageItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SoundtrackSettings {
    pub episode_id: String,
    pub project_id: String,
    pub mode: String,
    pub asset_id: Option<String>,
    pub loop_music: bool,
    pub ducking: bool,
    pub voice_volume_db: f64,
    pub music_volume_db: f64,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
    pub synth_frequency_hz: i64,
    pub synth_noise_level: f64,
    pub target_lufs: f64,
    pub configured: bool,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSoundtrackInput {
    pub mode: Option<String>,
    pub asset_id: Option<String>,
    pub loop_music: Option<bool>,
    pub ducking: Option<bool>,
    pub voice_volume_db: Option<f64>,
    pub music_volume_db: Option<f64>,
    pub fade_in_ms: Option<i64>,
    pub fade_out_ms: Option<i64>,
    pub synth_frequency_hz: Option<i64>,
    pub synth_noise_level: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SoundtrackPreviewResult {
    pub episode_id: String,
    pub path: String,
    pub relative_path: String,
    pub mime_type: String,
    pub duration_ms: i64,
    pub bytes: usize,
    pub data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SoundtrackMixResult {
    pub episode_id: String,
    pub path: String,
    pub relative_path: String,
    pub duration_ms: i64,
    pub bytes: usize,
    pub integrated_lufs: Option<f64>,
    pub target_lufs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContactSheetCell {
    pub shot_id: String,
    pub position: i64,
    pub row: usize,
    pub column: usize,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub image_asset_id: Option<String>,
    pub image_path: Option<String>,
    pub scene_title: Option<String>,
    pub review_status: String,
    pub review_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContactSheetResult {
    pub episode_id: String,
    pub episode_number: i64,
    pub path: String,
    pub relative_path: String,
    pub width: i64,
    pub height: i64,
    pub columns: usize,
    pub rows: usize,
    pub cell_width: i64,
    pub cell_height: i64,
    pub cells: Vec<ContactSheetCell>,
    pub missing_positions: Vec<i64>,
    pub data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateReviewInput {
    pub status: Option<String>,
    pub flags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalTtsVoice {
    pub id: String,
    pub label: String,
    pub language: String,
    pub quality: String,
    pub license: String,
    pub attribution: Option<String>,
    pub bytes: i64,
    pub url: String,
    pub sha256: String,
    pub config_bytes: i64,
    pub config_url: String,
    pub config_sha256: String,
    pub downloaded: bool,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TextFileSelection {
    pub path: String,
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub date: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderOutputFile {
    pub file_name: String,
    pub relative_path: String,
    pub kind: String,
    pub platform_slug: Option<String>,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StagedUpload {
    pub path: String,
    pub name: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileTransfer {
    pub file_name: String,
    pub data_base64: String,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalVoiceDownloadEvent {
    pub voice_id: String,
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PhoneticRewriteInput {
    pub text: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub instructions: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhoneticRewriteResult {
    pub original: String,
    pub transformed: String,
    pub applied_rules: Vec<AppliedPronunciationRule>,
    pub llm_applied_rules: Vec<String>,
    pub warnings: Vec<String>,
    pub used_llm: bool,
    pub provider_id: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformPreset {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub aspect_ratio: String,
    pub width: i64,
    pub height: i64,
    pub fps: i64,
    pub min_duration_s: i64,
    pub max_duration_s: i64,
    pub safe_zones: Value,
    pub metadata: Value,
    pub video_codec: String,
    pub audio_codec: String,
    pub audio_sample_rate: i64,
    pub bitrate_kbps: i64,
    pub faststart: bool,
    pub is_builtin: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleStyle {
    pub project_id: String,
    pub font_name: String,
    pub font_size: i64,
    pub outline: i64,
    pub margin_v: i64,
    pub bold: bool,
    pub primary_color: String,
    pub outline_color: String,
    pub alignment: i64,
    pub max_chars: i64,
    pub max_lines: i64,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSubtitleStyleInput {
    pub font_name: Option<String>,
    pub font_size: Option<i64>,
    pub outline: Option<i64>,
    pub margin_v: Option<i64>,
    pub bold: Option<bool>,
    pub primary_color: Option<String>,
    pub outline_color: Option<String>,
    pub alignment: Option<i64>,
    pub max_chars: Option<i64>,
    pub max_lines: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleEvent {
    pub index: usize,
    pub line_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    pub ass_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleResult {
    pub episode_id: String,
    pub platform_id: String,
    pub platform_slug: String,
    pub title: String,
    pub path: String,
    pub relative_path: String,
    pub width: i64,
    pub height: i64,
    pub style: SubtitleStyle,
    pub subtitle_template: String,
    pub events: Vec<SubtitleEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AnimationPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub motion_style: String,
    pub transition_style: String,
    pub subtitle_template: String,
    pub overlay_template: String,
    pub is_builtin: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SceneAnimation {
    pub scene_id: String,
    pub scene_title: String,
    pub motion_style: String,
    pub transition_style: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAnimation {
    pub project_id: String,
    pub animation_preset_id: Option<String>,
    pub preset: Option<AnimationPreset>,
    pub scenes: Vec<SceneAnimation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSceneAnimationInput {
    pub scene_id: String,
    pub motion_style: Option<String>,
    pub transition_style: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateProjectAnimationInput {
    pub animation_preset_id: Option<String>,
    pub scenes: Option<Vec<UpdateSceneAnimationInput>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QaCheck {
    pub name: String,
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QaFrame {
    pub time_ms: i64,
    pub path: String,
    pub relative_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderProbe {
    pub duration_ms: i64,
    pub width: i64,
    pub height: i64,
    pub fps: f64,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub bitrate_kbps: i64,
    pub faststart: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderQaReport {
    pub ok: bool,
    pub probe: RenderProbe,
    pub frames: Vec<QaFrame>,
    pub checks: Vec<QaCheck>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderOutput {
    pub episode_id: String,
    pub platform_id: String,
    pub platform_slug: String,
    pub platform_name: String,
    pub path: String,
    pub relative_path: String,
    pub metadata_path: String,
    pub width: i64,
    pub height: i64,
    pub fps: i64,
    pub duration_ms: i64,
    pub bitrate_kbps: i64,
    pub video_codec: String,
    pub audio_codec: String,
    pub faststart: bool,
    pub qa: RenderQaReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderError {
    pub platform_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenderBatchResult {
    pub episode_id: String,
    pub outputs: Vec<RenderOutput>,
    pub errors: Vec<RenderError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RenderInput {
    pub episode_id: String,
    pub platform_preset_ids: Option<Vec<String>>,
    pub include_subtitles: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderPreview {
    pub episode_id: String,
    pub platform_id: String,
    pub mime_type: String,
    pub data_url: String,
    pub bytes: usize,
    pub duration_ms: i64,
}
