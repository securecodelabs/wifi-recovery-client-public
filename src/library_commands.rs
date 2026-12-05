use crate::{api::Api, args::Wordlists, output};
use anyhow::{Result, ensure};
use reqwest::Method;
use serde_json::{Value, json};

fn component(text: &str) -> Result<&str> {
    ensure!(
        !text.is_empty()
            && text.len() <= 120
            && text
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "Invalid catalog or wordlist ID"
    );
    Ok(text)
}

pub async fn run(
    api: &Api,
    command: Wordlists,
    json: bool,
    details: bool,
    interval: f64,
) -> Result<u8> {
    if matches!(command, Wordlists::Task { watch: true }) {
        return tokio::select! {
            result = watch(api, json, details, interval) => result,
            _ = tokio::signal::ctrl_c() => Ok(130),
        };
    }
    let value = match command {
        Wordlists::Catalog { catalog_id: None } => api.get("v2/library/catalog").await?,
        Wordlists::Catalog {
            catalog_id: Some(id),
        } => {
            api.get(&format!("v2/library/catalog/{}", component(&id)?))
                .await?
        }
        Wordlists::Files { catalog_id } => {
            api.get(&format!(
                "v2/library/catalog/{}/files",
                component(&catalog_id)?
            ))
            .await?
        }
        Wordlists::List => api.get("v2/library/wordlists").await?,
        Wordlists::Info { id } => {
            api.get(&format!("v2/library/wordlists/{}", component(&id)?))
                .await?
        }
        Wordlists::Task { .. } => api.get("v2/library/task").await?,
        Wordlists::Cancel { id } => {
            api.request(Method::POST, &format!("v2/library/tasks/{id}/cancel"), None)
                .await?
        }
        operation => {
            api.request(
                Method::POST,
                "v2/library/tasks",
                Some(operation_body(operation)?),
            )
            .await?
        }
    };
    output::print_for(&value, json, details, api.server())?;
    Ok(0)
}

fn operation_body(operation: Wordlists) -> Result<Value> {
    Ok(match operation {
        Wordlists::Download { catalog_id } => json!({"action":"download","catalog_id":catalog_id}),
        Wordlists::Unpack { catalog_id } => json!({"action":"unpack","catalog_id":catalog_id}),
        Wordlists::Register {
            catalog_id,
            file,
            wordlist_format,
        } => {
            json!({"action":"register","catalog_id":catalog_id,"file":file,"format":wordlist_format})
        }
        Wordlists::Prepare {
            catalog_id,
            case,
            transliteration,
            max_word_bytes,
            leet,
            substitute,
        } => {
            json!({"action":"prepare","catalog_id":catalog_id,"case":case,"transliteration":transliteration,"max_word_bytes":max_word_bytes,"leet":leet,"substitutions":substitute})
        }
        Wordlists::Delete { id, yes } => {
            ensure!(yes, "Deletion requires --yes");
            json!({"action":"delete","wordlist_id":id})
        }
        _ => anyhow::bail!("Not a library operation"),
    })
}

async fn watch(api: &Api, json: bool, details: bool, interval: f64) -> Result<u8> {
    let mut id = None;
    let mut preparation = output::PreparationWatch::default();
    loop {
        let value = api.get("v2/library/task").await?;
        ensure!(!value.is_null(), "No library task exists");
        let current = value["id"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Missing task ID"))?;
        ensure!(
            id.as_deref().is_none_or(|id| id == current),
            "The latest task changed; this watch has finished"
        );
        id = Some(current.to_owned());
        if !json && !details && value["operation"]["action"] == "prepare" {
            preparation.render(&value, &mut std::io::stdout().lock())?;
        } else {
            output::print_for(&value, json, details, api.server())?;
        }
        match value["state"].as_str() {
            Some("completed") => return Ok(0),
            Some("cancelled" | "interrupted") => return Ok(11),
            Some("failed") => return Ok(13),
            Some("running") => (),
            _ => anyhow::bail!("Unknown library task state"),
        }
        tokio::time::sleep(std::time::Duration::from_secs_f64(interval)).await;
    }
}
