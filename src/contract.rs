use serde::{Deserialize, Serialize};
use uuid::Uuid;

// Same bounds as engine admission and the API's result reader.
pub const MAX_RECORDS: usize = 100_000;
pub const RESULT_LIMIT: usize = 128 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub mode: Mode,
    pub wordlist_ids: Vec<String>,
    pub wordlist_format: Option<String>,
    pub masks: Vec<Mask>,
    pub charsets: [Option<String>; 4],
    pub increment: bool,
    pub increment_min: Option<u8>,
    pub increment_max: Option<u8>,
    pub candidate_offset: String,
    pub candidate_limit: String,
    pub time_limit_seconds: String,
    pub nonce_error_corrections: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Wordlist,
    Mask,
    Append,
    Prepend,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mask {
    Mask { value: String },
    File { name: String },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub backend: String,
    pub cpu_threads: Option<u32>,
    pub device_index: Option<u32>,
    pub batch_size: Option<u32>,
    pub workgroup_size: Option<u32>,
    pub pbkdf2_chunk_size: Option<u32>,
    pub progress_interval_seconds: Option<u32>,
    pub kernel_file: Option<String>,
    pub allow_software_vulkan: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct Settings {
    pub execution: Execution,
    #[serde(deserialize_with = "decimal")]
    pub candidate_limit: u64,
    #[serde(deserialize_with = "decimal")]
    pub time_limit_seconds: u64,
}

#[derive(Debug, Deserialize)]
pub struct Artifact {
    pub sha256: String,
    #[serde(deserialize_with = "decimal")]
    pub bytes: u64,
}

pub fn count(value: &serde_json::Value) -> Option<u64> {
    let text = value.as_str()?;
    if text.is_empty()
        || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

pub(crate) fn decimal<'de, D: serde::Deserializer<'de>>(input: D) -> Result<u64, D::Error> {
    let value = String::deserialize(input)?;
    count(&value.into())
        .ok_or_else(|| serde::de::Error::custom("Expected a canonical u64 decimal string"))
}

fn maybe_decimal<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<u64>, D::Error> {
    Option::<String>::deserialize(input)?
        .map(|s| {
            count(&s.into())
                .ok_or_else(|| serde::de::Error::custom("Expected a canonical u64 decimal string"))
        })
        .transpose()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Stopping,
    Stopped,
    Interrupted,
    LimitReached,
    Recovered,
    Exhausted,
    Failed,
}

impl JobState {
    pub fn watch_exit(&self) -> Option<u8> {
        match self {
            Self::Queued | Self::Running | Self::Stopping => None,
            Self::Recovered => Some(0),
            Self::Exhausted => Some(10),
            Self::Stopped => Some(11),
            Self::LimitReached => Some(12),
            Self::Failed => Some(13),
            Self::Interrupted => Some(14),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct MaskRange {
    pub minimum: u8,
    pub maximum: u8,
}

#[derive(Debug, Deserialize)]
pub struct JobReply {
    #[serde(default)]
    pub conversion: Option<crate::conversion::Summary>,
    pub id: Uuid,
    pub state: JobState,
    pub search: Search,
    pub mask_ranges: Vec<MaskRange>,
    pub execution: Execution,
    pub pending_settings: Option<Settings>,
    pub artifacts: std::collections::BTreeMap<String, Artifact>,
    pub filename: String,
    pub input_sha256: String,
    #[serde(deserialize_with = "decimal")]
    pub input_bytes: u64,
    #[serde(deserialize_with = "decimal")]
    pub created_at_ms: u64,
    #[serde(deserialize_with = "decimal")]
    pub updated_at_ms: u64,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub first_started_at_ms: Option<u64>,
    pub total_active_seconds: f64,
    pub attempts: Vec<Attempt>,
    pub progress: Progress,
    pub error: Option<String>,
    pub resume_available: bool,
    pub resume_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Attempt {
    pub settings: Settings,
    pub number: u32,
    #[serde(deserialize_with = "decimal")]
    pub started_at_ms: u64,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub finished_at_ms: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub search_started_at_ms: Option<u64>,
    pub elapsed_seconds: f64,
    pub timing_complete: bool,
    pub outcome: JobState,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub engine_run_at_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Progress {
    pub stage: String,
    pub fresh: bool,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub sample_at_ms: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub rate_sample_at_ms: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub estimate_sample_at_ms: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub tested_candidates: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub total_candidates: Option<u64>,
    pub fraction: Option<f64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub recovered_records: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub total_records: Option<u64>,
    pub candidate_hex: Option<String>,
    pub candidate_text: Option<String>,
    pub candidates_per_second: Option<f64>,
    pub kh_per_second: Option<f64>,
    pub speed_basis: String,
    pub search_elapsed_seconds: Option<f64>,
    pub estimated_full_seconds: Option<f64>,
    pub search_eta_seconds: Option<f64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub estimated_finish_at_ms: Option<u64>,
    pub runtime_remaining_seconds: Option<f64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub candidate_limit_remaining: Option<u64>,
}

pub fn job(value: &serde_json::Value) -> anyhow::Result<JobReply> {
    let reply: JobReply = serde_json::from_value(value.clone())?;
    crate::conversion::validate(value)?;
    for number in [
        &reply.search.candidate_offset,
        &reply.search.candidate_limit,
        &reply.search.time_limit_seconds,
    ] {
        anyhow::ensure!(
            count(&number.clone().into()).is_some(),
            "Invalid search counter"
        );
    }
    Ok(reply)
}

pub fn job_for(value: &serde_json::Value, id: Uuid) -> anyhow::Result<JobReply> {
    let reply = job(value)?;
    anyhow::ensure!(reply.id == id, "API returned a different job");
    Ok(reply)
}

pub fn validate_jobs(value: &serde_json::Value) -> anyhow::Result<()> {
    if value.get("search").is_some() {
        job(value)?;
    }
    if let Some(jobs) = value.get("jobs") {
        let jobs = jobs
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("API jobs field is not an array"))?;
        for entry in jobs {
            job(entry)?;
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
pub struct SystemReply {
    pub contract: u32,
    #[serde(deserialize_with = "decimal")]
    pub sample_age_ms: u64,
    pub source: String,
    pub resources: Resources,
}

#[derive(Debug, Deserialize)]
pub struct Resources {
    #[serde(deserialize_with = "decimal")]
    pub sampled_at_ms: u64,
    pub cpu_percent: Option<f64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub memory_total_bytes: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub memory_available_bytes: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub memory_used_bytes: Option<u64>,
    pub gpus: Vec<Gpu>,
    pub selected_gpu_pci: Option<String>,
    pub gpu_mapping: String,
}

#[derive(Debug, Deserialize)]
pub struct Gpu {
    pub pci: String,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub utilization_percent: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub memory_used_bytes: Option<u64>,
    #[serde(default, deserialize_with = "maybe_decimal")]
    pub memory_total_bytes: Option<u64>,
}

pub fn system(value: &serde_json::Value) -> anyhow::Result<SystemReply> {
    let reply: SystemReply = serde_json::from_value(value.clone())?;
    anyhow::ensure!(reply.contract == 2, "Unsupported API contract");
    Ok(reply)
}
