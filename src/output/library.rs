use super::{escaped, field, search_text};
use anyhow::Result;
use serde_json::Value;
use std::io::Write;

pub(super) fn render(value: &Value, details: bool, out: &mut impl Write) -> Result<bool> {
    if value.get("operation").is_some() {
        task(value, details, out)?;
    } else if value.get("samples").is_some() && value.get("search_candidates").is_some() {
        preview(value, out)?;
    } else if let Some(entries) = value["entries"].as_array() {
        for item in entries {
            writeln!(
                out,
                "{}  {}  ({})",
                field(&item["entry"], "id"),
                field(&item["entry"], "name"),
                field(item, "state")
            )?;
        }
    } else if let Some(entries) = value["versions"].as_array() {
        if entries.is_empty() {
            writeln!(out, "No registered wordlists.")?;
        }
        for item in entries {
            manifest(item, out)?;
        }
    } else if value.get("manifest").is_some() {
        manifest(&value["manifest"], out)?;
        substitutions(&value["manifest"]["provenance"]["options"], out)?;
        if let Some(names) = value["references"].as_array() {
            writeln!(out, "Retained references: {}", names.len())?;
        }
        if value.get("path").is_some() {
            writeln!(out, "Server file: {}", field(value, "path"))?;
        }
    } else if let Some(files) = value["files"].as_array() {
        writeln!(out, "Ready files for {}:", field(value, "id"))?;
        for name in files.iter().filter_map(Value::as_str) {
            writeln!(out, "  {}", escaped(name))?;
        }
    } else if value.get("info").is_some() {
        let info = &value["info"];
        let entry = &info["entry"];
        writeln!(out, "{} — {}", field(entry, "id"), field(entry, "name"))?;
        writeln!(
            out,
            "State: {}\n{}\nLicense: {}",
            field(info, "state"),
            field(entry, "description"),
            field(entry, "license")
        )?;
    } else if value.is_null() {
        writeln!(out, "No library task exists.")?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

fn manifest(value: &Value, out: &mut impl Write) -> Result<()> {
    writeln!(
        out,
        "{}  {}  {} lines  {} bytes",
        field(value, "id"),
        field(value, "format"),
        field(value, "lines"),
        field(value, "bytes")
    )?;
    Ok(())
}

fn task(value: &Value, details: bool, out: &mut impl Write) -> Result<()> {
    if !details && value["operation"]["action"] == "prepare" {
        return super::preparation::render(value, out);
    }
    writeln!(
        out,
        "{} · Library {} · {}",
        field(value, "state"),
        field(&value["operation"], "action"),
        field(value, "id")
    )?;
    let resolved = &value["result"]["manifest"]["provenance"]["options"];
    substitutions(
        if resolved.is_object() {
            resolved
        } else {
            &value["operation"]
        },
        out,
    )?;
    if let Some(progress) = value.get("progress").filter(|p| !p.is_null()) {
        writeln!(
            out,
            "{}: {} / {} {}",
            field(progress, "phase"),
            field(progress, "done"),
            field(progress, "total"),
            field(progress, "unit")
        )?;
    }
    if let Some(error) = value["error"].as_str() {
        writeln!(out, "Error: {}", escaped(error))?;
    }
    if value["result"].get("manifest").is_some() {
        manifest(&value["result"]["manifest"], out)?;
    }
    if details {
        writeln!(
            out,
            "Operation: {}",
            escaped(&value["operation"].to_string())
        )?;
    }
    Ok(())
}

fn substitutions(options: &Value, out: &mut impl Write) -> Result<()> {
    if options["leet"] == true {
        writeln!(
            out,
            "Substitutions: leet (a/A=4, e/E=3, i/I=1, o/O=0, s/S=5, t/T=7); originals + combined variant"
        )?;
    } else if let Some(mappings) = options["substitutions"]
        .as_array()
        .filter(|v| !v.is_empty())
    {
        writeln!(
            out,
            "Substitutions: {}; originals + combined variant",
            serde_json::to_string(mappings)?
        )?;
    }
    Ok(())
}

fn preview(value: &Value, out: &mut impl Write) -> Result<()> {
    writeln!(out, "Search: {}", search_text(&value["request"]["search"]))?;
    writeln!(
        out,
        "Raw positions: {}  Valid passwords: {}  Remaining: {}",
        field(value, "raw_candidates"),
        field(value, "valid_candidates"),
        field(value, "search_candidates")
    )?;
    writeln!(
        out,
        "Backend: {}  Batch: {}",
        field(&value["execution"], "backend"),
        field(&value["execution"], "batch_size")
    )?;
    if let Some(ranges) = value["mask_ranges"].as_array() {
        for (index, range) in ranges.iter().enumerate() {
            writeln!(
                out,
                "Mask {}: {}–{} bytes",
                index + 1,
                field(range, "minimum"),
                field(range, "maximum")
            )?;
        }
    }
    if let Some(samples) = value["samples"].as_array() {
        for sample in samples {
            writeln!(
                out,
                "  {}  {}  (hex {})",
                field(sample, "position"),
                field(sample, "text"),
                field(sample, "hex")
            )?;
        }
    }
    Ok(())
}
