use super::{escaped, field, human, timestamp};
use anyhow::{Context, Result};
use serde_json::Value;
use std::io::Write;

fn row(output: &mut impl Write, label: &str, value: impl std::fmt::Display) -> Result<()> {
    writeln!(output, "{label:<14}{value}")?;
    Ok(())
}

// Render the authoritative bytes, rather than a potentially ambiguous display field.
fn bytes_text(value: &Value) -> Result<String> {
    let encoded = value.as_str().context("Missing result bytes")?;
    let bytes = hex::decode(encoded).context("Invalid result bytes")?;
    Ok(match std::str::from_utf8(&bytes) {
        Ok(text) => format!("{text:?}"),
        Err(_) => format!("hex:{} (non-UTF-8)", hex::encode(bytes)),
    })
}

fn network(found: &Value) -> Result<String> {
    if found["ssid_hex"].is_string() {
        bytes_text(&found["ssid_hex"])
    } else {
        Ok(found["ssid_display"]
            .as_str()
            .map(|text| format!("{text:?}"))
            .unwrap_or_else(|| "unknown".into()))
    }
}

pub(super) fn render(value: &Value, details: bool, output: &mut impl Write) -> Result<()> {
    let engine = &value["engine_result"];
    let matches = engine["matches"].as_array().context("Missing matches")?;
    // Decode before writing so malformed byte fields never leave a partial report.
    let displayed = matches
        .iter()
        .map(|found| Ok((network(found)?, bytes_text(&found["password_hex"])?)))
        .collect::<Result<Vec<_>>>()?;
    let state = value["state"]
        .as_str()
        .or_else(|| engine["status"].as_str())
        .unwrap_or("result");
    let id = field(value, "job_id");
    let id = if details {
        id
    } else {
        id.chars().take(8).collect()
    };
    writeln!(
        output,
        "{} · Job {id}\n",
        escaped(&state.replace('_', " ").to_uppercase())
    )?;
    row(
        output,
        "Recovered",
        format!(
            "{} of {} records",
            field(engine, "recovered"),
            field(engine, "total_records")
        ),
    )?;
    summary(engine, output)?;
    if details {
        diagnostics(engine, output)?;
    }
    if matches.is_empty() {
        writeln!(output, "\nNo passwords recovered.")?;
    }
    for (index, (found, (network, password))) in matches.iter().zip(displayed).enumerate() {
        writeln!(output)?;
        if matches.len() > 1 {
            writeln!(output, "Match {} of {}", index + 1, matches.len())?;
        }
        row(output, "Network", network)?;
        if found["bssid"].is_string() {
            row(output, "BSSID", field(found, "bssid"))?;
        }
        row(output, "Password", password)?;
        row(
            output,
            "Verified",
            if found["verified"] == true {
                "Yes"
            } else {
                "No"
            },
        )?;
        if details {
            match_details(found, output)?;
        }
    }
    Ok(())
}

fn summary(engine: &Value, output: &mut impl Write) -> Result<()> {
    if let Some(seconds) = human::number(&engine["telemetry"]["elapsed_seconds"]) {
        row(output, "Run time", human::duration(seconds))?;
    }
    if let (Some(tested), Some(total)) = (
        crate::contract::count(&engine["tested_candidates"]),
        crate::contract::count(&engine["total_candidates"]),
    ) && total > 0
        && tested <= total
    {
        row(
            output,
            "Search",
            format!("{:.1}% tested", tested as f64 / total as f64 * 100.0),
        )?;
    }
    Ok(())
}

fn diagnostics(engine: &Value, output: &mut impl Write) -> Result<()> {
    for (label, key) in [
        ("Engine", "version"),
        ("Engine job", "job_id"),
        ("Tested", "tested_candidates"),
        ("Total", "total_candidates"),
        ("Next offset", "next_candidate"),
    ] {
        if !engine[key].is_null() {
            row(output, label, field(engine, key))?;
        }
    }
    if !engine["telemetry"]["run_started_at_ms"].is_null() {
        row(
            output,
            "Started (UTC)",
            timestamp(&engine["telemetry"], "run_started_at_ms"),
        )?;
    }
    for (label, value, key) in [
        ("Backend", &engine["hardware"], "backend"),
        ("Device", &engine["hardware"]["device"], "name"),
    ] {
        if !value[key].is_null() {
            row(output, label, field(value, key))?;
        }
    }
    Ok(())
}

fn match_details(found: &Value, output: &mut impl Write) -> Result<()> {
    for (label, key) in [
        ("Password hex", "password_hex"),
        ("SSID hex", "ssid_hex"),
        ("Client", "client"),
        ("Record", "record_id"),
        ("Input line", "line"),
        ("Record type", "type"),
    ] {
        if !found[key].is_null() {
            row(output, label, field(found, key))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
