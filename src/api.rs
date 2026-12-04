use crate::{args::Submission, contract};
use anyhow::{Context, Result, ensure};
use reqwest::{Client, Method, Response, Url};
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

const RESPONSE_LIMIT: usize = 32 * 1024 * 1024;

pub struct Api {
    client: Client,
    root: Url,
}

impl Api {
    pub fn server(&self) -> &str {
        self.root.as_str()
    }
    pub fn new(server: &str) -> Result<Self> {
        let root = Url::parse(server)?;
        ensure!(
            matches!(root.scheme(), "http" | "https") && root.host_str().is_some(),
            "Server must be an HTTP URL"
        );
        ensure!(
            root.username().is_empty() && root.password().is_none(),
            "Authentication is not supported"
        );
        ensure!(
            root.path() == "/" && root.query().is_none() && root.fragment().is_none(),
            "Server URL must not contain a path, query or fragment"
        );
        Ok(Self {
            root,
            client: Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }

    pub async fn request(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let mut request = self.client.request(method, self.root.join(path)?);
        // Resume revalidates immutable sources and may scan a large wordlist.
        if path.ends_with("/resume") {
            request = request.timeout(Duration::from_secs(7200));
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let limit = if path.ends_with("/result") {
            contract::RESULT_LIMIT
        } else {
            RESPONSE_LIMIT
        };
        decode(request.send().await?, limit).await
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.request(Method::GET, path, None).await
    }

    pub async fn job(&self, id: Uuid) -> Result<Value> {
        let value = self.get(&format!("v2/jobs/{id}")).await?;
        contract::job_for(&value, id)?;
        Ok(value)
    }

    pub async fn system(&self) -> Result<Value> {
        let value = self.get("v2/system").await?;
        contract::system(&value)?;
        Ok(value)
    }

    pub async fn capabilities(&self) -> Result<Value> {
        let value = self.get("v2/system/capabilities").await?;
        ensure!(value["contract"] == 2, "This client requires API v2");
        Ok(value)
    }

    pub async fn preview(&self, preview: &crate::args::Preview) -> Result<Value> {
        crate::submission::check_inputs(&preview.request, preview.input.as_deref()).await?;
        let capabilities = self.capabilities().await?;
        let form = crate::submission::form(
            &preview.request,
            preview.input.as_deref(),
            &capabilities["upload_limits"],
        )
        .await?;
        let value = decode(
            self.client
                .post(self.root.join("v2/previews")?)
                .timeout(Duration::from_secs(7200))
                .multipart(form)
                .send()
                .await?,
            RESPONSE_LIMIT,
        )
        .await?;
        ensure!(value["schema"] == 2, "Unsupported preview schema");
        crate::conversion::validate(&value)?;
        Ok(value)
    }

    pub async fn submit(&self, submission: &Submission) -> Result<Value> {
        crate::submission::check_inputs(&submission.request, Some(&submission.file)).await?;
        let capabilities = self.capabilities().await?;
        let form = crate::submission::form(
            &submission.request,
            Some(&submission.file),
            &capabilities["upload_limits"],
        )
        .await?;
        let mut request = self
            .client
            .post(self.root.join("v2/jobs")?)
            .timeout(Duration::from_secs(7200))
            .multipart(form);
        if let Some(key) = submission.request_id {
            request = request.header("Idempotency-Key", key.to_string());
        }
        let value = decode(request.send().await?, RESPONSE_LIMIT).await?;
        contract::job(&value)?;
        Ok(value)
    }

    pub async fn jobs(&self) -> Result<Vec<Value>> {
        let mut jobs = Vec::new();
        loop {
            let page = self
                .get(&format!("v2/jobs?limit=100&offset={}", jobs.len()))
                .await?;
            let batch = page["jobs"].as_array().context("Invalid job list")?;
            let total = contract::count(&page["total"]).context("Missing job count")?;
            ensure!(total <= 10000, "Server list exceeds supported capacity");
            jobs.extend_from_slice(batch);
            if jobs.len() as u64 >= total || batch.is_empty() {
                return Ok(jobs);
            }
        }
    }

    pub async fn resolve(&self, id: &str) -> Result<Uuid> {
        if let Ok(id) = Uuid::parse_str(id) {
            return Ok(id);
        }
        ensure!(
            id.len() >= 4
                && id.len() < 36
                && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'),
            "Expected a UUID or prefix of at least four characters"
        );
        let prefix = id.to_ascii_lowercase();
        let ids: Vec<Uuid> = self
            .jobs()
            .await?
            .iter()
            .filter_map(|job| job["id"].as_str())
            .filter(|id| id.starts_with(&prefix))
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        ensure!(
            ids.len() == 1,
            "Job prefix matches {} jobs; use a full UUID",
            ids.len()
        );
        Ok(ids[0])
    }
}

async fn decode(mut response: Response, limit: usize) -> Result<Value> {
    let status = response.status();
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= limit,
            "API response exceeded {} MiB",
            limit / (1024 * 1024)
        );
        bytes.extend_from_slice(&chunk);
    }
    if !status.is_success() {
        return Err(response_error(status, &bytes));
    }
    if status == reqwest::StatusCode::NO_CONTENT {
        return Ok(Value::Null);
    }
    let value: Value = serde_json::from_slice(&bytes).context("API returned invalid JSON")?;
    contract::validate_jobs(&value)?;
    Ok(value)
}

fn response_error(status: reqwest::StatusCode, bytes: &[u8]) -> anyhow::Error {
    let value = serde_json::from_slice::<Value>(bytes).ok();
    let text = String::from_utf8_lossy(bytes);
    let message = value
        .as_ref()
        .and_then(|v| v["error"]["message"].as_str())
        .unwrap_or(text.trim());
    let message = if message.is_empty() {
        status.canonical_reason().unwrap_or("Request failed")
    } else {
        message
    };
    anyhow::anyhow!(
        "HTTP {}: {}",
        status.as_u16(),
        message.chars().take(2048).collect::<String>()
    )
}
