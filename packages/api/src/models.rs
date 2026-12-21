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
    pub piper: BinaryInfo,
    pub h264_encoders: Vec<String>,
    pub hardware_encoders: H264Encoders,
    pub ready: bool,
    pub errors: Vec<String>,
}
