//! Contract checks for the generator interconnection queue endpoint family.

#![cfg(feature = "miso-public-web")]

mod common;

use common::fixture;
use miso::endpoints;
use miso::giqueue::GiqueueProject;

#[test]
fn queue_route_is_in_manifest() {
    let rows = endpoints().expect("manifest");
    let endpoint = rows
        .as_array()
        .expect("endpoint array")
        .iter()
        .find(|row| row["id"] == "giqueue-projects")
        .expect("queue endpoint");
    assert_eq!(endpoint["host"], "giqueue");
    assert_eq!(endpoint["path"], "/api/giqueue/getprojects");
    let projects: Vec<GiqueueProject> =
        serde_json::from_slice(&fixture("projects.json")).expect("synthetic queue fixture");
    assert_eq!(projects.len(), 1);
    let project = &projects[0];
    assert_eq!(project.project_number.as_deref(), Some("J4184"));
    assert_eq!(project.summer_net_mw, Some(755.0));
    assert_eq!(project.winter_net_mw, Some(755.0));
    assert_eq!(project.dp1_eris_mw, None);
    assert_eq!(
        project.additional_fields["vendorNewField"],
        "retained synthetic value"
    );
}

#[tokio::test]
#[ignore = "network; live check"]
async fn live_typed_queue_projects() {
    let projects = miso::Client::new()
        .expect("MISO client")
        .giqueue_projects()
        .await
        .expect("MISO queue projects");
    println!(
        "giqueue projects={} first={:?}",
        projects.len(),
        projects.first()
    );
    assert_ne!(projects.len(), 0);
    assert!(projects
        .iter()
        .any(|project| project.project_number.is_some()));
}
