//! Manifest-driven endpoint calls for scripts and the `miso` command.

use serde_json::Value;

#[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
use crate::client::join;
use crate::client::Client;
use crate::{Error, Result};

/// A successful generic endpoint response with its HTTP status and raw byte count.
#[derive(Debug, Clone, PartialEq)]
pub struct EndpointResponse {
    /// HTTP status code returned by MISO.
    pub status: u16,
    /// Number of response-body bytes received before endpoint decoding.
    pub bytes: usize,
    /// Endpoint-specific decoded payload.
    pub value: Value,
}

/// The checked-in machine-readable inventory of supported routes.
pub const ENDPOINTS_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/endpoints.json"));

impl Client {
    /// Calls a manifest endpoint using JSON scalar parameters and returns its JSON payload.
    ///
    /// # Errors
    ///
    /// Returns an error when the endpoint id or parameter is invalid, authentication is missing,
    /// or the remote request fails.
    #[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
    pub async fn call(&self, id: &str, params: &Value) -> Result<Value> {
        Ok(self.call_with_metadata(id, params).await?.value)
    }

    /// Calls a manifest endpoint and preserves the successful HTTP status and byte count.
    ///
    /// # Errors
    ///
    /// Returns an error when the endpoint id or parameters are invalid, authentication is missing,
    /// the remote request fails, or the response cannot be decoded as JSON.
    #[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
    pub async fn call_with_metadata(&self, id: &str, params: &Value) -> Result<EndpointResponse> {
        let manifest: Value = serde_json::from_str(ENDPOINTS_JSON)
            .map_err(|error| Error::decode("endpoints.json", error))?;
        let entry = manifest
            .as_array()
            .and_then(|entries| entries.iter().find(|entry| entry["id"] == id))
            .ok_or_else(|| Error::Config(format!("unknown MISO endpoint id: {id}")))?;
        let fields = params.as_object().cloned().unwrap_or_default();
        let mut path = entry["path"]
            .as_str()
            .ok_or_else(|| Error::Config(format!("endpoint {id} has no path")))?
            .to_owned();
        let date_is_path_parameter = path.contains("{date}");
        for key in ["path", "file_name", "date"] {
            let marker = format!("{{{key}}}");
            if path.contains(&marker) {
                let value = fields
                    .get(key)
                    .and_then(scalar)
                    .ok_or_else(|| Error::Config(format!("endpoint {id} requires {key}")))?;
                path = path.replace(&marker, &value);
            }
        }
        if id == "fuel-mix" {
            if let Some(view) = fields.get("view").and_then(scalar) {
                if !["Latest", "Today", "Yesterday"].contains(&view.as_str()) {
                    return Err(Error::Config(format!("invalid fuel-mix view {view}")));
                }
                if view != "Latest" {
                    path.push('/');
                    path.push_str(&view);
                }
            }
        }
        let host = entry["host"]
            .as_str()
            .ok_or_else(|| Error::Config(format!("endpoint {id} has no host")))?;
        let mut query = Vec::new();
        for (key, value) in fields {
            if ["path", "file_name", "view"].contains(&key.as_str())
                || (key == "date" && date_is_path_parameter)
            {
                continue;
            }
            if let Some(value) = scalar(&value) {
                query.push((key, value));
            }
        }
        if id == "data-broker" && !query.iter().any(|(name, _)| name == "returnType") {
            query.push(("returnType".to_owned(), "json".to_owned()));
        }
        let (base, headers): (String, Vec<(&'static str, String)>) = match host {
            "public_api" => (self.endpoints().public_api.clone(), Vec::new()),
            "reports" => (self.endpoints().reports.clone(), Vec::new()),
            "data_broker" => (self.endpoints().data_broker.clone(), Vec::new()),
            "giqueue" => (crate::giqueue::BASE_URL.to_owned(), Vec::new()),
            "data_exchange" => {
                let key = self.api_key_for(path.trim_start_matches('/')).ok_or(
                    #[cfg(feature = "miso-dataexchange")]
                    Error::MissingApiKey,
                )?;
                (
                    self.endpoints().data_exchange.clone(),
                    vec![("Ocp-Apim-Subscription-Key", key.to_owned())],
                )
            }
            _ => return Err(Error::Config(format!("unsupported host {host}"))),
        };
        let url = join(&base, &path);
        let response = self.get_response(&url, &query, &headers).await?;
        let byte_count = response.body.len();
        if host == "reports" {
            return Ok(EndpointResponse {
                status: response.status,
                bytes: byte_count,
                value: serde_json::json!({"encoding":"base64","data":base64::Engine::encode(&base64::engine::general_purpose::STANDARD, response.body)}),
            });
        }
        let value =
            serde_json::from_slice(&response.body).map_err(|error| Error::decode(url, error))?;
        Ok(EndpointResponse {
            status: response.status,
            bytes: byte_count,
            value,
        })
    }

    /// Returns a configuration error when endpoint features have not both been enabled.
    #[cfg(not(all(feature = "miso-public-web", feature = "miso-dataexchange")))]
    pub fn call(&self, id: &str, _params: &Value) -> std::future::Ready<Result<Value>> {
        std::future::ready(Err(Error::Config(format!(
            "endpoint {id} requires features miso-public-web and miso-dataexchange"
        ))))
    }
}

#[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

/// Returns the manifest as a parsed JSON array.
pub fn endpoints() -> Result<Value> {
    let value: Value = serde_json::from_str(ENDPOINTS_JSON)
        .map_err(|error| Error::decode("endpoints.json", error))?;
    Ok(value)
}
