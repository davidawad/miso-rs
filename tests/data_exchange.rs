//! The keyed Data Exchange API (feature `miso-dataexchange`, untested against the live service: no account).

#![cfg(feature = "miso-dataexchange")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failed expectation should abort the test"
)]

mod common;

use chrono::NaiveDate;
use common::{fixture, Reply, Server};
use miso::{
    Client, DataExchangeProduct, DataExchangeQuery, Endpoints, Error, LoadProduct, PricingProduct,
};

#[test]
fn typed_products_cover_manifest_and_have_fixtures() {
    let products = [
        DataExchangeProduct::PricingDayAheadExPost,
        DataExchangeProduct::PricingDayAheadExAnte,
        DataExchangeProduct::PricingRealTimeExAnte,
        DataExchangeProduct::PricingRealTimeExPost,
        DataExchangeProduct::LoadRealTimeActual,
        DataExchangeProduct::LoadRealTimeForecast,
        DataExchangeProduct::LoadDayAheadDemand,
        DataExchangeProduct::LoadMediumTermForecast,
        DataExchangeProduct::PricingDayAheadAsmExAnte,
        DataExchangeProduct::PricingDayAheadAsmExPost,
        DataExchangeProduct::PricingRealTimeAsmExAnte,
        DataExchangeProduct::PricingRealTimeAsmExPost,
        DataExchangeProduct::PricingRealTimeAsmSummary,
        DataExchangeProduct::PricingNodeReference,
        DataExchangeProduct::DayAheadGenerationPhysical,
        DataExchangeProduct::DayAheadGenerationVirtual,
        DataExchangeProduct::DayAheadGenerationFuelType,
        DataExchangeProduct::DayAheadGenerationOfferedEcoMax,
        DataExchangeProduct::DayAheadGenerationOfferedEcoMin,
        DataExchangeProduct::DayAheadInterchangeNetScheduled,
        DataExchangeProduct::RealTimeLoadStateEstimator,
        DataExchangeProduct::RealTimeGenerationCleared,
        DataExchangeProduct::RealTimeGenerationCommittedEcoMax,
        DataExchangeProduct::RealTimeGenerationFuelOnMargin,
        DataExchangeProduct::RealTimeGenerationFuelType,
        DataExchangeProduct::RealTimeGenerationOfferedEcoMax,
        DataExchangeProduct::RealTimeInterchangeNetActual,
        DataExchangeProduct::RealTimeInterchangeNetScheduled,
        DataExchangeProduct::RealTimeBindingConstraints,
        DataExchangeProduct::RealTimeOutages,
        DataExchangeProduct::ForecastOutages,
        DataExchangeProduct::HistoricalInterchangeNetScheduled,
    ];
    let manifest: serde_json::Value =
        serde_json::from_str(miso::ENDPOINTS_JSON).expect("valid endpoint manifest");
    let entries: Vec<_> = manifest
        .as_array()
        .expect("manifest array")
        .iter()
        .filter(|entry| entry["host"] == "data_exchange")
        .collect();
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");

    assert_eq!(products.len(), 32);
    assert_eq!(entries.len(), products.len());
    for product in products {
        let entry = entries
            .iter()
            .find(|entry| entry["id"] == product.id())
            .unwrap_or_else(|| panic!("{} missing from manifest", product.id()));
        let expected = entry["path"]
            .as_str()
            .expect("manifest path")
            .replace("{date}", "2026-11-16")
            .trim_start_matches('/')
            .to_owned();
        assert_eq!(product.path(date), expected, "route for {}", product.id());
        let fixture_bytes = fixture(&format!("{}.json", product.id()));
        let payload: serde_json::Value =
            serde_json::from_slice(&fixture_bytes).expect("fixture JSON");
        assert_eq!(payload["data"][0]["product"], product.id());
        assert_eq!(payload["page"]["pageNumber"], 1);
    }
}

#[tokio::test]
async fn data_exchange_requires_a_key_and_sends_it_in_the_gateway_header() {
    let server = Server::start(vec![(
        "/pricing/v1/day-ahead/2026-11-16/lmp-expost",
        vec![
            Reply::ok(fixture("pricing_page.json")),
            Reply::ok(r#"{"data":[{"node":"B","lmp":2.5}],"page":{"pageNumber":2,"totalPages":2,"lastPage":true}}"#),
        ],
    )])
    .await;
    let eps = Endpoints::all_at(&server.base);
    let keyless = Client::builder()
        .endpoints(eps.clone())
        .build()
        .expect("client");
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
    let q = DataExchangeQuery::new();
    let err = keyless
        .pricing_page(PricingProduct::DayAheadExPost, date, &q)
        .await
        .expect_err("no key");
    assert!(matches!(err, Error::MissingApiKey), "{err}");
    assert!(
        server.requests().is_empty(),
        "nothing is sent without a key"
    );

    let keyed = Client::builder()
        .endpoints(eps)
        .api_key("secret-key")
        .build()
        .expect("client");
    let rows = keyed
        .data_exchange_all_pages(&PricingProduct::DayAheadExPost.path(date), &q)
        .await
        .expect("pages");
    assert_eq!(rows.len(), 2);
    let seen = server.requests();
    assert_eq!(seen.len(), 2);
    assert_eq!(
        seen[0]
            .headers
            .get("ocp-apim-subscription-key")
            .map(String::as_str),
        Some("secret-key")
    );
    // One-based paging: the first request asks for page 1, the second for page 2.
    assert!(
        seen[0].target.contains("pageNumber=1"),
        "{}",
        seen[0].target
    );
    assert!(
        seen[1].target.contains("pageNumber=2"),
        "{}",
        seen[1].target
    );
}

/// Without `lastPage`, paging stops at `pageNumber == totalPages` (one-based), not one early.
#[tokio::test]
async fn paging_without_last_page_reads_every_one_based_page() {
    let server = Server::start(vec![(
        "/pricing/v1/real-time/2026-11-16/lmp-expost",
        vec![
            Reply::ok(r#"{"data":[{"n":1}],"page":{"pageNumber":1,"totalPages":3}}"#),
            Reply::ok(r#"{"data":[{"n":2}],"page":{"pageNumber":2,"totalPages":3}}"#),
            Reply::ok(r#"{"data":[{"n":3}],"page":{"pageNumber":3,"totalPages":3}}"#),
        ],
    )])
    .await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .api_key("k")
        .build()
        .expect("client");
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
    let rows = client
        .data_exchange_all_pages(
            &PricingProduct::RealTimeExPost.path(date),
            &DataExchangeQuery::new(),
        )
        .await
        .expect("pages");
    assert_eq!(rows.len(), 3, "all three pages, the last included");
    assert_eq!(server.requests().len(), 3);
}

#[tokio::test]
async fn typed_product_page_defaults_to_one_and_honors_explicit_page() {
    let server = Server::start(vec![(
        "/pricing/v1/day-ahead/2026-11-16/asm-expost",
        vec![Reply::ok(
            r#"{"data":[],"page":{"pageNumber":1,"lastPage":true}}"#,
        )],
    )])
    .await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .api_key("pricing-key")
        .build()
        .expect("client");
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
    client
        .data_exchange_product_page(
            DataExchangeProduct::PricingDayAheadAsmExPost,
            date,
            &DataExchangeQuery::new(),
        )
        .await
        .expect("default page");
    client
        .data_exchange_product_page(
            DataExchangeProduct::PricingDayAheadAsmExPost,
            date,
            &DataExchangeQuery::new().page_number(3),
        )
        .await
        .expect("explicit page");

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(
        requests[0].target.contains("pageNumber=1"),
        "{}",
        requests[0].target
    );
    assert!(
        requests[1].target.contains("pageNumber=3"),
        "{}",
        requests[1].target
    );
}

/// The load path (`lgi/v1`) uses the LGI product key, sends the caller's parameters and pages.
#[tokio::test]
async fn load_path_uses_the_lgi_key_and_pages() {
    let server = Server::start(vec![(
        "/lgi/v1/real-time/2026-11-16/demand/actual",
        vec![
            Reply::ok(r#"{"data":[{"timeInterval":{"start":"2026-11-16T00:00:00","end":"2026-11-16T01:00:00"},"region":"MISO","load":71234.5}],"page":{"pageNumber":1,"pageSize":1,"totalElements":2,"totalPages":2,"lastPage":false}}"#),
            Reply::ok(r#"{"data":[{"timeInterval":{"start":"2026-11-16T01:00:00","end":"2026-11-16T02:00:00"},"region":"MISO","load":70011.0}],"page":{"pageNumber":2,"pageSize":1,"totalElements":2,"totalPages":2,"lastPage":true}}"#),
        ],
    )])
    .await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .api_key("pricing-key")
        .lgi_api_key("lgi-key")
        .build()
        .expect("client");
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("date");
    let q = DataExchangeQuery::new()
        .param("timeResolution", "hourly")
        .param("geoResolution", "rto");
    let rows = client
        .load_all_pages(LoadProduct::RealTimeActual, date, &q)
        .await
        .expect("pages");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["load"], 70011.0);
    let seen = server.requests();
    assert_eq!(seen.len(), 2);
    for s in &seen {
        assert_eq!(
            s.headers
                .get("ocp-apim-subscription-key")
                .map(String::as_str),
            Some("lgi-key"),
            "the LGI key, not the pricing key"
        );
        assert!(s.target.contains("timeResolution=hourly"), "{}", s.target);
    }
    assert!(
        seen[0].target.contains("pageNumber=1"),
        "{}",
        seen[0].target
    );

    // With only the pricing key, load paths fall back to it.
    let pricing_only = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .api_key("pricing-key")
        .build()
        .expect("client");
    pricing_only
        .load_page(LoadProduct::RealTimeActual, date, &q)
        .await
        .expect("page");
    let last = server.requests().pop().expect("a request");
    assert_eq!(
        last.headers
            .get("ocp-apim-subscription-key")
            .map(String::as_str),
        Some("pricing-key")
    );

    // With no key at all, nothing is sent.
    let before = server.requests().len();
    let keyless = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .build()
        .expect("client");
    let err = keyless
        .load_page(LoadProduct::DayAheadDemand, date, &q)
        .await
        .expect_err("no key");
    assert!(matches!(err, Error::MissingApiKey), "{err}");
    assert_eq!(server.requests().len(), before);
}

/// A date query remains a query for endpoints whose route template has no `{date}` segment.
#[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
#[tokio::test]
async fn generic_aggregated_pnode_call_keeps_optional_date_query() {
    let server = Server::start(vec![(
        "/pricing/v1/aggregated-pnode",
        vec![Reply::ok(r#"{"data":[{"node":"ALTW.WELLS1","nodeType":"Hubs"}],"page":{"pageNumber":1,"lastPage":true}}"#)],
    )])
    .await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .api_key("pricing-key")
        .build()
        .expect("client");
    client
        .call(
            "pricing-node-reference",
            &serde_json::json!({"date":"2026-11-16","pageNumber":1}),
        )
        .await
        .expect("aggregated pnode response");
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].target.contains("date=2026-11-16"),
        "{}",
        requests[0].target
    );
}

/// Needs a MISO account we do not have: untested. Live: never run in public CI.
#[tokio::test]
#[ignore = "needs MISO_API_KEY (no account); the feature is untested"]
async fn live_data_exchange_needs_a_key() {
    let keyless = Client::new()
        .expect("client")
        .data_exchange_page(
            "pricing/v1/day-ahead/2026-11-16/lmp-expost",
            &DataExchangeQuery::new(),
        )
        .await
        .expect_err("no key");
    assert!(matches!(keyless, Error::MissingApiKey));
}
