//! Every typed endpoint, decoded from a small real response served by an in-process server.

#![cfg(feature = "miso-public-web")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failed expectation should abort the test"
)]

mod common;
#[path = "rtdata/live.rs"]
mod live;

use chrono::NaiveDate;
use common::{fixture, Reply, Server};
use miso::{
    Client, Component, Endpoints, Error, FiveMinuteWindow, FuelMixView, LmpReportKind, NodeType,
    Renewable, RetryPolicy,
};

async fn client_for(routes: Vec<(&str, Vec<Reply>)>) -> (Client, Server) {
    let server = Server::start(routes).await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .retry(RetryPolicy::none())
        .build()
        .expect("client");
    (client, server)
}

fn ok(path_fixture: &str) -> Vec<Reply> {
    vec![Reply::ok(fixture(path_fixture))]
}

macro_rules! json_endpoint_fixture_test {
    ($test_name:ident, $method:ident, $path:literal, $fixture:literal) => {
        #[tokio::test]
        async fn $test_name() {
            let (client, server) = client_for(vec![($path, ok($fixture))]).await;
            let value = client.$method().await.expect("decode JSON endpoint");
            assert!(
                value.len() <= 1,
                "fixture contains at most one synthetic row"
            );
            assert_eq!(server.seen.lock().expect("requests")[0].target, $path);
        }
    };
}

json_endpoint_fixture_test!(
    csat_reserve_requirement_uses_its_route,
    csat_next_day_short_term_reserve_requirement,
    "/api/CsatNextDayShortTermReserveRequirement",
    "csat_next_day_reserve.json"
);
json_endpoint_fixture_test!(
    csat_supply_demand_uses_its_route,
    csat_supply_demand,
    "/api/CsatSupplyDemand",
    "csat_supply_demand.json"
);
json_endpoint_fixture_test!(
    csat_reserve_margin_uses_its_route,
    csat_real_time_reserve_margin,
    "/api/CsatRealTimeReserveMargin",
    "csat_reserve_margin.json"
);
json_endpoint_fixture_test!(
    combined_wind_solar_uses_its_route,
    wind_solar_combined,
    "/api/WindSolar/GetCombined",
    "wind_solar_combined.json"
);
json_endpoint_fixture_test!(
    nai_five_minute_uses_its_route,
    nai_five_minute,
    "/api/Interchange/GetNai/FiveMinute",
    "nai_five_minute.json"
);
json_endpoint_fixture_test!(
    nai_imports_uses_its_route,
    nai_imports,
    "/api/Interchange/GetNai/Imports",
    "nai_imports.json"
);
json_endpoint_fixture_test!(
    nsi_one_minute_uses_its_route,
    nsi_one_minute,
    "/api/Interchange/GetNsi/OneMinute",
    "nsi_one_minute.json"
);
json_endpoint_fixture_test!(
    nsi_five_minute_uses_its_route,
    nsi_five_minute,
    "/api/Interchange/GetNsi/FiveMinute",
    "nsi_five_minute.json"
);
json_endpoint_fixture_test!(
    nsi_miso_uses_its_route,
    nsi_miso,
    "/api/Interchange/GetNsi/MISO",
    "nsi_miso.json"
);
json_endpoint_fixture_test!(
    nsi_miso_one_minute_uses_its_route,
    nsi_miso_one_minute,
    "/api/Interchange/GetNsi/MISOOneMinute",
    "nsi_miso_one_minute.json"
);
json_endpoint_fixture_test!(
    nsi_miso_five_minute_uses_its_route,
    nsi_miso_five_minute,
    "/api/Interchange/GetNsi/MISOFiveMinute",
    "nsi_miso_five_minute.json"
);
json_endpoint_fixture_test!(
    regional_directional_transfer_uses_its_route,
    regional_directional_transfer,
    "/api/RegionalDirectionalTransfer",
    "regional_directional_transfer.json"
);
json_endpoint_fixture_test!(
    generation_outages_uses_its_route,
    generation_outages_five_day_window,
    "/api/GenerationOutages/GetGenerationOutagesPlusMinusFiveDays",
    "generation_outages.json"
);
json_endpoint_fixture_test!(
    subregional_constraints_uses_its_route,
    subregional_binding_constraints,
    "/api/BindingConstraints/SubRegional",
    "binding_constraints_subregional.json"
);
json_endpoint_fixture_test!(
    reserve_constraints_uses_its_route,
    reserve_binding_constraints,
    "/api/BindingConstraints/Reserve",
    "binding_constraints_reserve.json"
);
json_endpoint_fixture_test!(
    coordinated_scheduling_uses_its_route,
    coordinated_transaction_scheduling,
    "/api/CoordinatedTransactionScheduling",
    "coordinated_transaction_scheduling.json"
);
json_endpoint_fixture_test!(
    rsg_commitments_uses_its_route,
    real_time_rsg_commitments,
    "/api/RealTimeRSGCommitments/",
    "rsg_commitments.json"
);

#[tokio::test]
async fn remaining_typed_rtdata_routes_use_their_own_fixtures() {
    let (client, server) = client_for(vec![
        (
            "/api/MarketPricing/GetRealTimeFiveMinExPost/Previous",
            ok("five_min_previous.json"),
        ),
        (
            "/api/MarketPricing/GetRealTimeFiveMinExPost/Rolling",
            ok("five_min_rolling.json"),
        ),
        ("/api/FuelMix/Yesterday", ok("fuel_mix_yesterday.json")),
        (
            "/api/WindSolar/getsolar",
            ok("solar_forecast_vs_actual.json"),
        ),
        ("/api/WindSolar/getsolarforecast", ok("solar_forecast.json")),
        ("/api/WindSolar/getwindactual", ok("wind_actual.json")),
    ])
    .await;

    for window in [FiveMinuteWindow::Previous, FiveMinuteWindow::Rolling] {
        let rows = client
            .five_minute_ex_post_lmp(window)
            .await
            .expect("decode five-minute window");
        assert!(!rows.is_empty(), "fixture includes one synthetic interval");
    }
    client
        .fuel_mix(FuelMixView::Yesterday)
        .await
        .expect("decode yesterday fuel mix");
    client
        .forecast_vs_actual(Renewable::Solar)
        .await
        .expect("decode solar forecast vs actual");
    client
        .renewable_forecast(Renewable::Solar)
        .await
        .expect("decode solar forecast");
    client
        .renewable_actual(Renewable::Wind)
        .await
        .expect("decode wind actual");

    let targets: Vec<_> = server
        .requests()
        .into_iter()
        .map(|request| request.target)
        .collect();
    assert_eq!(targets.len(), 6);
}

#[tokio::test]
async fn ex_ante_lmp_decodes_hubs() {
    let (c, _s) = client_for(vec![(
        "/api/MarketPricing/GetExAnteLmp",
        ok("ex_ante_lmp.json"),
    )])
    .await;
    let p = c.ex_ante_lmp().await.expect("decode");
    assert_eq!(p.hubs.len(), 9);
    let hub = p.hub("ARKANSAS.HUB").expect("hub present");
    assert_eq!((hub.lmp, hub.loss, hub.congestion), (-16.36, -0.84, -29.89));
    assert_eq!(
        p.interval_utc().expect("interval").to_rfc3339(),
        "2026-11-18T06:10:00+00:00"
    );
}

#[tokio::test]
async fn consolidated_table_decodes_all_four_blocks() {
    let (c, _s) = client_for(vec![(
        "/api/MarketPricing/GetLmpConsolidatedTable",
        ok("lmp_consolidated_table.json"),
    )])
    .await;
    let t = c.lmp_consolidated_table().await.expect("decode");
    let five = t.five_minute.node("NIPS.NIPS").expect("node");
    assert_eq!((five.lmp, five.mcc), (27.09, 11.96));
    assert_eq!(five.reg_mcp, Some(0.0));
    let hourly = t.hourly_integrated.node("NIPS.NIPS").expect("hourly node");
    assert!(
        hourly.reg_mcp.is_none(),
        "hourly blocks carry no ancillary prices"
    );
    assert!(t.day_ahead_ex_post.label.starts_with("HE"));
    assert!(t.day_ahead_ex_ante.node("NIPS.NIPS").is_some());
}

#[tokio::test]
async fn five_minute_expost_decodes_rows_and_utc() {
    let (c, _s) = client_for(vec![(
        "/api/MarketPricing/GetRealTimeFiveMinExPost/Current",
        ok("five_min_current.json"),
    )])
    .await;
    let rows = c
        .five_minute_ex_post_lmp(FiveMinuteWindow::Current)
        .await
        .expect("decode");
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].node, "AMIL.GRTPLAINS");
    assert_eq!(
        (rows[0].lmp, rows[0].mlc, rows[0].mcc),
        (18.60, -0.54, 4.75)
    );
    assert_eq!(
        rows[0].interval_utc().to_rfc3339(),
        "2026-11-18T06:05:00+00:00"
    );
}

#[tokio::test]
async fn ancillary_and_fuel_mix_and_load() {
    let (c, _s) = client_for(vec![
        (
            "/api/MarketPricing/GetAncillaryServicesMcp",
            ok("ancillary_mcp.json"),
        ),
        ("/api/FuelMix", ok("fuel_mix.json")),
        ("/api/FuelMix/Today", ok("fuel_mix_today.json")),
        ("/api/RealTimeTotalLoad", ok("total_load.json")),
    ])
    .await;
    let mcp = c.ancillary_services_mcp().await.expect("mcp");
    assert_eq!(mcp.zones.len(), 2);
    assert_eq!(mcp.zones[0].zone, 1);
    assert_eq!(mcp.market_day, "11-18-2026");

    let mix = c.fuel_mix(FuelMixView::Latest).await.expect("mix");
    assert_eq!(mix.total_mw, 69656.0);
    let wind = mix
        .entries
        .iter()
        .find(|e| e.category == "Wind")
        .expect("wind");
    assert_eq!(wind.mw, 22732.0);
    let negative = mix
        .entries
        .iter()
        .find(|e| e.category == "Imports")
        .expect("imports");
    assert_eq!(negative.mw, -893.0);
    let today = c.fuel_mix(FuelMixView::Today).await.expect("today");
    assert_ne!(today.latest().len(), 0, "latest interval has entries");

    let load = c.total_load().await.expect("load");
    assert_eq!(load.cleared.len(), 4);
    assert_eq!(
        (load.cleared[0].hour_ending, load.cleared[0].mw),
        (1, 67686.0)
    );
    assert_eq!(load.forecast[0].mw, 68687.0);
    assert_eq!(load.actual[1].time, "00:05");
}

#[tokio::test]
async fn wind_solar_interchange_and_misc() {
    let (c, _s) = client_for(vec![
        ("/api/WindSolar/getwind", ok("wind_forecast_vs_actual.json")),
        ("/api/WindSolar/getwindforecast", ok("wind_forecast.json")),
        ("/api/WindSolar/getsolaractual", ok("solar_actual.json")),
        ("/api/Interchange/GetNai", ok("nai.json")),
        ("/api/Interchange/GetNsi", ok("nsi.json")),
        ("/api/Snapshot", ok("snapshot.json")),
        (
            "/api/BindingConstraints/RealTime",
            ok("binding_constraints.json"),
        ),
        ("/api/Ace", ok("ace.json")),
    ])
    .await;
    let fva = c.forecast_vs_actual(Renewable::Wind).await.expect("fva");
    assert_eq!(fva.len(), 3);
    assert_eq!(
        (fva[0].forecast_mw, fva[0].actual_mw),
        (25497.0, Some(22139.58))
    );
    assert_eq!(fva[1].actual_mw, None, "future hours have no actual yet");
    assert_eq!(
        c.renewable_forecast(Renewable::Wind).await.expect("fc")[0].mw,
        25497.0
    );
    assert_eq!(
        c.renewable_actual(Renewable::Solar).await.expect("act")[0].mw,
        -50.58
    );
    assert_eq!(c.net_actual_interchange().await.expect("nai").mw, 894.08);
    let nsi = c.net_scheduled_interchange().await.expect("nsi");
    assert_eq!(nsi.flows_mw["PJM"], 483.0);
    assert!(!nsi.flows_mw.contains_key("timestamp"));
    let snap = c.snapshot().await.expect("snapshot");
    assert_eq!(snap[1].title, "Current Demand (MW)");
    assert_eq!(snap[1].value, "70,688");
    let bc = c.binding_constraints().await.expect("bc");
    assert_eq!(bc.len(), 3);
    assert_eq!(bc[0].name, "BASE_ZPFTCH");
    assert_eq!(bc[0].price, Some(-38.9));
    assert_eq!(c.ace().await.expect("ace").len(), 3);
}

#[tokio::test]
async fn lmp_report_fetches_and_parses_by_date() {
    let (c, s) = client_for(vec![(
        "/marketreports/20261116_da_expost_lmp.csv",
        ok("da_expost_lmp_20261116.csv"),
    )])
    .await;
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
    let report = c
        .lmp_report(LmpReportKind::DayAheadExPost, date)
        .await
        .expect("report");
    assert_eq!(report.market_date, date);
    assert_eq!(report.lmp("ARKANSAS.HUB", 1), Some(21.76));
    assert_eq!(
        report
            .series("ARKANSAS.HUB", Component::Mcc)
            .map(<[_]>::len),
        Some(24)
    );
    assert_eq!(report.lmp_rows(&NodeType::Hub).count(), 3);
    assert_eq!(
        s.requests()[0].target,
        "/marketreports/20261116_da_expost_lmp.csv"
    );
}

#[tokio::test]
async fn unpublished_report_is_a_404_status_error() {
    let (c, _s) = client_for(vec![]).await;
    let date = NaiveDate::from_ymd_opt(2026, 11, 17).expect("date");
    let err = c
        .lmp_report(LmpReportKind::RealTimeFinal, date)
        .await
        .expect_err("404");
    assert!(matches!(err, Error::Status { status: 404, .. }), "{err}");
    assert!(!err.is_retryable());
}

#[tokio::test]
async fn legacy_data_broker_reports_no_data() {
    let (c, s) = client_for(vec![(
        "/MISORTWDDataBroker/DataBrokerServices.asmx",
        ok("data_broker_no_data.json"),
    )])
    .await;
    let err = c.data_broker("getfuelmix").await.expect_err("retired");
    assert!(matches!(err, Error::NoData { .. }), "{err}");
    assert!(s.requests()[0].target.contains("messageType=getfuelmix"));
}
