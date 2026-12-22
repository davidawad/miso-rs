//! Generic command-line access to the MISO endpoint manifest.

use std::io::{self, Read};

use chrono::{Duration, NaiveDate, Utc};
use clap::{Parser, Subcommand};
use miso::{Client, ClientBuilder};
use serde_json::Value;

#[derive(Debug, Parser)]
#[command(name = "miso", about = "Call MISO data endpoints")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the endpoint manifest.
    Endpoints {
        /// Emit JSON (the only supported manifest format).
        #[arg(long)]
        json: bool,
    },
    /// Call one endpoint using a JSON object of parameters.
    Call {
        /// Stable id from `miso endpoints --json`.
        id: String,
        /// Parameters as a JSON object, or `-` to read JSON from stdin.
        #[arg(long, default_value = "{}")]
        params: String,
    },
    /// Call every endpoint using its manifest example parameters.
    LiveMatrix {
        /// Restrict calls to one manifest family (for example `rtdata`).
        #[arg(long)]
        family: Option<String>,
        /// Emit the result rows as JSON.
        #[arg(long, required = true)]
        json: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match Args::parse().command {
        Command::Endpoints { json: _ } => println!("{}", miso::ENDPOINTS_JSON),
        Command::Call { id, params } => {
            let params = if params == "-" {
                let mut input = String::new();
                io::stdin().read_to_string(&mut input)?;
                input
            } else {
                params
            };
            let params: Value = serde_json::from_str(&params)?;
            #[cfg(feature = "miso-dataexchange")]
            let mut builder = ClientBuilder::default();
            #[cfg(not(feature = "miso-dataexchange"))]
            let builder = ClientBuilder::default();
            #[cfg(feature = "miso-dataexchange")]
            builder.api_key_from_env();
            let client: Client = builder.build()?;
            println!(
                "{}",
                serde_json::to_string(&client.call(&id, &params).await?)?
            );
        }
        Command::LiveMatrix { family, json: _ } => live_matrix(family).await?,
    }
    Ok(())
}

async fn live_matrix(family: Option<String>) -> anyhow::Result<()> {
    let mut builder = ClientBuilder::default();
    builder.api_key_from_env();
    let client = builder.build()?;
    let manifest: Value = serde_json::from_str(miso::ENDPOINTS_JSON)?;
    let entries = manifest
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("endpoint manifest is not an array"))?;
    let mut rows = Vec::new();
    for entry in entries {
        let id = entry["id"].as_str().unwrap_or("unknown");
        let endpoint_family = entry["family"].as_str().unwrap_or("unknown");
        if family
            .as_deref()
            .is_some_and(|wanted| wanted != endpoint_family)
        {
            continue;
        }
        let auth = entry["auth"].as_str().unwrap_or("none");
        let has_key = |name: &str| std::env::var(name).is_ok_and(|value| !value.trim().is_empty());
        let key_env = if auth.contains("MISO_LGI_API_KEY") {
            if has_key("MISO_LGI_API_KEY") || has_key("MISO_API_KEY") {
                None
            } else {
                Some("MISO_LGI_API_KEY (or fallback MISO_API_KEY)")
            }
        } else if auth.contains("MISO_API_KEY") && !has_key("MISO_API_KEY") {
            Some("MISO_API_KEY")
        } else {
            None
        };
        if let Some(key_env) = key_env {
            rows.push(serde_json::json!({
                "id": id,
                "status": "skipped",
                "bytes": null,
                "first_value": null,
                "reason": format!("keyed endpoint requires {key_env}"),
            }));
            continue;
        }
        let mut params = entry
            .get("example_params")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        // MISO publishes by market day in EST (UTC-5, no DST); resolve "today" there.
        resolve_relative_dates(&mut params, (Utc::now() - Duration::hours(5)).date_naive())?;
        match client.call_with_metadata(id, &params).await {
            Ok(response) => rows.push(serde_json::json!({
                "id": id,
                "status": response.status,
                "bytes": response.bytes,
                "first_value": first_value(&response.value),
            })),
            Err(error) => {
                let status = match &error {
                    miso::Error::Status { status, .. } => serde_json::json!(status),
                    _ => serde_json::json!("error"),
                };
                rows.push(serde_json::json!({
                    "id": id,
                    "status": status,
                    "bytes": null,
                    "first_value": null,
                    "reason": error.to_string(),
                }));
            }
        }
    }
    println!("{}", serde_json::to_string(&rows)?);
    Ok(())
}

fn resolve_relative_dates(params: &mut Value, today: NaiveDate) -> anyhow::Result<()> {
    let Some(object) = params.as_object_mut() else {
        return Ok(());
    };
    for value in object.values_mut() {
        let Some(token) = value.as_str() else {
            continue;
        };
        let Some(offset) = token.strip_prefix("today") else {
            continue;
        };
        let days = if offset.is_empty() {
            0
        } else {
            offset
                .strip_prefix('-')
                .and_then(|days| days.strip_suffix('d'))
                .ok_or_else(|| anyhow::anyhow!("invalid relative date token: {token}"))?
                .parse::<i64>()?
                .checked_neg()
                .ok_or_else(|| anyhow::anyhow!("relative date is out of range: {token}"))?
        };
        let date = today
            .checked_add_signed(Duration::days(days))
            .ok_or_else(|| anyhow::anyhow!("relative date is out of range: {token}"))?;
        *value = Value::String(date.format("%Y-%m-%d").to_string());
    }
    Ok(())
}

fn first_value(value: &Value) -> Value {
    match value {
        Value::Array(values) => values.first().cloned().unwrap_or(Value::Null),
        Value::Object(values) => values.values().next().cloned().unwrap_or(Value::Null),
        value => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::resolve_relative_dates;
    use chrono::NaiveDate;

    #[test]
    fn relative_example_dates_resolve_from_live_matrix_date() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).expect("valid test date");
        let mut params = serde_json::json!({"date":"today", "start":"today-1d", "pageNumber":1});
        resolve_relative_dates(&mut params, today).expect("relative dates resolve");
        assert_eq!(params["date"], "2026-12-16");
        assert_eq!(params["start"], "2026-12-15");
        assert_eq!(params["pageNumber"], 1);
    }
}
