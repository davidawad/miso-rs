//! Typed access to MISO's generator interconnection queue.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::client::{join, Client};
use crate::error::Result;

/// Host used by the manifest dispatcher and typed queue request.
#[cfg(feature = "miso-public-web")]
pub(crate) const BASE_URL: &str = "https://www.misoenergy.org";

/// One project from MISO's generator interconnection queue.
///
/// Fields that MISO adds in the future are retained in [`GiqueueProject::additional_fields`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GiqueueProject {
    /// MISO's internal row identifier, when present.
    #[serde(default)]
    pub id: Option<Value>,
    /// Stable queue position, such as `J4184`.
    #[serde(default)]
    pub project_number: Option<String>,
    /// Date the request entered the queue.
    #[serde(default)]
    pub queue_date: Option<String>,
    /// Transmission owner responsible for the request.
    #[serde(default)]
    pub transmission_owner: Option<String>,
    /// Project county, when published.
    #[serde(default)]
    pub county: Option<String>,
    /// Two-letter state code, when published.
    #[serde(default)]
    pub state: Option<String>,
    /// Named point of interconnection, when published.
    #[serde(default)]
    pub poi_name: Option<String>,
    /// Current application status.
    #[serde(default)]
    pub application_status: Option<String>,
    /// Summer net capacity in MW. MISO may encode numeric values as JSON numbers or strings.
    #[serde(
        rename = "summerNetMW",
        default,
        deserialize_with = "deserialize_optional_f64"
    )]
    pub summer_net_mw: Option<f64>,
    /// Winter net capacity in MW. MISO may encode numeric values as JSON numbers or strings.
    #[serde(
        rename = "winterNetMW",
        default,
        deserialize_with = "deserialize_optional_f64"
    )]
    pub winter_net_mw: Option<f64>,
    /// Proposed in-service date.
    #[serde(default)]
    pub neg_in_service: Option<String>,
    /// Generation fuel type.
    #[serde(default)]
    pub fuel_type: Option<String>,
    /// Facility type.
    #[serde(default)]
    pub facility_type: Option<String>,
    /// Status after the generator interconnection agreement.
    #[serde(default)]
    pub post_gia_status: Option<String>,
    /// Date the project was marked done.
    #[serde(default)]
    pub done_date: Option<String>,
    /// In-service date, when reported.
    #[serde(default)]
    pub in_service: Option<String>,
    /// Date the generator interconnection agreement was executed.
    #[serde(default)]
    pub gia_to_exec: Option<String>,
    /// Study cycle, group, and phase assigned to the request.
    #[serde(default)]
    pub study_cycle: Option<String>,
    /// Study group assigned to the request.
    #[serde(default)]
    pub study_group: Option<String>,
    /// Study phase assigned to the request.
    #[serde(default)]
    pub study_phase: Option<String>,
    /// Service type, such as NRIS or ERIS.
    #[serde(default)]
    pub svc_type: Option<String>,
    /// DPP-1 ERIS and NRIS studied capacity in MW.
    #[serde(default, deserialize_with = "deserialize_optional_f64")]
    pub dp1_eris_mw: Option<f64>,
    /// DPP-1 NRIS studied capacity in MW.
    #[serde(default, deserialize_with = "deserialize_optional_f64")]
    pub dp1_nris_mw: Option<f64>,
    /// DPP-2 ERIS and NRIS studied capacity in MW.
    #[serde(default, deserialize_with = "deserialize_optional_f64")]
    pub dp2_eris_mw: Option<f64>,
    /// DPP-2 NRIS studied capacity in MW.
    #[serde(default, deserialize_with = "deserialize_optional_f64")]
    pub dp2_nris_mw: Option<f64>,
    /// Surplus interconnection service phase.
    #[serde(default)]
    pub sis_phase1: Option<String>,
    /// All fields not yet modeled explicitly, kept as JSON values.
    #[serde(flatten)]
    pub additional_fields: BTreeMap<String, Value>,
}

fn deserialize_optional_f64<'de, D>(deserializer: D) -> std::result::Result<Option<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_f64()
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("numeric queue field is out of range")),
        Some(Value::String(text)) if text.trim().is_empty() => Ok(None),
        Some(Value::String(text)) => text
            .parse::<f64>()
            .map(Some)
            .map_err(serde::de::Error::custom),
        Some(other) => Err(serde::de::Error::custom(format!(
            "expected a number or numeric string, got {other}"
        ))),
    }
}

impl Client {
    /// Fetch all projects from the keyless generator interconnection queue.
    ///
    /// The API returns a JSON array, with no pagination or query parameters.
    ///
    /// # Errors
    ///
    /// Returns an error when the HTTP request fails or the response does not match the queue
    /// record format.
    #[cfg(feature = "miso-public-web")]
    pub async fn giqueue_projects(&self) -> Result<Vec<GiqueueProject>> {
        let url = join(BASE_URL, "/api/giqueue/getprojects");
        self.get_json(&url, &[], &[]).await
    }
}
