//! Contract checks for the legacy broker endpoint family.

use miso::endpoints;

#[test]
fn retired_broker_route_is_in_manifest() {
    let rows = endpoints().expect("manifest");
    let endpoint = rows
        .as_array()
        .expect("endpoint array")
        .iter()
        .find(|row| row["id"] == "data-broker")
        .expect("broker endpoint");
    assert_eq!(endpoint["host"], "data_broker");
}
