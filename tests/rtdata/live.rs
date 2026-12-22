//! Live checks against MISO's public hosts. Run with `cargo test -p miso -- --ignored --nocapture`.
//!
//! Each test prints sample values; those are what the README's "Verified" section records.
//!
//! NEVER run these in public CI: they hit MISO's website hosts, whose terms bar automated access. Use your own credentials on your own machine.

#![cfg(feature = "miso-public-web")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failed expectation should abort the test"
)]

use chrono::{Duration, NaiveDate, Utc};
use miso::{
    Client, Component, Error, FiveMinuteWindow, FuelMixView, LmpReportKind, NodeType, Renewable,
};

fn client() -> Client {
    Client::builder()
        .user_agent("miso-live-tests (+https://example.invalid)")
        .build()
        .expect("client")
}

/// MISO's market day is on EST (UTC-5).
fn market_today() -> NaiveDate {
    (Utc::now() - Duration::hours(5)).date_naive()
}

#[tokio::test]
#[ignore = "network"]
async fn live_ex_ante_lmp() {
    let p = client().ex_ante_lmp().await.expect("ex-ante");
    let hub = p.hub("ARKANSAS.HUB").expect("ARKANSAS.HUB");
    println!(
        "ex-ante {} {} LMP={} loss={} cong={}",
        p.ref_id, hub.name, hub.lmp, hub.loss, hub.congestion
    );
    assert!(p.hubs.len() >= 8);
    assert!(hub.lmp.abs() < 5000.0);
}

#[tokio::test]
#[ignore = "network"]
async fn live_consolidated_table_and_five_minute() {
    let c = client();
    let t = c.lmp_consolidated_table().await.expect("table");
    println!(
        "consolidated {} five-min nodes={} da-expost block={} nodes={}",
        t.ref_id,
        t.five_minute.nodes.len(),
        t.day_ahead_ex_post.label,
        t.day_ahead_ex_post.nodes.len()
    );
    assert!(t.five_minute.nodes.len() > 100);
    let current = c
        .five_minute_ex_post_lmp(FiveMinuteWindow::Current)
        .await
        .expect("current");
    println!(
        "five-min current rows={} first={:?}",
        current.len(),
        current.first()
    );
    assert!(current.len() > 1000);
    let prev = c
        .five_minute_ex_post_lmp(FiveMinuteWindow::Previous)
        .await
        .expect("previous");
    assert!(prev.len() > 1000);
    assert!(prev[0].interval < current[0].interval);
}

#[tokio::test]
#[ignore = "network"]
async fn live_system_conditions() {
    let c = client();
    let mix = c.fuel_mix(FuelMixView::Latest).await.expect("fuel mix");
    let sum: f64 = mix.entries.iter().map(|e| e.mw).sum();
    println!(
        "fuel mix {} total={} sum-of-parts={sum}",
        mix.ref_id, mix.total_mw
    );
    assert!(mix.entries.len() >= 6);
    let load = c.total_load().await.expect("load");
    println!(
        "load {} cleared[0]={:?} actual.last={:?}",
        load.ref_id,
        load.cleared.first(),
        load.actual.last()
    );
    assert_eq!(load.cleared.len(), 24);
    let wind = c.forecast_vs_actual(Renewable::Wind).await.expect("wind");
    println!("wind hours={} first={:?}", wind.len(), wind.first());
    assert!(wind.len() >= 24);
    let mcp = c.ancillary_services_mcp().await.expect("mcp");
    println!("mcp {} zones={}", mcp.ref_id, mcp.zones.len());
    println!("NAI {:?}", c.net_actual_interchange().await.expect("nai"));
    println!(
        "NSI {:?}",
        c.net_scheduled_interchange().await.expect("nsi").flows_mw
    );
    println!("snapshot {:?}", c.snapshot().await.expect("snapshot"));
    println!(
        "constraints {}",
        c.binding_constraints().await.expect("bc").len()
    );
    println!("ace samples {}", c.ace().await.expect("ace").len());
}

#[tokio::test]
#[ignore = "network"]
async fn live_market_reports() {
    let c = client();
    let day = market_today() - Duration::days(2);
    for kind in [
        LmpReportKind::DayAheadExPost,
        LmpReportKind::DayAheadExAnte,
        LmpReportKind::RealTimePrelim,
    ] {
        let r = c.lmp_report(kind, day).await.expect("report");
        println!(
            "{kind:?} {day}: rows={} ARKANSAS.HUB HE1={:?} hubs={}",
            r.rows.len(),
            r.lmp("ARKANSAS.HUB", 1),
            r.lmp_rows(&NodeType::Hub).count()
        );
        assert_eq!(r.market_date, day);
        assert!(r.rows.len() > 1000);
        assert!(r.series("ARKANSAS.HUB", Component::Lmp).is_some());
    }
    let old = NaiveDate::from_ymd_opt(2026, 6, 1).expect("date");
    let fin = c
        .lmp_report(LmpReportKind::RealTimeFinal, old)
        .await
        .expect("final");
    println!(
        "RealTimeFinal {old}: ARKANSAS.HUB HE1={:?}",
        fin.lmp("ARKANSAS.HUB", 1)
    );
}

#[tokio::test]
#[ignore = "network"]
async fn live_retired_broker() {
    let c = client();
    let err = c.data_broker("getfuelmix").await.expect_err("retired");
    println!("broker: {err}");
    assert!(matches!(err, Error::NoData { .. }));
}

macro_rules! live_endpoint {
    ($test_name:ident, $endpoint:literal, $params:expr) => {
        #[tokio::test]
        #[ignore = "network; live check"]
        async fn $test_name() {
            let value = client()
                .call($endpoint, &$params)
                .await
                .expect(concat!("endpoint ", $endpoint));
            println!("{}: {}", $endpoint, value);
        }
    };
}

live_endpoint!(live_manifest_ex_ante, "ex-ante-lmp", serde_json::json!({}));
live_endpoint!(
    live_manifest_lmp_table,
    "lmp-consolidated-table",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_five_current,
    "five-minute-ex-post-current",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_five_previous,
    "five-minute-ex-post-previous",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_five_rolling,
    "five-minute-ex-post-rolling",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_ancillary,
    "ancillary-mcp",
    serde_json::json!({})
);
live_endpoint!(live_manifest_fuel_mix, "fuel-mix", serde_json::json!({}));
live_endpoint!(
    live_manifest_total_load,
    "total-load",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_wind_fva,
    "wind-forecast-vs-actual",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_solar_fva,
    "solar-forecast-vs-actual",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_wind_forecast,
    "wind-forecast",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_wind_actual,
    "wind-actual",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_solar_forecast,
    "solar-forecast",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_solar_actual,
    "solar-actual",
    serde_json::json!({})
);
live_endpoint!(live_manifest_nai, "nai", serde_json::json!({}));
live_endpoint!(live_manifest_nsi, "nsi", serde_json::json!({}));
live_endpoint!(
    live_manifest_binding_constraints,
    "binding-constraints",
    serde_json::json!({})
);
live_endpoint!(live_manifest_ace, "ace", serde_json::json!({}));
live_endpoint!(live_manifest_snapshot, "snapshot", serde_json::json!({}));
live_endpoint!(
    live_manifest_giqueue,
    "giqueue-projects",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_other_public_api,
    "public-api",
    serde_json::json!({"path":"/api/RegionalDirectionalTransfer"})
);
live_endpoint!(
    live_manifest_market_report,
    "market-report",
    serde_json::json!({"file_name":"20261116_da_expost_lmp.csv"})
);

live_endpoint!(
    live_manifest_csat_next_day_reserve,
    "csat-next-day-short-term-reserve-requirement",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_csat_supply_demand,
    "csat-supply-demand",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_csat_reserve_margin,
    "csat-real-time-reserve-margin",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_fuel_mix_today,
    "fuel-mix-today",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_fuel_mix_yesterday,
    "fuel-mix-yesterday",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_wind_solar_combined,
    "wind-solar-combined",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_nai_five_minute,
    "nai-five-minute",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_nai_imports,
    "nai-imports",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_nsi_one_minute,
    "nsi-one-minute",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_nsi_five_minute,
    "nsi-five-minute",
    serde_json::json!({})
);
live_endpoint!(live_manifest_nsi_miso, "nsi-miso", serde_json::json!({}));
live_endpoint!(
    live_manifest_nsi_miso_one_minute,
    "nsi-miso-one-minute",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_nsi_miso_five_minute,
    "nsi-miso-five-minute",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_regional_directional_transfer,
    "regional-directional-transfer",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_generation_outages,
    "generation-outages-five-day-window",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_subregional_constraints,
    "binding-constraints-subregional",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_reserve_constraints,
    "binding-constraints-reserve",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_coordinated_scheduling,
    "coordinated-transaction-scheduling",
    serde_json::json!({})
);
live_endpoint!(
    live_manifest_rsg_commitments,
    "realtime-rsg-commitments",
    serde_json::json!({})
);

live_endpoint!(
    live_manifest_broker,
    "data-broker",
    serde_json::json!({"messageType":"getfuelmix"})
);
