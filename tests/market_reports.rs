//! Contract checks for the market report endpoint family.

use miso::endpoints;
#[cfg(feature = "miso-public-web")]
use miso::{
    decode_market_report, Client, Endpoints, MarketReportData, MarketReportFormat, ReportCell,
};

#[cfg(feature = "miso-public-web")]
#[path = "common/mod.rs"]
mod common;

#[test]
fn market_report_route_is_in_manifest() {
    let rows = endpoints().expect("manifest");
    let report = rows
        .as_array()
        .expect("endpoint array")
        .iter()
        .find(|row| row["id"] == "market-report")
        .expect("market report endpoint");
    assert_eq!(report["host"], "reports");
    assert_eq!(report["formats"]["xls"], "typed worksheet tables");
    assert_eq!(report["formats"]["other"], "raw bytes");
}

#[cfg(feature = "miso-public-web")]
#[test]
fn parses_csv_xls_and_xlsx_and_keeps_other_formats_raw() {
    let csv = decode_market_report(
        "ramp_mcp_synthetic.csv",
        include_bytes!("fixtures/market_reports/ramp_mcp_synthetic.csv"),
    )
    .expect("parse CSV");
    let xls = decode_market_report(
        "ramp_mcp_synthetic.xls",
        include_bytes!("fixtures/market_reports/ramp_mcp_synthetic.xls"),
    )
    .expect("parse XLS");
    let xlsx = decode_market_report(
        "ramp_mcp_synthetic.xlsx",
        include_bytes!("fixtures/market_reports/ramp_mcp_synthetic.xlsx"),
    )
    .expect("parse XLSX");

    for (report, expected_format) in [
        (csv, MarketReportFormat::Csv),
        (xls, MarketReportFormat::Xls),
        (xlsx, MarketReportFormat::Xlsx),
    ] {
        let MarketReportData::Table(report) = report else {
            panic!("expected a parsed worksheet table");
        };
        assert_eq!(report.format, expected_format);
        assert_eq!(report.sheets.len(), 1);
        let sheet = &report.sheets[0];
        assert_eq!(sheet.headers[0], ReportCell::Text("Hour Ending".to_owned()));
        assert_eq!(sheet.rows.len(), 2);
        assert!(
            sheet.rows[0][0] == ReportCell::Integer(1)
                || sheet.rows[0][0] == ReportCell::Number(1.0)
                || sheet.rows[0][0] == ReportCell::Text("1".to_owned())
        );
        assert!(
            sheet.rows[0].iter().any(|cell| {
                matches!(cell, ReportCell::Number(value) if (*value - 12.5).abs() < f64::EPSILON)
            }) || sheet.rows[0]
                .iter()
                .any(|cell| cell == &ReportCell::Text("12.5".to_owned()))
        );
    }

    assert_eq!(
        decode_market_report("guide.pdf", b"%PDF synthetic").expect("keep PDF bytes"),
        MarketReportData::Raw(b"%PDF synthetic".to_vec())
    );
}

#[cfg(feature = "miso-public-web")]
#[tokio::test]
async fn typed_method_fetches_and_parses_from_the_reports_host() {
    use common::{Reply, Server};

    let server = Server::start(vec![(
        "/marketreports/ramp_mcp_synthetic.csv",
        vec![Reply::ok(
            include_bytes!("fixtures/market_reports/ramp_mcp_synthetic.csv").to_vec(),
        )],
    )])
    .await;
    let client = Client::builder()
        .endpoints(Endpoints::all_at(&server.base))
        .build()
        .expect("client");
    let report = client
        .market_report_table("ramp_mcp_synthetic.csv")
        .await
        .expect("typed report");

    assert_eq!(report.format, MarketReportFormat::Csv);
    assert_eq!(report.sheets[0].rows.len(), 2);
    assert_eq!(
        server.requests()[0].target,
        "/marketreports/ramp_mcp_synthetic.csv"
    );
}

#[cfg(feature = "miso-public-web")]
#[tokio::test]
#[ignore = "keyless live report-host check; run manually when network access is approved"]
async fn live_market_report_table_downloads_csv_and_xlsx() {
    let client = Client::new().expect("client");
    let csv = client
        .market_report_table("20261209_da_exante_lmp.csv")
        .await
        .expect("live CSV report");
    assert_eq!(csv.format, MarketReportFormat::Csv);
    let xlsx = client
        .market_report_table("20261209_da_expost_ramp_mcp.xlsx")
        .await
        .expect("live XLSX report");
    assert_eq!(xlsx.format, MarketReportFormat::Xlsx);
    let xls = client
        .market_report_table("20261209_da_pr.xls")
        .await
        .expect("live XLS report");
    assert_eq!(xls.format, MarketReportFormat::Xls);
}
