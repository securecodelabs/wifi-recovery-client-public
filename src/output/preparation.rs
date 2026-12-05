use super::{escaped, field, human};
use anyhow::Result;
use serde_json::{Value, json};
use std::io::Write;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(crate) struct PreparationWatch {
    previous: Option<Value>,
}

impl PreparationWatch {
    pub(crate) fn render(&mut self, value: &Value, out: &mut impl Write) -> Result<()> {
        let progress = &value["progress"];
        let key = json!([
            value["state"],
            value["error"],
            progress["phase"],
            progress["unit"],
            progress["done"],
            progress["total"],
            progress["entries"]
        ]);
        if self.previous.is_none() {
            heading(value, out)?;
        }
        if self.previous.as_ref() != Some(&key) || value["state"] != "running" {
            body(value, out)?;
        }
        self.previous = Some(key);
        Ok(())
    }
}

pub(super) fn render(value: &Value, out: &mut impl Write) -> Result<()> {
    heading(value, out)?;
    body(value, out)
}

fn heading(value: &Value, out: &mut impl Write) -> Result<()> {
    let options = &value["operation"];
    let cases = options["case"]
        .as_array()
        .map(|values| {
            values
                .iter()
                .map(|case| match case.as_str() {
                    Some("original") => "original case".into(),
                    Some("lower") => "lowercase".into(),
                    Some("capitalize") => "capitalized".into(),
                    Some("upper") => "uppercase".into(),
                    Some(other) => escaped(other),
                    None => "unknown".into(),
                })
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .unwrap_or_else(|| "unknown case".into());
    let transliteration = match options["transliteration"].as_str() {
        Some("original") => "native only".into(),
        Some("ascii") => "ASCII only".into(),
        Some("both") => "native + ASCII".into(),
        _ => field(options, "transliteration"),
    };
    let substitutions = if options["leet"] == true {
        "leet"
    } else if options["substitutions"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
    {
        "custom substitutions"
    } else {
        "none"
    };
    let cap = match &options["max_word_bytes"] {
        Value::Null => "no limit".into(),
        value => value
            .as_u64()
            .map(grouped)
            .unwrap_or_else(|| "unknown".into()),
    };
    writeln!(out, "Wordlist preparation · {}", field(value, "state"))?;
    writeln!(
        out,
        "Task: {}\nSource: {}",
        field(value, "id"),
        field(options, "catalog_id")
    )?;
    writeln!(
        out,
        "Options: {cases} · {transliteration} · {substitutions}\nMax word bytes: {cap}\n"
    )?;
    Ok(())
}

fn body(value: &Value, out: &mut impl Write) -> Result<()> {
    let state = value["state"].as_str();
    let mut line = match state {
        Some("running") => progress_line(&value["progress"]),
        Some("completed") => "Completed".into(),
        Some("failed") => "Failed".into(),
        Some("cancelled") => "Cancelled".into(),
        Some("interrupted") => "Interrupted".into(),
        _ => format!("State: {}", field(value, "state")),
    };
    if let Some(ms) = elapsed_ms(value) {
        line.push_str(&format!(
            " · Elapsed: {}",
            human::duration(ms as f64 / 1000.0)
        ));
    }
    writeln!(out, "{line}")?;
    if let Some(error) = value["error"].as_str() {
        writeln!(out, "Error: {}", escaped(error))?;
    }
    if state == Some("completed") {
        summary(&value["result"]["manifest"], out)?;
    }
    Ok(())
}

fn elapsed_ms(value: &Value) -> Option<u64> {
    crate::contract::count(&value["updated_at_ms"])?
        .checked_sub(crate::contract::count(&value["created_at_ms"])?)
}

fn summary(manifest: &Value, out: &mut impl Write) -> Result<()> {
    let mut fields = Vec::new();
    if let Some(lines) = manifest["lines"].as_u64() {
        fields.push(format!("Unique words: {}", grouped(lines)));
    }
    if let Some(bytes) = manifest["bytes"].as_u64() {
        fields.push(format!("Size: {}", size(bytes)));
    }
    if !fields.is_empty() {
        writeln!(out, "{}", fields.join(" · "))?;
    }
    if let Some(id) = manifest["id"].as_str() {
        writeln!(out, "Wordlist ID: {}", escaped(id))?;
    }
    Ok(())
}

fn progress_line(progress: &Value) -> String {
    match progress["phase"].as_str() {
        None | Some("Waiting") => "Starting preparation".into(),
        Some("Finalize preparation") => "Finalizing preparation".into(),
        Some("Prepare dictionary forms") => {
            let mut line = percent(&progress["entries"])
                .map(|p| format!("Preparing entries: {p}"))
                .unwrap_or_else(|| "Preparing forms".into());
            if let Some(done) = progress["done"].as_u64() {
                line.push_str(&format!(" · {} forms", grouped(done)));
            }
            line
        }
        Some("Register wordlist") => registration(progress),
        Some(phase) => {
            let mut line = escaped(phase);
            if let Some(done) = progress["done"].as_u64() {
                line.push_str(&format!(": {}", grouped(done)));
                if let Some(unit) = progress["unit"].as_str() {
                    line.push_str(&format!(" {}", escaped(unit)));
                }
            }
            line
        }
    }
}

fn registration(progress: &Value) -> String {
    let done = progress["done"].as_u64();
    let total = progress["total"].as_u64();
    if total.is_some_and(|total| total > 0) && done == total {
        return "Finalizing wordlist".into();
    }
    let mut line = "Saving wordlist".to_owned();
    if let Some(p) = percent(progress) {
        line.push_str(&format!(": {p}"));
    }
    if let Some(done) = done {
        line.push_str(&format!(" · {}", size(done)));
        if let Some(total) = total.filter(|total| *total > 0 && done <= *total) {
            line.push_str(&format!(" / {}", size(total)));
        }
    }
    line
}

fn percent(value: &Value) -> Option<String> {
    let done = value["done"].as_u64()?;
    let total = value["total"].as_u64()?;
    if total == 0 || done > total {
        return None;
    }
    let tenths = u128::from(done) * 1000 / u128::from(total);
    Some(format!("{}.{:01}%", tenths / 10, tenths % 10))
}

fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::new();
    for (index, c) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(c);
    }
    result
}

fn size(value: u64) -> String {
    for (scale, unit) in [
        (1_000_000_000_000_u64, "TB"),
        (1_000_000_000, "GB"),
        (1_000_000, "MB"),
        (1000, "kB"),
    ] {
        if value >= scale {
            let tenths = u128::from(value) * 10 / u128::from(scale);
            return format!("{}.{} {unit}", grouped((tenths / 10) as u64), tenths % 10);
        }
    }
    format!("{value} B")
}
