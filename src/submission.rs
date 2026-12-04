use crate::args::{Request, Source};
use anyhow::{Context, Result, ensure};
use reqwest::multipart::{Form, Part};
use serde_json::{Value, json};
use std::path::Path;

pub async fn check_inputs(request: &Request, hashes: Option<&Path>) -> Result<()> {
    let conversion = request.conversion.normalized()?;
    ensure!(
        hashes.is_some() || conversion.is_none(),
        "Conversion options require an input file"
    );
    if let Some(path) = hashes {
        let metadata = tokio::fs::metadata(path).await?;
        ensure!(
            metadata.is_file() && metadata.len() > 0 && metadata.len() <= 256 * 1024 * 1024,
            "Input must be a regular file containing 1 byte to 256 MiB"
        );
    }
    for path in request
        .search
        .mask_file
        .iter()
        .chain(request.kernel_file.iter())
    {
        let metadata = tokio::fs::metadata(path).await?;
        ensure!(
            metadata.is_file() && metadata.len() > 0 && metadata.len() <= 1024 * 1024,
            "Mask/kernel input must be a regular file containing 1 byte to 1 MiB"
        );
    }
    Ok(())
}

pub async fn form(request: &Request, hashes: Option<&Path>, limits: &Value) -> Result<Form> {
    let search = &request.search;
    ensure!(
        search.sources.len() == search.mask.len() + search.mask_file.len(),
        "Mask source order was not initialized"
    );
    let mut form = Form::new();
    let mut masks = Vec::new();
    for (index, source) in search.sources.iter().enumerate() {
        match source {
            Source::Mask(value) => masks.push(json!({"kind":"mask","value":value})),
            Source::File(path) => {
                let name = format!("mask-{index:04}.txt");
                form = form.part(
                    format!("mask:{name}"),
                    file(path, limit(limits, "mask_bytes")?).await?,
                );
                masks.push(json!({"kind":"file","name":name}));
            }
        }
    }
    let mut execution = serde_json::to_value(&request.execution)?;
    if let Some(path) = &request.kernel_file {
        execution["kernel_file"] = "override".into();
        form = form.part(
            "kernel:override",
            file(path, limit(limits, "kernel_bytes")?).await?,
        );
    }
    if let Some(path) = hashes {
        form = form.part(
            "file",
            file(
                path,
                limit(limits, "hash_bytes")?.max(limit(limits, "capture_bytes")?),
            )
            .await?,
        );
    }
    let mut metadata = json!({"execution":execution,"search":{
        "mode":search.mode,"wordlist_ids":search.wordlist_id,"wordlist_format":search.wordlist_format,
        "masks":masks,"charsets":[search.charset1,search.charset2,search.charset3,search.charset4],
        "increment":search.increment,"increment_min":search.increment_min,"increment_max":search.increment_max,
        "candidate_offset":search.candidate_offset.to_string(),"candidate_limit":search.candidate_limit.to_string(),
        "time_limit_seconds":search.time_limit.to_string(),"nonce_error_corrections":search.nonce_error_corrections,
    }});
    if let Some(conversion) = request.conversion.normalized()? {
        metadata["conversion"] = serde_json::to_value(conversion)?;
    }
    Ok(form.text("metadata", serde_json::to_string(&metadata)?))
}

fn limit(limits: &Value, key: &str) -> Result<u64> {
    crate::contract::count(&limits[key]).context("Missing or invalid server upload limit")
}

async fn file(path: &Path, limit: u64) -> Result<Part> {
    let opened = tokio::fs::File::open(path)
        .await
        .with_context(|| format!("Cannot open {}", path.display()))?;
    let metadata = opened.metadata().await?;
    ensure!(
        metadata.is_file() && metadata.len() > 0 && metadata.len() <= limit,
        "{} must be a regular file containing 1..{limit} bytes",
        path.display()
    );
    let name = path
        .file_name()
        .context("Missing filename")?
        .to_string_lossy()
        .into_owned();
    let body = reqwest::Body::wrap_stream(tokio_util::io::ReaderStream::new(opened));
    Ok(Part::stream_with_length(body, metadata.len())
        .file_name(name)
        .mime_str("application/octet-stream")?)
}
