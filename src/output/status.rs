use super::{escaped, field, human};
use anyhow::Result;
use serde_json::Value;
use std::io::Write;

fn row(output: &mut impl Write, label: &str, value: impl std::fmt::Display) -> Result<()> {
    writeln!(output, "{label:<11}{value}")?;
    Ok(())
}

pub(super) fn job(value: &Value, output: &mut impl Write) -> Result<()> {
    let now = time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000;
    render(value, output, u64::try_from(now).unwrap_or(0))
}

fn render(value: &Value, output: &mut impl Write, now: u64) -> Result<()> {
    let state = value["state"].as_str().unwrap_or("unknown");
    let id: String = field(value, "id").chars().take(8).collect();
    writeln!(
        output,
        "{} · Job {id}",
        escaped(&state.replace('_', " ").to_uppercase())
    )?;
    if let Some(error) = value["error"].as_str() {
        row(output, "Error", escaped(error))?;
    }
    writeln!(output)?;
    row(output, "File", field(value, "filename"))?;
    row(output, "Pattern", field(&value["search"], "pattern"))?;
    stage(value, output)?;
    if value["search"]["increment"].as_bool() == Some(true) {
        row(
            output,
            "Lengths",
            format!(
                "{}–{} bytes (incremental)",
                field(&value["search"], "increment_min"),
                field(&value["search"], "increment_max")
            ),
        )?;
    }
    writeln!(output)?;
    progress(value, output)?;
    timing(value, output, now)?;
    limits(value, output)?;
    if let Some(candidate) = value["progress"]["candidate_text"].as_str() {
        writeln!(output, "\nLatest batch candidate: {}", escaped(candidate))?;
    }
    next_action(value, output)?;
    Ok(())
}

fn stage(value: &Value, output: &mut impl Write) -> Result<()> {
    if value["state"] != "running" {
        return Ok(());
    }
    let label = match value["progress"]["stage"].as_str() {
        Some("loading_sources") => "Loading candidates",
        Some("restoring_position") => "Restoring progress",
        Some("initializing_device") => "Initializing device",
        _ => return Ok(()),
    };
    row(output, "Stage", label)
}

fn progress(value: &Value, output: &mut impl Write) -> Result<()> {
    let p = &value["progress"];
    let fraction = human::number(&p["fraction"]).filter(|n| *n <= 1.0);
    let progress = fraction
        .map(|n| format!("{:.1}% complete", n * 100.0))
        .unwrap_or_else(|| "Waiting for progress".into());
    row(output, "Progress", progress)?;
    if let (Some(found), Some(total)) =
        (p["recovered_records"].as_u64(), p["total_records"].as_u64())
    {
        row(output, "Recovered", format!("{found} of {total}"))?;
    }
    Ok(())
}

fn timing(value: &Value, output: &mut impl Write, now: u64) -> Result<()> {
    let p = &value["progress"];
    let running = value["state"] == "running";
    let fresh = running && p["fresh"] == true;
    if fresh {
        let speed = human::number(&p["candidates_per_second"])
            .map(|n| format!("{} candidates/s average", human::compact(n)))
            .unwrap_or_else(|| "Calculating...".into());
        row(output, "Speed", speed)?;
    }
    if let Some(elapsed) = human::number(&value["total_active_seconds"]) {
        row(output, "Elapsed", human::duration(elapsed))?;
    }
    if fresh {
        let eta = human::number(&p["search_eta_seconds"])
            .map(|n| format!("~{}", human::duration(n)))
            .unwrap_or_else(|| "Calculating...".into());
        row(output, "Remaining", eta)?;
        if let Some(end) = human::finish(&p["estimated_finish_at_ms"]) {
            row(output, "Est. end", end)?;
        }
    } else if running {
        let message = p["sample_at_ms"]
            .as_u64()
            .map(|at| {
                format!(
                    "Updates delayed — last received {} ago",
                    human::duration(now.saturating_sub(at) as f64 / 1000.0)
                )
            })
            .unwrap_or_else(|| "Waiting for first update".into());
        row(output, "Updates", message)?;
    }
    Ok(())
}

fn limits(value: &Value, output: &mut impl Write) -> Result<()> {
    let search = &value["search"];
    let p = &value["progress"];
    let fresh = value["state"] == "running" && p["fresh"] == true;
    let mut limits = Vec::new();
    if let Some(seconds) = search["runtime_seconds"].as_u64().filter(|n| *n > 0) {
        let mut text = format!("{} runtime", human::duration(seconds as f64));
        if let Some(remaining) = human::number(&p["runtime_remaining_seconds"]).filter(|_| fresh) {
            text.push_str(&format!(" ({} left)", human::duration(remaining)));
        }
        limits.push(text);
    }
    if let Some(count) = search["candidate_limit"].as_u64().filter(|n| *n > 0) {
        let mut text = format!("{} candidates", human::compact(count as f64));
        if let Some(remaining) = p["candidate_limit_remaining"].as_u64().filter(|_| fresh) {
            text.push_str(&format!(" ({} left)", human::compact(remaining as f64)));
        }
        limits.push(text);
    }
    if !limits.is_empty() {
        row(output, "Limits", limits.join("; "))?;
    }
    Ok(())
}

fn next_action(value: &Value, output: &mut impl Write) -> Result<()> {
    match value["state"].as_str().unwrap_or("") {
        "stopped" | "interrupted" | "limit_reached" => {
            if value["resume_available"] == true {
                row(
                    output,
                    "Resume",
                    format!("wifi-recovery-client resume {}", field(value, "id")),
                )?;
            } else {
                row(
                    output,
                    "Resume",
                    format!("Unavailable: {}", field(value, "resume_reason")),
                )?;
            }
        }
        "recovered" => row(
            output,
            "Next",
            format!("wifi-recovery-client result {}", field(value, "id")),
        )?,
        "failed" => row(
            output,
            "Details",
            format!(
                "wifi-recovery-client status {} --details",
                field(value, "id")
            ),
        )?,
        "exhausted" => row(
            output,
            "Outcome",
            "Search finished; no candidates remaining",
        )?,
        _ => (),
    }
    Ok(())
}

#[cfg(test)]
mod tests;
