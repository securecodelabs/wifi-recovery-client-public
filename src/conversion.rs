use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(clap::Args, Default)]
pub struct Arguments {
    /// Convert only this nonzero unicast BSSID (MAC address).
    #[arg(long)]
    pub bssid: Option<String>,
    /// Explicit UTF-8 SSID for the selected BSSID (1..32 bytes).
    #[arg(long, requires = "bssid", conflicts_with = "ssid_hex")]
    pub ssid: Option<String>,
    /// Explicit SSID bytes as hex, including non-UTF-8 names.
    #[arg(long, requires = "bssid")]
    pub ssid_hex: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bssid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssid_hex: Option<String>,
}

impl Arguments {
    pub fn normalized(&self) -> Result<Option<Options>> {
        let bssid = self.bssid.as_deref().map(mac).transpose()?;
        let ssid = match (&self.ssid, &self.ssid_hex) {
            (Some(_), Some(_)) => anyhow::bail!("Use either --ssid or --ssid-hex"),
            (Some(text), _) => Some(text.as_bytes().to_vec()),
            (_, Some(text)) => Some(hex::decode(text)?),
            _ => None,
        };
        if let Some(bytes) = &ssid {
            ensure!(bssid.is_some(), "SSID requires --bssid");
            ensure!(
                (1..=32).contains(&bytes.len()),
                "SSID must contain 1..32 bytes"
            );
        }
        Ok(bssid.map(|bssid| Options {
            bssid: Some(bssid),
            ssid_hex: ssid.map(hex::encode),
        }))
    }
}

fn mac(value: &str) -> Result<String> {
    let parts: Vec<_> = value.split(':').collect();
    ensure!(
        parts.len() == 1 || (parts.len() == 6 && parts.iter().all(|p| p.len() == 2)),
        "Invalid BSSID spelling"
    );
    let bytes = hex::decode(parts.join(""))?;
    ensure!(
        bytes.len() == 6 && bytes.iter().any(|b| *b != 0) && bytes[0] & 1 == 0,
        "BSSID must be a nonzero unicast address"
    );
    Ok(hex::encode(bytes))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub format: String,
    pub converter_version: String,
    #[serde(deserialize_with = "crate::contract::decimal")]
    pub pairing_window_ms: u64,
    pub options: Options,
    #[serde(deserialize_with = "crate::contract::decimal")]
    pub exported_records: u64,
    pub warnings: Warnings,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Warnings {
    #[serde(deserialize_with = "crate::contract::decimal")]
    pub skipped_packets: u64,
    #[serde(deserialize_with = "crate::contract::decimal")]
    pub skipped_m2: u64,
    #[serde(deserialize_with = "crate::contract::decimal")]
    pub duplicate_exports: u64,
}

pub fn validate(value: &serde_json::Value) -> Result<()> {
    if let Some(summary) = value.get("conversion") {
        let summary: Summary = serde_json::from_value(summary.clone())?;
        ensure!(
            matches!(summary.format.as_str(), "pcap" | "pcapng"),
            "Unknown capture format"
        );
        ensure!(
            (1..=100_000).contains(&summary.exported_records),
            "Invalid converted record count"
        );
    }
    Ok(())
}
