# miso-rs

Read power prices, load and generation from MISO, the grid operator for much of the central United States, as typed Rust records.

![Endpoint families covered by the client](docs/showcase/showcase.png)

*Real output; more in [docs/showcase.md](docs/showcase.md).*

Async Rust client for [MISO](https://www.misoenergy.org) (Midcontinent Independent System Operator)
market and real-time data. Typed responses, jittered retry, no global state.

> **Warning: MISO's website terms bar automated access to misoenergy.org.**
> MISO's terms (<https://www.misoenergy.org/meet-miso/legal-and-privacy/>) say: "You agree not to
> access or use this Website or the App by any means other than through the interface that is
> provided by MISO for use in accessing or using this Website or the App. You agree not use any
> automated means, including, without limitation, agents, robots, scripts, or spiders, to access,
> monitor, or copy any part of this Website or the App." Whether `public-api.misoenergy.org` and
> `docs.misoenergy.org` count as "the Website" is arguable, so every route that scripts them is
> behind the cargo feature **`miso-public-web`, which is off by default**. The route MISO provides
> for programmatic access is the **Data Exchange API**
> (<https://data-exchange.misoenergy.org/>), used with your own key. Enable `miso-public-web` only
> with MISO's written permission or at your own risk.

| Source | Host | Auth | Cargo feature (all off by default) | Status |
| --- | --- | --- | --- | --- |
| **Data Exchange API** (the supported route) | `apim.misoenergy.org` | your own `MISO_API_KEY` | `miso-dataexchange` | **untested: no account** |
| Public API (`/api/...`) | `public-api.misoenergy.org` | none | `miso-public-web` | verified live |
| Market report files | `docs.misoenergy.org/marketreports` | none | `miso-public-web` | verified live |
| Legacy RT data broker | `api.misoenergy.org/MISORTWDDataBroker` | none | `miso-public-web` | retired by MISO, returns `no data` |

With no features enabled the crate has no request-making method: pick `miso-dataexchange` (with
your own key) or, at your own risk, `miso-public-web`.

## Install

```toml
[dependencies]
miso = { git = "https://github.com/davidawad/miso-rs", tag = "v0.1.0", features = ["miso-dataexchange"] }
```

## Generic endpoint CLI

The `miso` binary requires both endpoint features: `cargo build --release --features miso-public-web,miso-dataexchange`. The library's default feature set remains
empty; downstream library users still opt in explicitly. The MISO website terms notice above
applies to public-web requests made through this CLI.

```sh
miso endpoints --json
miso call ex-ante-lmp --params '{}'
miso call pricing-day-ahead-expost --params '{"date":"2026-11-16","pageNumber":1}'
miso live-matrix --json
```

`--params -` reads a JSON object from stdin. Binary market report files are returned as base64
inside a JSON object. Data Exchange keys are read from `MISO_API_KEY` and `MISO_LGI_API_KEY`.
`live-matrix` calls each endpoint with its `example_params`, and prints each endpoint id, HTTP
status, raw response byte count and first value. Use `--family rtdata` (or `data_exchange`,
`market_reports`, `giqueue`, `broker`) to limit the run; keyed endpoints without the corresponding
key are reported as skipped with the missing environment variable. See the family manifests in
[`endpoints.d/`](endpoints.d/) for parameter types, example parameters, output format, cadence, auth
and per-endpoint terms notes. The build merges them into the JSON array exposed by `endpoints()`
and `miso endpoints --json`.

MISO's Cloudflare rules return HTTP 403 to many datacenter addresses, so run the live checks and the
ignored live tests from a residential or office connection.

## Coverage and terms inventory

| Surface | Inventory / support | Terms disposition |
| --- | --- | --- |
| RT Data APIs | `endpoints.d/rtdata.json` inventories the full embedded public-api catalog: pricing, operations, interchange, constraints, outages, reserve margin, CSAT, renewable output and RSG commitment routes. Each has a stable id for `miso call`; `public-api` remains available for newly added `/api/...` paths. | MISO website terms state automated access is prohibited; enable `miso-public-web` only with permission or at own risk. Per-route terms in the manifest repeat this restriction. |
| Data Exchange Pricing | Documented date-based LMP and ancillary MCP operations are listed in `endpoints.d/data_exchange.json` and callable through the generic verb. | Subscription and product terms govern; key required. No terms granting redistribution are inferred. |
| Data Exchange Load, Generation and Interchange | Load, cleared/offered generation, fuel type, outages, binding constraints, interchange and forecast paths are inventoried in `endpoints.d/data_exchange.json`. | Subscription and product terms govern; LGI key required. Some paths have not been verified with a live account. |
| Market Reports | `market-report` accepts any file name from the archive, including CSV, XLS/XLSX, PDF and ZIP reports. Typed CSV parsing is supplied for the four LMP report kinds. | Website terms review required for automated access. Report-specific disclaimers/third-party rights still apply; no blanket redistribution right is claimed. |
| Generator interconnection queue | `giqueue-projects` calls `/api/giqueue/getprojects`. | API is keyless; automated reuse/redistribution terms not established. |
| Legacy data broker | `data-broker` accepts any message type and return type. The seeded broker route is known to be retired/no-data. | Legacy terms and availability are unconfirmed; the manifest marks the route as legacy. |

**Known omissions:** MISO's broader market-participant APIs and authenticated tools (MUI/DART, FTR,
MECT, EDR, MCS) are not public data APIs and require participant access; they are excluded. The
market report archive is a dynamic directory with tens of thousands of report files, so each
individual dated file is represented by the single filename-parameterized `market-report` route.
The RT Data APIs page also exposes additional market-display operations; `public-api` can call
their `/api/...` paths, but this pass does not enumerate every such route with a dedicated id and
typed method. Treat those routes as an explicit coverage gap until the page's full XHR inventory
is transcribed.
The exact row schemas for newer Data Exchange operations remain raw JSON because this checkout has
no Data Exchange subscription key with which to verify live response shapes.

The examples below use the website routes, so they need
`miso = { version = "0.1", features = ["miso-public-web"] }` (see the warning above).

```rust,no_run
use miso::{Client, FuelMixView, LmpReportKind};
use chrono::NaiveDate;

#[tokio::main]
async fn main() -> Result<(), miso::Error> {
    let miso = Client::new()?;

    // Latest five-minute ex-ante LMP at the hubs.
    let prices = miso.ex_ante_lmp().await?;
    if let Some(hub) = prices.hub("ARKANSAS.HUB") {
        println!("{}: {} ${:.2}/MWh", prices.ref_id, hub.name, hub.lmp);
    }

    // Generation by fuel.
    let mix = miso.fuel_mix(FuelMixView::Latest).await?;
    println!("total {} MW", mix.total_mw);

    // A published hourly LMP report (nodes x HE1..24, with MCC and MLC rows).
    let date = NaiveDate::from_ymd_opt(2026, 11, 16).expect("valid date");
    let report = miso.lmp_report(LmpReportKind::DayAheadExPost, date).await?;
    println!("{:?}", report.lmp("ARKANSAS.HUB", 1));
    Ok(())
}
```

Configuration: `Client::builder()` takes endpoints (`Endpoints::all_at` points every host at one
test server), `user_agent`, `timeout`, `retry` ([`RetryPolicy`]: 4 attempts, full-jitter exponential
backoff on HTTP 429, 5xx and connection errors, `Retry-After` honoured) and, with the
`miso-dataexchange` feature, the Data Exchange keys: MISO issues one key per product, `api_key`
for Pricing (`pricing/v1`) and `lgi_api_key` for Load, Generation and Interchange (`lgi/v1`, the
load paths; falls back to `api_key`), or `api_key_from_env`, which reads `MISO_API_KEY` and
`MISO_LGI_API_KEY`.

MISO asks that real-time endpoints be polled no more than once a minute.

## Endpoints covered

Public API (feature `miso-public-web`), all typed unless noted:

| Method | Path |
| --- | --- |
| `ex_ante_lmp` | `/api/MarketPricing/GetExAnteLmp` |
| `lmp_consolidated_table` | `/api/MarketPricing/GetLmpConsolidatedTable` (five-minute, hourly-integrated, DA ex-ante and ex-post, with ancillary MCPs) |
| `five_minute_ex_post_lmp(Current / Previous / Rolling)` | `/api/MarketPricing/GetRealTimeFiveMinExPost/*` |
| `ancillary_services_mcp` | `/api/MarketPricing/GetAncillaryServicesMcp` |
| `fuel_mix(Latest / Today / Yesterday)` | `/api/FuelMix[/Today\|/Yesterday]` |
| `total_load` | `/api/RealTimeTotalLoad` (DA cleared, forecast, five-minute actual) |
| `forecast_vs_actual`, `renewable_forecast`, `renewable_actual` (wind, solar) | `/api/WindSolar/*` |
| `net_actual_interchange`, `net_scheduled_interchange` | `/api/Interchange/GetNai`, `GetNsi` |
| `binding_constraints` | `/api/BindingConstraints/RealTime` |
| `ace`, `snapshot` | `/api/Ace`, `/api/Snapshot` |
| `public_api_value(path)` | any other `/api/*` path as raw JSON (`CsatSupplyDemand`, `RegionalDirectionalTransfer`, ...) |

Market report files (feature `miso-public-web`): `lmp_report(kind, date)` for `YYYYMMDD_da_expost_lmp.csv`, `_da_exante_lmp.csv`,
`_rt_lmp_prelim.csv`, `_rt_lmp_final.csv` (typed: node, node type, LMP/MCC/MLC by hour ending), and
`market_report(file_name)` for any other file's bytes. Report files are EST (UTC-5, no DST). Real-time
final files appear only after settlement; prelim files cover about the last week.

Data Exchange (`pricing_page`, `load_page`, `load_all_pages`, `data_exchange_page`,
`data_exchange_all_pages`) is implemented for the pricing paths below and the load paths
(`LoadProduct`: `lgi/v1/real-time/{date}/demand/actual`, `.../demand/forecast`,
`lgi/v1/day-ahead/{date}/demand`, `lgi/v1/forecast/{date}/load`; pass `timeResolution` and
`geoResolution` with `DataExchangeQuery::param`) and returns rows as raw JSON, behind the
`miso-dataexchange` feature (off by default). Paging is one-based (`pageNumber=1` is the first
page). **Untested against the live service.** See Verified.

## Verified

Every request-making public method of this crate was called through the crate's own `Client` (not curl) against the live service: **26 of 26 calls pass**.

| Method | Live call made | Rows / value (data timestamp) | Called (UTC) | Result |
| --- | --- | --- | --- | --- |
| Client::ex_ante_lmp (+ ExAnteLmp::hub / interval_utc) | public-api api/MarketPricing/GetExAnteLmp | 18-Nov-2026 - Interval 21:25 EST (Some(2026-11-19T02:25:00Z) UTC): ARKANSAS.HUB LMP 15.18 = loss -2 + congestion -18.1 (+ energy); 9 hubs | 11-19 02:28Z | pass |
| Client::lmp_consolidated_table (+ PriceBlock::node) | api/MarketPricing/GetLmpConsolidatedTable | 18-Nov-2026 - Interval 21:25 EST: five-minute block 318 nodes; day-ahead ex-post block `HE 22` 318 nodes | 11-19 02:28Z | pass |
| Client::five_minute_ex_post_lmp (Current, Previous, Rolling) | api/MarketPricing/GetRealTimeFiveMinExPost/{Current,Previous,Rolling} | Current 2628 rows (interval 2026-11-18 21:20:00 EST = 2026-11-19 02:20:00 UTC UTC), Previous 751608 rows, Rolling 675396 rows; first node CONS.CC.COVRT1 LMP 42.64 | 11-19 02:28Z | pass |
| Client::ancillary_services_mcp | api/MarketPricing/GetAncillaryServicesMcp | 18-Nov-2026 - Interval 21:25 EST: 8 reserve zones | 11-19 02:28Z | pass |
| Client::fuel_mix (+ FuelMix::latest) | api/FuelMix view Latest | 18-Nov-2026 - Interval 21:20 EST: 8 entries, total 75774 MW, sum of parts 75774 MW, 8 latest entries | 11-19 02:28Z | pass |
| Client::fuel_mix (+ FuelMix::latest) | api/FuelMix view Today | 18-Nov-2026 - Interval 21:20 EST: 2056 entries, total 0 MW, sum of parts 18802729 MW, 8 latest entries | 11-19 02:28Z | pass |
| Client::fuel_mix (+ FuelMix::latest) | api/FuelMix view Yesterday | 18-Nov-2026 - Interval 21:25 EST: 2091 entries, total 0 MW, sum of parts 19100789 MW, 7 latest entries | 11-19 02:28Z | pass |
| Client::total_load | api/RealTimeTotalLoad | 18-Nov-2026 - Interval 21:25 EST: cleared HE1 Some(HourlyMw { hour_ending: 1, mw: 67686.0 }), forecast hours 24, latest actual Some(LoadPoint { time: "21:25", mw: 77852.0 }) | 11-19 02:28Z | pass |
| Client::forecast_vs_actual | api/WindSolar/getWind | 48 hours; first Some(ForecastVsActual { time: 2026-11-18T00:00:00, hour_ending: 1, forecast_mw: 25497.0, actual_time: Some(2026-11-18T00:00:00), actual_mw: Some(22139.58) }) | 11-19 02:28Z | pass |
| Client::renewable_forecast | api/WindSolar/getWindforecast | 48 hours; first 2026-11-18 00:00:00 HE1 = 25497 MW | 11-19 02:28Z | pass |
| Client::renewable_actual | api/WindSolar/getWindactual | 21 hours so far today; last 2026-11-18 20:00:00 HE21 = 22574.78 MW | 11-19 02:28Z | pass |
| Client::forecast_vs_actual | api/WindSolar/getSolar | 48 hours; first Some(ForecastVsActual { time: 2026-11-18T00:00:00, hour_ending: 1, forecast_mw: 0.0, actual_time: Some(2026-11-18T00:00:00), actual_mw: Some(-50.58) }) | 11-19 02:28Z | pass |
| Client::renewable_forecast | api/WindSolar/getSolarforecast | 48 hours; first 2026-11-18 00:00:00 HE1 = 0 MW | 11-19 02:28Z | pass |
| Client::renewable_actual | api/WindSolar/getSolaractual | 21 hours so far today; last 2026-11-18 20:00:00 HE21 = -49.1 MW | 11-19 02:28Z | pass |
| Client::net_actual_interchange | api/Interchange/GetNai | NetActualInterchange { ref_id: "18-Nov-2026 - Interval 21:25 EST", hour_and_min: "21:25", mw: 156.59 } | 11-19 02:28Z | pass |
| Client::net_scheduled_interchange | api/Interchange/GetNsi | 10 neighbours: {"AECI": 283.0, "LGEE": 70.0, "MHEB": -1212.0, "MISO": -131.0, "ONT": -800.0, "PJM": 820.0, "SOCO": 84.0, "SPA": -15.0, "SWPP": 283.0, "TVA": 89.0} | 11-19 02:28Z | pass |
| Client::snapshot | api/Snapshot | 4 dashboard items; first SnapshotItem { title: "Forecasted Peak Demand (MW)", value: "78,768", as_of: "11/18/2026 12:00:00 AM EST" } | 11-19 02:28Z | pass |
| Client::binding_constraints | api/BindingConstraints/RealTime | 14 real-time binding constraints; first BindingConstraint { name: "AMI13179_GOODLAND_6966_A", period: Some(2026-11-18T21:20:00), price: Some(-14.87), curve_type: Some("PERCENT") } | 11-19 02:28Z | pass |
| Client::ace | api/Ace | 240 ACE samples; last AcePoint { time: 2026-11-18T21:27:00, mw: 43.51 } | 11-19 02:28Z | pass |
| Client::public_api_value | api/CsatSupplyDemand untyped | JSON array with 94 entries | 11-19 02:28Z | pass |
| Client::lmp_report (+ LmpReport::lmp / series / lmp_rows, NodeType, Component, LmpReportKind::file_name) | docs.misoenergy.org/marketreports 20261116_da_expost_lmp.csv | 2026-11-16: 7884 rows, 424 hub rows; ARKANSAS.HUB HE1 LMP 21.76 | 11-19 02:28Z | pass |
| Client::lmp_report (+ LmpReport::lmp / series / lmp_rows, NodeType, Component, LmpReportKind::file_name) | docs.misoenergy.org/marketreports 20261116_da_exante_lmp.csv | 2026-11-16: 7884 rows, 424 hub rows; ARKANSAS.HUB HE1 LMP 21.76 | 11-19 02:28Z | pass |
| Client::lmp_report (+ LmpReport::lmp / series / lmp_rows, NodeType, Component, LmpReportKind::file_name) | docs.misoenergy.org/marketreports 20261116_rt_lmp_prelim.csv | 2026-11-16: 7884 rows, 424 hub rows; ARKANSAS.HUB HE1 LMP 28.16 | 11-19 02:28Z | pass |
| Client::lmp_report (RealTimeFinal) | docs.misoenergy.org/marketreports 20260601_rt_lmp_final.csv | 2026-06-01: 7836 rows; ARKANSAS.HUB HE1 LMP 22.16 | 11-19 02:28Z | pass |
| Client::market_report | raw bytes of the day-ahead ex-ante report | 20261116_da_exante_lmp.csv: 1234937 bytes | 11-19 02:28Z | pass |
| Client::data_broker (retired upstream 2025-12-12; typed Error::NoData) | MISORTWDDataBroker getfuelmix | retired endpoint answers as documented: https://api.misoenergy.org/MISORTWDDataBroker/DataBrokerServices.asmx returned no data (feed retired or not yet published) | 11-19 02:28Z | pass |

Every row above ran with `miso-public-web` enabled (the website routes; opt-in, see the warning at
the top). **Gated behind the non-default `miso-dataexchange` cargo feature: untested, no account.** The Data
Exchange API (`apim.misoenergy.org`: `data_exchange_page`, `data_exchange_all_pages`,
`pricing_page`, `ClientBuilder::api_key`, `Error::MissingApiKey`) needs a MISO account (sign-up asks
for a phone number and company), which was not available, so the default build does not expose it.
Verified without a key earlier: `pricing/v1/day-ahead/{date}/lmp-expost`, `.../lmp-exante` and
`pricing/v1/real-time/{date}/lmp-exante`, `.../lmp-expost` answer `401 Access denied due to missing
subscription key`, other made-up paths answer `404`; the key header is `Ocp-Apim-Subscription-Key`.
The response envelope and query parameter names are assumed. `data_broker` hits the broker MISO
retired on 2025-12-12 and is verified to fail the documented way (`Error::NoData`).

## Development

```text
cargo test -p miso --all-features        # offline fixture tests (default build: gating test only)
cargo test -p miso --features miso-public-web -- --ignored --nocapture   # live checks against MISO
```

The live checks hit MISO's website hosts, whose terms bar automated access: run them only on your
own machine with MISO's permission or at your own risk, and **never in public CI**.

## Related crates

No crate on crates.io covers MISO, the grid operator. Checked on crates.io 2026-12-24.

## License

Licensed under [GPL-3.0-or-later](LICENSE).
Not affiliated with MISO; check MISO's terms of use for the data you republish.

## Terms, attribution and notices

MISO's website terms prohibit automated access to misoenergy.org; use the Data Exchange API (https://data-exchange.misoenergy.org/) with your own key.

MISO's website terms (https://www.misoenergy.org/meet-miso/legal-and-privacy/) say: "You agree not use any automated means, including, without limitation, agents, robots, scripts, or spiders, to access, monitor, or copy any part of this Website or the App." The routes that script `public-api.misoenergy.org` and `docs.misoenergy.org` are therefore behind the off-by-default cargo feature `miso-public-web`. The route MISO provides for programmatic access is the Data Exchange API (https://data-exchange.misoenergy.org/), behind the `miso-dataexchange` feature, with your own key.

Live tests (`tests/live.rs`, and any live example) are `#[ignore]`d and are for your own machine with your own credentials. **Never run them in public CI**: they hit MISO's website hosts, whose terms bar automated access.

miso-rs is an independent, unofficial client library. It is not affiliated with, endorsed by, or sponsored by MISO. All trademarks and names belong to their owners and are used only to identify the service the library talks to. No upstream data is redistributed by this repository; fixtures are synthetic. Users must obtain their own credentials, follow MISO's terms, and not share credentials.
