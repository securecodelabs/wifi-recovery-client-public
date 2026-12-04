use super::{escaped, field, search_text};
use anyhow::Result;
use serde_json::Value;
use std::io::Write;

pub(super) fn render(value: &Value, details: bool, output: &mut impl Write) -> Result<()> {
    if details {
        writeln!(output, "{}", serde_json::to_string_pretty(value)?)?;
        return Ok(());
    }
    writeln!(
        output,
        "Preview: {}",
        search_text(&value["request"]["search"])
    )?;
    writeln!(
        output,
        "Candidates: {} to search · {} valid · {} raw",
        field(value, "search_candidates"),
        field(value, "valid_candidates"),
        field(value, "raw_candidates")
    )?;
    if let Some(input) = value.get("input") {
        writeln!(
            output,
            "Input: {} record(s) · {} duplicate(s)",
            field(input, "record_count"),
            field(input, "duplicates")
        )?;
    }
    conversion(value, false, output)?;
    if let Some(samples) = value["samples"].as_array() {
        let samples = samples
            .iter()
            .take(5)
            .map(|sample| {
                sample["text"]
                    .as_str()
                    .map(escaped)
                    .unwrap_or_else(|| format!("hex:{}", field(sample, "hex")))
            })
            .collect::<Vec<_>>()
            .join(", ");
        if !samples.is_empty() {
            writeln!(output, "Samples: {samples}")?;
        }
    }
    Ok(())
}

pub(super) fn conversion(value: &Value, details: bool, output: &mut impl Write) -> Result<()> {
    let Some(summary) = value.get("conversion").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    crate::conversion::validate(value)?;
    writeln!(
        output,
        "Converted {}: {} record(s) · skipped packets {}, unpaired M2 {}, duplicates {}",
        field(summary, "format").to_uppercase(),
        field(summary, "exported_records"),
        field(&summary["warnings"], "skipped_packets"),
        field(&summary["warnings"], "skipped_m2"),
        field(&summary["warnings"], "duplicate_exports")
    )?;
    if details {
        writeln!(output, "Conversion: {}", serde_json::to_string(summary)?)?;
    }
    Ok(())
}
