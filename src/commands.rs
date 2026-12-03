use crate::{
    api::Api,
    args::{Action, Options},
    output,
};
use anyhow::{Result, ensure};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

pub async fn run(options: Options) -> Result<u8> {
    let api = Api::new(&options.server)?;
    let value = match options.command {
        Action::Wordlists { command } => {
            return crate::library_commands::run(
                &api,
                command,
                options.json,
                options.details,
                options.poll_interval,
            )
            .await;
        }
        Action::Info { watch: true } => {
            return watch(
                &api,
                None,
                options.json,
                options.details,
                options.poll_interval,
            )
            .await;
        }
        Action::Info { watch: false } => {
            let ready = api.get("readyz").await?;
            ensure!(ready["contract"] == 2, "Unsupported API contract");
            let mut system = api.system().await?;
            system["ready"] = ready;
            system["capabilities"] = api.capabilities().await?;
            system
        }
        Action::Preview(preview) => api.preview(&preview).await?,
        Action::Submit(submission) => api.submit(&submission).await?,
        Action::Jobs => json!({"jobs":api.jobs().await?}),
        Action::Watch { id } => {
            return watch(
                &api,
                Some(api.resolve(&id).await?),
                options.json,
                options.details,
                options.poll_interval,
            )
            .await;
        }
        Action::Status { id } => api.job(api.resolve(&id).await?).await?,
        Action::Stop { id } => mutation(&api, &id, "stop").await?,
        Action::Resume(resume) => {
            let id = api.resolve(&resume.id).await?;
            let value = api.request(Method::POST, &format!("v2/jobs/{id}/resume"), Some(json!({
                "execution":resume.execution, "candidate_limit":resume.candidate_limit.map(|n| n.to_string()),
                "time_limit_seconds":resume.time_limit.map(|n| n.to_string())}))).await?;
            crate::contract::job_for(&value, id)?;
            value
        }
        Action::Result { id, results_file } => {
            let id = api.resolve(&id).await?;
            let result = api.get(&format!("v2/jobs/{id}/result")).await?;
            output::validate_result(&result, id)?;
            if let Some(path) = results_file {
                output::export(&result, &path)?;
            }
            result
        }
        Action::Delete { id, yes } => {
            ensure!(yes, "Deletion requires --yes");
            let id = api.resolve(&id).await?;
            api.request(Method::DELETE, &format!("v2/jobs/{id}"), None)
                .await?;
            json!({"deleted":id})
        }
    };
    output::print_for(&value, options.json, options.details, &options.server)?;
    Ok(0)
}

async fn mutation(api: &Api, id: &str, action: &str) -> Result<Value> {
    let id = api.resolve(id).await?;
    let value = api
        .request(Method::POST, &format!("v2/jobs/{id}/{action}"), None)
        .await?;
    crate::contract::job_for(&value, id)?;
    Ok(value)
}

async fn watch(
    api: &Api,
    id: Option<Uuid>,
    json: bool,
    details: bool,
    interval: f64,
) -> Result<u8> {
    tokio::select! {
        result = poll(api, id, json, details, Duration::from_secs_f64(interval)) => result,
        _ = tokio::signal::ctrl_c() => Ok(130),
    }
}

async fn poll(
    api: &Api,
    id: Option<Uuid>,
    json: bool,
    details: bool,
    interval: Duration,
) -> Result<u8> {
    loop {
        let system = api.system().await?;
        if let Some(id) = id {
            let job = api.job(id).await?;
            let exit = terminal(&job)?;
            output::print_for(
                &json!({"job":job,"system":system}),
                json,
                details,
                api.server(),
            )?;
            if let Some(exit) = exit {
                return Ok(exit);
            }
        } else {
            let mut info = system;
            info["ready"] = api.get("readyz").await?;
            info["capabilities"] = api.capabilities().await?;
            output::print_for(&info, json, details, api.server())?;
        }
        tokio::time::sleep(interval).await;
    }
}

fn terminal(job: &Value) -> Result<Option<u8>> {
    Ok(crate::contract::job(job)?.state.watch_exit())
}
