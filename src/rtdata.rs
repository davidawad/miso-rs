//! Real-time data endpoints and response models.

mod lmp;
mod system;

pub use lmp::{
    AncillaryMcp, ExAnteLmp, FiveMinuteLmp, FiveMinuteWindow, HubLmp, LmpConsolidatedTable,
    NodePrice, PriceBlock, ZoneMcp,
};
pub use system::{
    AcePoint, BindingConstraint, ForecastVsActual, FuelEntry, FuelMix, FuelMixView, HourlyMw,
    HourlyPoint, LoadPoint, NetActualInterchange, NetScheduledInterchange, Renewable, SnapshotItem,
    TotalLoad,
};

use serde_json::Value;

use crate::{Client, Result};

macro_rules! json_endpoint {
    ($name:ident, $path:literal, $description:literal) => {
        impl Client {
            #[doc = $description]
            pub async fn $name(&self) -> Result<Vec<Value>> {
                let value = self.public_api_value($path).await?;
                serde_json::from_value(value).map_err(|error| crate::Error::decode($path, error))
            }
        }
    };
}

json_endpoint!(
    csat_next_day_short_term_reserve_requirement,
    "api/CsatNextDayShortTermReserveRequirement",
    "The next-day short-term reserve requirement by region."
);
json_endpoint!(
    csat_supply_demand,
    "api/CsatSupplyDemand",
    "The CSAT supply and demand time series."
);
json_endpoint!(
    csat_real_time_reserve_margin,
    "api/CsatRealTimeReserveMargin",
    "The real-time reserve margin time series."
);
json_endpoint!(
    wind_solar_combined,
    "api/WindSolar/GetCombined",
    "Combined wind and solar generation and forecast data."
);
json_endpoint!(
    nai_five_minute,
    "api/Interchange/GetNai/FiveMinute",
    "Five-minute net actual interchange."
);
json_endpoint!(
    nai_imports,
    "api/Interchange/GetNai/Imports",
    "Net actual interchange imports."
);
json_endpoint!(
    nsi_one_minute,
    "api/Interchange/GetNsi/OneMinute",
    "One-minute net scheduled interchange."
);
json_endpoint!(
    nsi_five_minute,
    "api/Interchange/GetNsi/FiveMinute",
    "Five-minute net scheduled interchange."
);
json_endpoint!(
    nsi_miso,
    "api/Interchange/GetNsi/MISO",
    "MISO net scheduled interchange."
);
json_endpoint!(
    nsi_miso_one_minute,
    "api/Interchange/GetNsi/MISOOneMinute",
    "One-minute MISO net scheduled interchange."
);
json_endpoint!(
    nsi_miso_five_minute,
    "api/Interchange/GetNsi/MISOFiveMinute",
    "Five-minute MISO net scheduled interchange."
);
json_endpoint!(
    regional_directional_transfer,
    "api/RegionalDirectionalTransfer",
    "Regional directional transfer values."
);
json_endpoint!(
    generation_outages_five_day_window,
    "api/GenerationOutages/GetGenerationOutagesPlusMinusFiveDays",
    "Generation outages in the five-day window around the current date."
);
json_endpoint!(
    subregional_binding_constraints,
    "api/BindingConstraints/SubRegional",
    "Real-time subregional power-balance binding constraints."
);
json_endpoint!(
    reserve_binding_constraints,
    "api/BindingConstraints/Reserve",
    "Reserve-product binding constraints."
);
json_endpoint!(
    coordinated_transaction_scheduling,
    "api/CoordinatedTransactionScheduling",
    "Coordinated transaction scheduling data."
);
json_endpoint!(
    real_time_rsg_commitments,
    "api/RealTimeRSGCommitments/",
    "Real-time RSG commitments."
);
