use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{io::Write, path::Path};
use uuid::Uuid;

mod human;
mod library;
mod preparation;
mod preview;
pub(crate) use preparation::PreparationWatch;
mod recovery_result;
mod status;

pub fn print_for(value: &Value, json: bool, details: bool, server: &str) -> Result<()> {
    if json {
        return print(value, true, details);
    }
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    let prefix = format!(
        "{} --server {}",
        shell_executable(&exe),
        shell_quote(server)
    );
    let mut display = value.clone();
    if display.get("job").is_some() {
        display["job"]["_command_prefix"] = prefix.into();
    } else if display.get("search").is_some() {
        display["_command_prefix"] = prefix.into();
    }
    print(&display, false, details)
}

fn shell_quote(text: &str) -> String {
    #[cfg(windows)]
    let text = text
        .chars()
        .flat_map(|c| {
            if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
                vec![c, c]
            } else {
                vec![c]
            }
        })
        .collect::<String>();
    #[cfg(not(windows))]
    let text = text.replace('\'', "'\"'\"'");
    format!("'{text}'")
}

fn shell_executable(text: &str) -> String {
    if cfg!(windows) {
        format!("& {}", shell_quote(text))
    } else {
        shell_quote(text)
    }
}

fn search_text(search: &Value) -> String {
    let masks = search["masks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|source| {
            source["value"]
                .as_str()
                .map(escaped)
                .unwrap_or_else(|| format!("file {}", field(source, "name")))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let lists = search["wordlist_ids"].as_array().map_or(0, Vec::len);
    let mode = field(search, "mode");
    if lists > 0 {
        format!(
            "{mode}: {lists} wordlist(s){}",
            if masks.is_empty() {
                String::new()
            } else {
                format!("; {masks}")
            }
        )
    } else {
        masks
    }
}

pub fn escaped(text: &str) -> String {
    text.chars()
        .flat_map(|c| {
            if c.is_control() {
                c.escape_default().collect::<Vec<_>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

fn field(value: &Value, name: &str) -> String {
    match &value[name] {
        Value::Null => "unknown".into(),
        Value::String(text) => escaped(text),
        value => value.to_string(),
    }
}

fn timestamp(value: &Value, name: &str) -> String {
    crate::contract::count(&value[name])
        .and_then(|ms| {
            time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()
        })
        .and_then(|date| {
            date.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| "unknown".into())
}

pub fn print(value: &Value, json: bool, details: bool) -> Result<()> {
    let mut output = std::io::stdout().lock();
    if json {
        writeln!(output, "{}", serde_json::to_string(value)?)?;
    } else if value.get("engine_result").is_some() {
        recovery_result::render(value, details, &mut output)?;
    } else if value.get("job").is_some() {
        job(&value["job"], details, &mut output)?;
        if details {
            resources(&value["system"], &mut output)?;
        }
    } else if value.get("search").is_some() {
        job(value, details, &mut output)?;
    } else if value.get("request").is_some() && value.get("search_candidates").is_some() {
        preview::render(value, details, &mut output)?;
    } else if value.get("resources").is_some() {
        if let Some(ready) = value.get("ready") {
            writeln!(
                output,
                "Ready: {}  API: {}  Engine: {}  Backend: {}",
                field(ready, "ready"),
                field(ready, "version"),
                field(ready, "engine_version"),
                field(ready, "backend")
            )?;
            writeln!(
                output,
                "Available backends: {}",
                value["capabilities"]["engine"]["backends"]
                    .as_array()
                    .map(|a| a
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", "))
                    .unwrap_or_else(|| "unknown".into())
            )?;
        }
        resources(value, &mut output)?;
    } else if library::render(value, details, &mut output)? {
    } else {
        writeln!(output, "{}", serde_json::to_string_pretty(value)?)?;
    }
    Ok(())
}

fn variable_mask_lengths(value: &Value) -> bool {
    value["search"]["increment"] == true
        || value["mask_ranges"].as_array().is_some_and(|ranges| {
            ranges
                .iter()
                .any(|range| range["minimum"] != range["maximum"])
        })
}

fn mask_lengths(value: &Value, output: &mut impl Write) -> Result<()> {
    if variable_mask_lengths(value) {
        writeln!(
            output,
            "Resolved mask ranges (bytes): {}",
            field(value, "mask_ranges")
        )?;
    }
    Ok(())
}

fn job(value: &Value, details: bool, output: &mut impl Write) -> Result<()> {
    preview::conversion(value, details, output)?;
    if details {
        job_details(value, output)
    } else {
        status::job(value, output)
    }
}

fn job_details(value: &Value, output: &mut impl Write) -> Result<()> {
    writeln!(output, "{}  {}", field(value, "id"), field(value, "state"))?;
    writeln!(
        output,
        "Pattern: {}  File: {}",
        search_text(&value["search"]),
        field(value, "filename")
    )?;
    mask_lengths(value, output)?;
    writeln!(output, "Accepted execution: {}", field(value, "execution"))?;
    writeln!(
        output,
        "Created / first started (UTC): {} / {}",
        timestamp(value, "created_at_ms"),
        timestamp(value, "first_started_at_ms")
    )?;
    let progress = &value["progress"];
    writeln!(
        output,
        "Stage: {}  Fresh: {}  Sample (UTC): {}",
        field(progress, "stage"),
        field(progress, "fresh"),
        timestamp(progress, "sample_at_ms")
    )?;
    writeln!(
        output,
        "Candidates: {}/{}  Fraction: {}  Recovered: {}/{}",
        field(progress, "tested_candidates"),
        field(progress, "total_candidates"),
        field(progress, "fraction"),
        field(progress, "recovered_records"),
        field(progress, "total_records")
    )?;
    writeln!(
        output,
        "Latest batch candidate: {}  Hex: {}",
        field(progress, "candidate_text"),
        field(progress, "candidate_hex")
    )?;
    writeln!(
        output,
        "kH/s (engine run average): {}  Candidates/s: {}",
        field(progress, "kh_per_second"),
        field(progress, "candidates_per_second")
    )?;
    writeln!(
        output,
        "Active / search elapsed (s): {} / {}",
        field(value, "total_active_seconds"),
        field(progress, "search_elapsed_seconds")
    )?;
    writeln!(
        output,
        "Estimated full search / remaining (s): {} / {}  Finish (UTC): {}",
        field(progress, "estimated_full_seconds"),
        field(progress, "search_eta_seconds"),
        timestamp(progress, "estimated_finish_at_ms")
    )?;
    writeln!(
        output,
        "Runtime / candidate budget remaining: {} / {}",
        field(progress, "runtime_remaining_seconds"),
        field(progress, "candidate_limit_remaining")
    )?;
    if let Some(attempt) = value["attempts"].as_array().and_then(|items| items.last()) {
        writeln!(
            output,
            "Attempt {}: started {}  search started {}  elapsed {} s  timing complete {}",
            field(attempt, "number"),
            timestamp(attempt, "started_at_ms"),
            timestamp(attempt, "search_started_at_ms"),
            field(attempt, "elapsed_seconds"),
            field(attempt, "timing_complete")
        )?;
    }
    attempt_settings(value, output)?;
    writeln!(
        output,
        "Resume available: {}  {}",
        field(value, "resume_available"),
        field(value, "resume_reason")
    )?;
    if let Some(error) = value["error"].as_str() {
        writeln!(output, "Error: {}", escaped(error))?;
    }
    Ok(())
}

fn attempt_settings(value: &Value, output: &mut impl Write) -> Result<()> {
    if let Some(attempts) = value["attempts"].as_array() {
        for attempt in attempts {
            writeln!(
                output,
                "Attempt {} settings: {}",
                field(attempt, "number"),
                field(attempt, "settings")
            )?;
        }
    }
    if !value["pending_settings"].is_null() {
        writeln!(
            output,
            "Next attempt settings: {}",
            field(value, "pending_settings")
        )?;
    }
    Ok(())
}

fn resources(value: &Value, output: &mut impl Write) -> Result<()> {
    let r = &value["resources"];
    writeln!(
        output,
        "CPU: {}%  RAM used/available/total (bytes): {}/{}/{}  Sample age: {} ms",
        field(r, "cpu_percent"),
        field(r, "memory_used_bytes"),
        field(r, "memory_available_bytes"),
        field(r, "memory_total_bytes"),
        field(value, "sample_age_ms")
    )?;
    writeln!(
        output,
        "Selected GPU: {} ({})",
        field(r, "selected_gpu_pci"),
        field(r, "gpu_mapping")
    )?;
    if let Some(gpus) = r["gpus"].as_array() {
        for gpu in gpus {
            writeln!(
                output,
                "GPU {}: load {}%  VRAM used/total (bytes): {}/{}",
                field(gpu, "pci"),
                field(gpu, "utilization_percent"),
                field(gpu, "memory_used_bytes"),
                field(gpu, "memory_total_bytes")
            )?;
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct ResultEnvelope {
    contract: u32,
    job_id: Uuid,
    engine_result: EngineResult,
}
#[derive(Deserialize)]
struct EngineResult {
    schema: u32,
    recovered: usize,
    total_records: usize,
    matches: Vec<VerifiedMatch>,
}
#[derive(Deserialize)]
struct VerifiedMatch {
    verified: bool,
    password_hex: String,
}

pub fn validate_result(value: &Value, id: Uuid) -> Result<()> {
    let result: ResultEnvelope = serde_json::from_value(value.clone())?;
    ensure!(
        result.contract == 2 && result.job_id == id,
        "Result belongs to a different job or contract"
    );
    let engine = result.engine_result;
    ensure!(
        engine.schema == 2
            && (1..=crate::contract::MAX_RECORDS).contains(&engine.total_records)
            && engine.recovered == engine.matches.len()
            && engine.recovered <= engine.total_records,
        "Invalid verified result counts"
    );
    for found in engine.matches {
        ensure!(
            found.verified && (8..=63).contains(&hex::decode(found.password_hex)?.len()),
            "Result includes an unverified password"
        );
    }
    Ok(())
}

pub fn export(value: &Value, path: &Path) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    ensure!(parent.is_dir(), "Output directory does not exist");
    let bytes = serde_json::to_vec_pretty(value)?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .context("Cannot create output; existing files are never overwritten")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}
