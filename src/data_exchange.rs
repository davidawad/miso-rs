//! The MISO Data Exchange API (`apim.misoenergy.org`), authenticated with an `Ocp-Apim-Subscription-Key`.
//!
//! **Untested against the live service**: signing up needs a MISO account and no key was
//! available when this client was written. What is verified: the gateway answers `401
//! Access denied due to missing subscription key` on the four pricing paths below and
//! `404` on made-up ones, so the paths exist. The response envelope (`data` plus `page`)
//! follows MISO's published API Management conventions; rows are returned as raw JSON so a
//! schema difference cannot make a call fail to decode.
//!
//! Paging is one-based: the gateway's first page is `pageNumber=1` and the last page has
//! `pageNumber == totalPages` (gridstatus's MISO API client pages the same way).
//!
//! MISO issues one subscription key per product: Pricing (`pricing/v1`, [`PricingProduct`])
//! and Load, Generation and Interchange (`lgi/v1`, [`LoadProduct`]). See
//! [`ClientBuilder::lgi_api_key`](crate::ClientBuilder::lgi_api_key).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::{join, Client};
use crate::error::{Error, Result};

/// The header the gateway reads the key from.
const KEY_HEADER: &str = "Ocp-Apim-Subscription-Key";

/// Hard stop for [`Client::data_exchange_all_pages`], so a misbehaving server cannot loop forever.
const MAX_PAGES: u32 = 1_000;

/// Paging information from a Data Exchange response.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PageInfo {
    /// One-based page number (the first page is 1).
    pub page_number: Option<u32>,
    /// Rows per page.
    pub page_size: Option<u32>,
    /// Total rows across pages.
    pub total_elements: Option<u64>,
    /// Total pages.
    pub total_pages: Option<u32>,
    /// True on the last page.
    pub last_page: Option<bool>,
}

/// One page of Data Exchange rows.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Page {
    /// The rows, as the service sent them.
    #[serde(default)]
    pub data: Vec<Value>,
    /// Paging information, when present.
    #[serde(default)]
    pub page: PageInfo,
}

impl Page {
    /// True when no further page should be requested.
    pub fn is_last(&self) -> bool {
        match (
            self.page.last_page,
            self.page.page_number,
            self.page.total_pages,
        ) {
            (Some(last), _, _) => last,
            (None, Some(n), Some(total)) => n >= total,
            _ => true,
        }
    }
}

/// A Data Exchange pricing product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PricingProduct {
    /// Day-ahead ex-post LMPs (`pricing/v1/day-ahead/{date}/lmp-expost`).
    DayAheadExPost,
    /// Day-ahead ex-ante LMPs (`pricing/v1/day-ahead/{date}/lmp-exante`).
    DayAheadExAnte,
    /// Real-time ex-ante LMPs (`pricing/v1/real-time/{date}/lmp-exante`).
    RealTimeExAnte,
    /// Real-time ex-post LMPs (`pricing/v1/real-time/{date}/lmp-expost`).
    RealTimeExPost,
}

impl PricingProduct {
    /// The request path for `date`.
    pub fn path(self, date: NaiveDate) -> String {
        let (market, product) = match self {
            Self::DayAheadExPost => ("day-ahead", "lmp-expost"),
            Self::DayAheadExAnte => ("day-ahead", "lmp-exante"),
            Self::RealTimeExAnte => ("real-time", "lmp-exante"),
            Self::RealTimeExPost => ("real-time", "lmp-expost"),
        };
        format!("pricing/v1/{market}/{}/{product}", date.format("%Y-%m-%d"))
    }
}

/// A Data Exchange load product (Load, Generation and Interchange API, `lgi/v1`).
///
/// The gateway's own query parameters apply: `timeResolution` (for example `hourly` or
/// `daily`) and, for [`LoadProduct::RealTimeActual`], `geoResolution`; pass them with
/// [`DataExchangeQuery::param`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LoadProduct {
    /// Real-time actual load (`lgi/v1/real-time/{date}/demand/actual`).
    RealTimeActual,
    /// Real-time load forecast (`lgi/v1/real-time/{date}/demand/forecast`).
    RealTimeForecast,
    /// Day-ahead cleared demand (`lgi/v1/day-ahead/{date}/demand`).
    DayAheadDemand,
    /// Medium-term load forecast (`lgi/v1/forecast/{date}/load`).
    MediumTermForecast,
}

impl LoadProduct {
    /// The request path for `date`.
    pub fn path(self, date: NaiveDate) -> String {
        let (market, product) = match self {
            Self::RealTimeActual => ("real-time", "demand/actual"),
            Self::RealTimeForecast => ("real-time", "demand/forecast"),
            Self::DayAheadDemand => ("day-ahead", "demand"),
            Self::MediumTermForecast => ("forecast", "load"),
        };
        format!("lgi/v1/{market}/{}/{product}", date.format("%Y-%m-%d"))
    }
}

/// A product in the keyed Data Exchange catalog.
///
/// Selects one of the catalog routes while keeping product selection in the type system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataExchangeProduct {
    /// Day-ahead ex-post LMP.
    PricingDayAheadExPost,
    /// Day-ahead ex-ante LMP.
    PricingDayAheadExAnte,
    /// Real-time ex-ante LMP.
    PricingRealTimeExAnte,
    /// Real-time ex-post LMP.
    PricingRealTimeExPost,
    /// Real-time actual load.
    LoadRealTimeActual,
    /// Real-time load forecast.
    LoadRealTimeForecast,
    /// Day-ahead cleared demand.
    LoadDayAheadDemand,
    /// Medium-term load forecast.
    LoadMediumTermForecast,
    /// Day-ahead ancillary service market ex-ante prices.
    PricingDayAheadAsmExAnte,
    /// Day-ahead ancillary service market ex-post prices.
    PricingDayAheadAsmExPost,
    /// Real-time ancillary service market ex-ante prices.
    PricingRealTimeAsmExAnte,
    /// Real-time ancillary service market ex-post prices.
    PricingRealTimeAsmExPost,
    /// Real-time ancillary service market summary.
    PricingRealTimeAsmSummary,
    /// Aggregated pricing node reference.
    PricingNodeReference,
    /// Day-ahead cleared physical generation.
    DayAheadGenerationPhysical,
    /// Day-ahead cleared virtual generation.
    DayAheadGenerationVirtual,
    /// Day-ahead generation by fuel type.
    DayAheadGenerationFuelType,
    /// Day-ahead offered economic maximum generation.
    DayAheadGenerationOfferedEcoMax,
    /// Day-ahead offered economic minimum generation.
    DayAheadGenerationOfferedEcoMin,
    /// Day-ahead net scheduled interchange.
    DayAheadInterchangeNetScheduled,
    /// Real-time load state estimator demand.
    RealTimeLoadStateEstimator,
    /// Real-time cleared generation supply.
    RealTimeGenerationCleared,
    /// Real-time committed economic maximum generation.
    RealTimeGenerationCommittedEcoMax,
    /// Real-time fuel on the margin generation.
    RealTimeGenerationFuelOnMargin,
    /// Real-time generation by fuel type.
    RealTimeGenerationFuelType,
    /// Real-time offered economic maximum generation.
    RealTimeGenerationOfferedEcoMax,
    /// Real-time net actual interchange.
    RealTimeInterchangeNetActual,
    /// Real-time net scheduled interchange.
    RealTimeInterchangeNetScheduled,
    /// Real-time binding constraints.
    RealTimeBindingConstraints,
    /// Real-time outages.
    RealTimeOutages,
    /// Forecast outages.
    ForecastOutages,
    /// Historical net scheduled interchange.
    HistoricalInterchangeNetScheduled,
}

impl DataExchangeProduct {
    /// The stable manifest identifier for this product.
    pub fn id(self) -> &'static str {
        match self {
            Self::PricingDayAheadExPost => "pricing-day-ahead-expost",
            Self::PricingDayAheadExAnte => "pricing-day-ahead-exante",
            Self::PricingRealTimeExAnte => "pricing-real-time-exante",
            Self::PricingRealTimeExPost => "pricing-real-time-expost",
            Self::LoadRealTimeActual => "load-realtime-actual",
            Self::LoadRealTimeForecast => "load-realtime-forecast",
            Self::LoadDayAheadDemand => "load-day-ahead-demand",
            Self::LoadMediumTermForecast => "load-medium-term-forecast",
            Self::PricingDayAheadAsmExAnte => "pricing-day-ahead-asm-exante",
            Self::PricingDayAheadAsmExPost => "pricing-day-ahead-asm-expost",
            Self::PricingRealTimeAsmExAnte => "pricing-real-time-asm-exante",
            Self::PricingRealTimeAsmExPost => "pricing-real-time-asm-expost",
            Self::PricingRealTimeAsmSummary => "pricing-realtime-asm-summary",
            Self::PricingNodeReference => "pricing-node-reference",
            Self::DayAheadGenerationPhysical => "day-ahead-generation-physical",
            Self::DayAheadGenerationVirtual => "day-ahead-generation-virtual",
            Self::DayAheadGenerationFuelType => "day-ahead-generation-fuel-type",
            Self::DayAheadGenerationOfferedEcoMax => "day-ahead-generation-offered-ecomax",
            Self::DayAheadGenerationOfferedEcoMin => "day-ahead-generation-offered-ecomin",
            Self::DayAheadInterchangeNetScheduled => "day-ahead-interchange-net-scheduled",
            Self::RealTimeLoadStateEstimator => "realtime-load-state-estimator",
            Self::RealTimeGenerationCleared => "realtime-generation-cleared",
            Self::RealTimeGenerationCommittedEcoMax => "realtime-generation-committed-ecomax",
            Self::RealTimeGenerationFuelOnMargin => "realtime-generation-fuel-on-margin",
            Self::RealTimeGenerationFuelType => "realtime-generation-fuel-type",
            Self::RealTimeGenerationOfferedEcoMax => "realtime-generation-offered-ecomax",
            Self::RealTimeInterchangeNetActual => "realtime-interchange-net-actual",
            Self::RealTimeInterchangeNetScheduled => "realtime-interchange-net-scheduled",
            Self::RealTimeBindingConstraints => "realtime-binding-constraints",
            Self::RealTimeOutages => "realtime-outages",
            Self::ForecastOutages => "forecast-outages",
            Self::HistoricalInterchangeNetScheduled => "historical-interchange-net-scheduled",
        }
    }

    /// The request path for `date`, or the route prefix for the node reference endpoint.
    pub fn path(self, date: NaiveDate) -> String {
        let (prefix, route) = match self {
            Self::PricingNodeReference => {
                return "pricing/v1/aggregated-pnode".to_owned();
            }
            Self::PricingDayAheadExPost => ("pricing/v1/day-ahead", "lmp-expost"),
            Self::PricingDayAheadExAnte => ("pricing/v1/day-ahead", "lmp-exante"),
            Self::PricingRealTimeExAnte => ("pricing/v1/real-time", "lmp-exante"),
            Self::PricingRealTimeExPost => ("pricing/v1/real-time", "lmp-expost"),
            Self::LoadRealTimeActual => ("lgi/v1/real-time", "demand/actual"),
            Self::LoadRealTimeForecast => ("lgi/v1/real-time", "demand/forecast"),
            Self::LoadDayAheadDemand => ("lgi/v1/day-ahead", "demand"),
            Self::LoadMediumTermForecast => ("lgi/v1/forecast", "load"),
            Self::PricingDayAheadAsmExAnte => ("pricing/v1/day-ahead", "asm-exante"),
            Self::PricingDayAheadAsmExPost => ("pricing/v1/day-ahead", "asm-expost"),
            Self::PricingRealTimeAsmExAnte => ("pricing/v1/real-time", "asm-exante"),
            Self::PricingRealTimeAsmExPost => ("pricing/v1/real-time", "asm-expost"),
            Self::PricingRealTimeAsmSummary => ("pricing/v1/real-time", "asm-summary"),
            Self::DayAheadGenerationPhysical => ("lgi/v1/day-ahead", "generation/cleared/physical"),
            Self::DayAheadGenerationVirtual => ("lgi/v1/day-ahead", "generation/cleared/virtual"),
            Self::DayAheadGenerationFuelType => ("lgi/v1/day-ahead", "generation/fuel-type"),
            Self::DayAheadGenerationOfferedEcoMax => {
                ("lgi/v1/day-ahead", "generation/offered/ecomax")
            }
            Self::DayAheadGenerationOfferedEcoMin => {
                ("lgi/v1/day-ahead", "generation/offered/ecomin")
            }
            Self::DayAheadInterchangeNetScheduled => {
                ("lgi/v1/day-ahead", "interchange/net-scheduled")
            }
            Self::RealTimeLoadStateEstimator => ("lgi/v1/real-time", "demand/load-state-estimator"),
            Self::RealTimeGenerationCleared => ("lgi/v1/real-time", "generation/cleared/supply"),
            Self::RealTimeGenerationCommittedEcoMax => {
                ("lgi/v1/real-time", "generation/committed/ecomax")
            }
            Self::RealTimeGenerationFuelOnMargin => {
                ("lgi/v1/real-time", "generation/fuel-on-the-margin")
            }
            Self::RealTimeGenerationFuelType => ("lgi/v1/real-time", "generation/fuel-type"),
            Self::RealTimeGenerationOfferedEcoMax => {
                ("lgi/v1/real-time", "generation/offered/ecomax")
            }
            Self::RealTimeInterchangeNetActual => ("lgi/v1/real-time", "interchange/net-actual"),
            Self::RealTimeInterchangeNetScheduled => {
                ("lgi/v1/real-time", "interchange/net-scheduled")
            }
            Self::RealTimeBindingConstraints => ("lgi/v1/real-time", "binding-constraint"),
            Self::RealTimeOutages => ("lgi/v1/real-time", "outage"),
            Self::ForecastOutages => ("lgi/v1/forecast", "outage"),
            Self::HistoricalInterchangeNetScheduled => {
                ("lgi/v1/historical", "interchange/net-scheduled")
            }
        };
        format!("{prefix}/{}/{route}", date.format("%Y-%m-%d"))
    }
}

/// Query parameters for a Data Exchange call.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DataExchangeQuery {
    params: Vec<(String, String)>,
}

impl DataExchangeQuery {
    /// An empty query.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a parameter such as `nodeType` or `timeResolution`; the gateway's own names apply.
    #[must_use]
    pub fn param(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.push((name.into(), value.into()));
        self
    }

    /// Request a specific one-based page (`pageNumber`; the first page is 1).
    #[must_use]
    pub fn page_number(self, page: u32) -> Self {
        self.param("pageNumber", page.to_string())
    }

    fn with_page(&self, page: u32) -> Vec<(String, String)> {
        self.params
            .iter()
            .filter(|(k, _)| k != "pageNumber")
            .cloned()
            .chain(std::iter::once(("pageNumber".to_owned(), page.to_string())))
            .collect()
    }

    fn with_default_page(&self) -> Vec<(String, String)> {
        if self.params.iter().any(|(key, _)| key == "pageNumber") {
            self.params.clone()
        } else {
            self.with_page(1)
        }
    }
}

impl Client {
    /// GET one page from the Data Exchange gateway. Needs an API key.
    pub async fn data_exchange_page(&self, path: &str, query: &DataExchangeQuery) -> Result<Page> {
        let key = self.api_key_for(path).ok_or(Error::MissingApiKey)?;
        let url = join(&self.endpoints().data_exchange, path);
        self.get_json(
            &url,
            &query.with_default_page(),
            &[(KEY_HEADER, key.to_owned())],
        )
        .await
    }

    /// One page of any catalog product selected by its typed product variant.
    pub async fn data_exchange_product_page(
        &self,
        product: DataExchangeProduct,
        date: NaiveDate,
        query: &DataExchangeQuery,
    ) -> Result<Page> {
        self.data_exchange_page(&product.path(date), query).await
    }

    /// Every one-based page of a catalog product, concatenated in server order.
    pub async fn data_exchange_product_all_pages(
        &self,
        product: DataExchangeProduct,
        date: NaiveDate,
        query: &DataExchangeQuery,
    ) -> Result<Vec<Value>> {
        self.data_exchange_all_pages(&product.path(date), query)
            .await
    }

    /// GET every page of a Data Exchange path, from page 1, and concatenate the rows.
    pub async fn data_exchange_all_pages(
        &self,
        path: &str,
        query: &DataExchangeQuery,
    ) -> Result<Vec<Value>> {
        let key = self.api_key_for(path).ok_or(Error::MissingApiKey)?;
        let url = join(&self.endpoints().data_exchange, path);
        let headers = [(KEY_HEADER, key.to_owned())];
        let mut rows = Vec::new();
        for page_number in 1..=MAX_PAGES {
            let page: Page = self
                .get_json(&url, &query.with_page(page_number), &headers)
                .await?;
            let last = page.is_last();
            rows.extend(page.data);
            if last {
                break;
            }
        }
        Ok(rows)
    }

    /// One page of a pricing product for `date`. Needs an API key.
    pub async fn pricing_page(
        &self,
        product: PricingProduct,
        date: NaiveDate,
        query: &DataExchangeQuery,
    ) -> Result<Page> {
        self.data_exchange_page(&product.path(date), query).await
    }

    /// One page of a load product for `date`. Needs the LGI key (or the Pricing key as a fallback).
    pub async fn load_page(
        &self,
        product: LoadProduct,
        date: NaiveDate,
        query: &DataExchangeQuery,
    ) -> Result<Page> {
        self.data_exchange_page(&product.path(date), query).await
    }

    /// Every page of a load product for `date`, rows concatenated.
    pub async fn load_all_pages(
        &self,
        product: LoadProduct,
        date: NaiveDate,
        query: &DataExchangeQuery,
    ) -> Result<Vec<Value>> {
        self.data_exchange_all_pages(&product.path(date), query)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_paths() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
        assert_eq!(
            PricingProduct::DayAheadExPost.path(d),
            "pricing/v1/day-ahead/2026-11-16/lmp-expost"
        );
        assert_eq!(
            PricingProduct::RealTimeExAnte.path(d),
            "pricing/v1/real-time/2026-11-16/lmp-exante"
        );
    }

    #[test]
    fn load_product_paths() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
        assert_eq!(
            LoadProduct::RealTimeActual.path(d),
            "lgi/v1/real-time/2026-11-16/demand/actual"
        );
        assert_eq!(
            LoadProduct::RealTimeForecast.path(d),
            "lgi/v1/real-time/2026-11-16/demand/forecast"
        );
        assert_eq!(
            LoadProduct::DayAheadDemand.path(d),
            "lgi/v1/day-ahead/2026-11-16/demand"
        );
        assert_eq!(
            LoadProduct::MediumTermForecast.path(d),
            "lgi/v1/forecast/2026-11-16/load"
        );
    }

    #[test]
    fn last_page_detection() {
        let mk = |last, n, total| Page {
            data: vec![],
            page: PageInfo {
                last_page: last,
                page_number: n,
                total_pages: total,
                ..PageInfo::default()
            },
        };
        assert!(mk(Some(true), Some(1), Some(5)).is_last());
        assert!(!mk(Some(false), Some(1), Some(5)).is_last());
        assert!(!mk(None, Some(1), Some(5)).is_last());
        // One-based: page 4 of 5 is not the last; page 5 of 5 is.
        assert!(!mk(None, Some(4), Some(5)).is_last());
        assert!(mk(None, Some(5), Some(5)).is_last());
        assert!(mk(None, Some(1), Some(1)).is_last());
        assert!(mk(None, None, None).is_last());
    }

    #[test]
    fn page_override_replaces_an_earlier_page_param() {
        let q = DataExchangeQuery::new().param("a", "1").page_number(9);
        let got = q.with_page(2);
        assert_eq!(
            got,
            vec![("a".into(), "1".into()), ("pageNumber".into(), "2".into())]
        );
    }
}
