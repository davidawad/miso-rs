//! Contract checks for the checked-in endpoint inventory.

use miso::{endpoints, ENDPOINTS_JSON};
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn endpoint_manifest_has_unique_ids_and_required_metadata() {
    let rows = endpoints().expect("parse endpoint inventory");
    let rows = rows.as_array().expect("manifest array");
    let mut ids = BTreeSet::new();
    for row in rows {
        let id = row["id"].as_str().expect("endpoint id");
        assert!(ids.insert(id), "duplicate endpoint id {id}");
        for field in [
            "method",
            "path",
            "params",
            "auth",
            "cadence",
            "output",
            "terms",
            "family",
            "example_params",
        ] {
            assert!(!row[field].is_null(), "{id} missing {field}");
        }
        assert!(
            row["example_params"].is_object(),
            "{id} example_params must be an object"
        );
    }
    for id in [
        "giqueue-projects",
        "market-report",
        "data-broker",
        "csat-next-day-short-term-reserve-requirement",
        "csat-supply-demand",
        "csat-real-time-reserve-margin",
        "fuel-mix-today",
        "fuel-mix-yesterday",
        "wind-solar-combined",
        "nai-five-minute",
        "nai-imports",
        "nsi-one-minute",
        "nsi-five-minute",
        "nsi-miso",
        "nsi-miso-one-minute",
        "nsi-miso-five-minute",
        "regional-directional-transfer",
        "generation-outages-five-day-window",
        "binding-constraints-subregional",
        "binding-constraints-reserve",
        "coordinated-transaction-scheduling",
        "realtime-rsg-commitments",
    ] {
        assert!(ids.contains(id), "manifest lacks {id}");
    }
    assert_eq!(
        serde_json::from_str::<Value>(ENDPOINTS_JSON).expect("manifest JSON"),
        rows_value(rows)
    );
}

fn rows_value(rows: &[Value]) -> Value {
    Value::Array(rows.to_vec())
}

#[test]
#[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
fn endpoints_cli_emits_the_machine_readable_manifest() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_miso"))
        .args(["endpoints", "--json"])
        .output()
        .expect("run miso endpoints CLI");
    assert!(output.status.success(), "{:?}", output.stderr);
    let cli_rows: Value = serde_json::from_slice(&output.stdout).expect("CLI JSON");
    assert_eq!(cli_rows, endpoints().expect("library manifest"));
}

#[cfg(all(feature = "miso-public-web", feature = "miso-dataexchange"))]
#[tokio::test]
async fn generic_call_rejects_unknown_ids_without_network_access() {
    let error = miso::Client::new()
        .expect("client")
        .call("not-an-endpoint", &serde_json::json!({}))
        .await
        .expect_err("unknown ids must fail before making a request");
    assert!(error.to_string().contains("unknown MISO endpoint id"));
}
