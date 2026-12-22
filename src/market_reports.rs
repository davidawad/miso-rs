//! Market report files published at `docs.misoenergy.org/marketreports`.
//!
//! The four LMP reports share one layout: a title, the market date, then a table with
//! columns `Node, Type, Value, HE 1 .. HE 24` and three rows (`LMP`, `MCC`, `MLC`) per node.

use calamine::{open_workbook_auto_from_rs, Data, Reader};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::io::Cursor;

use crate::client::{join, Client};
use crate::error::{Error, Result};

/// Which hourly LMP report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LmpReportKind {
    /// Day-ahead ex-post LMPs (`YYYYMMDD_da_expost_lmp.csv`), published for the operating day.
    DayAheadExPost,
    /// Day-ahead ex-ante LMPs (`YYYYMMDD_da_exante_lmp.csv`).
    DayAheadExAnte,
    /// Real-time hourly LMPs, preliminary (`YYYYMMDD_rt_lmp_prelim.csv`), available for roughly the last week.
    RealTimePrelim,
    /// Real-time hourly LMPs, final (`YYYYMMDD_rt_lmp_final.csv`), available after settlement.
    RealTimeFinal,
}

impl LmpReportKind {
    /// The file name MISO uses for `date`.
    pub fn file_name(self, date: NaiveDate) -> String {
        let stem = match self {
            Self::DayAheadExPost => "da_expost_lmp",
            Self::DayAheadExAnte => "da_exante_lmp",
            Self::RealTimePrelim => "rt_lmp_prelim",
            Self::RealTimeFinal => "rt_lmp_final",
        };
        format!("{}_{stem}.csv", date.format("%Y%m%d"))
    }
}

/// The kind of pricing node a report row is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum NodeType {
    /// A trading hub, e.g. `ARKANSAS.HUB`.
    Hub,
    /// A load zone.
    LoadZone,
    /// A generator node.
    GenNode,
    /// An interface with a neighbouring system.
    Interface,
    /// A type this crate does not know yet, kept verbatim.
    Other(String),
}

impl NodeType {
    /// Classify the `Type` column of a report row; unknown labels are kept in [`NodeType::Other`].
    pub fn from_label(label: &str) -> Self {
        match label.trim().to_ascii_lowercase().as_str() {
            "hub" => Self::Hub,
            "loadzone" => Self::LoadZone,
            "gennode" => Self::GenNode,
            "interface" => Self::Interface,
            _ => Self::Other(label.trim().to_owned()),
        }
    }
}

/// Which price component a row carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Component {
    /// Locational marginal price.
    Lmp,
    /// Marginal congestion component.
    Mcc,
    /// Marginal loss component.
    Mlc,
}

impl Component {
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "LMP" => Some(Self::Lmp),
            "MCC" => Some(Self::Mcc),
            "MLC" => Some(Self::Mlc),
            _ => None,
        }
    }
}

/// One node's hourly values for one price component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportRow {
    /// Node name, e.g. `ARKANSAS.HUB`.
    pub node: String,
    /// What kind of node it is.
    pub node_type: NodeType,
    /// Which component the values are.
    pub component: Component,
    /// $/MWh for HE 1 through HE 24 (blank cells are `None`).
    pub hourly: Vec<Option<f64>>,
}

/// A parsed hourly LMP report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LmpReport {
    /// The report title line, e.g. `Day Ahead Market ExPost LMPs`.
    pub title: String,
    /// The market date printed in the file.
    pub market_date: NaiveDate,
    /// Every row, in file order.
    pub rows: Vec<ReportRow>,
}

/// A report file's tabular format when MISO publishes it as CSV, XLS, or XLSX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum MarketReportFormat {
    /// Comma-separated text.
    Csv,
    /// Legacy Excel workbook.
    Xls,
    /// Office Open XML workbook.
    Xlsx,
}

/// A cell in a tabular report, preserving the source cell's type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReportCell {
    /// A blank cell.
    Empty,
    /// A string cell.
    Text(String),
    /// An integer cell.
    Integer(i64),
    /// A floating-point cell.
    Number(f64),
    /// A boolean cell.
    Boolean(bool),
}

/// One worksheet or CSV table, with a header row and data rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportSheet {
    /// Worksheet name; CSV reports use `csv`.
    pub name: String,
    /// Text from rows preceding the table header.
    pub preamble: Vec<Vec<ReportCell>>,
    /// Column labels from the first non-empty row with the most populated cells.
    pub headers: Vec<ReportCell>,
    /// Table values following the header, in source order.
    pub rows: Vec<Vec<ReportCell>>,
}

/// A parsed CSV, XLS, or XLSX market report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketReportTable {
    /// The archive filename used to retrieve the report.
    pub file_name: String,
    /// The source file format.
    pub format: MarketReportFormat,
    /// Tables in file order. A CSV has exactly one sheet.
    pub sheets: Vec<ReportSheet>,
}

/// Parsed table content or the original bytes for a non-tabular report format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "content", rename_all = "snake_case")]
#[non_exhaustive]
pub enum MarketReportData {
    /// Parsed CSV or Excel worksheets.
    Table(MarketReportTable),
    /// Non-tabular content, such as PDF or ZIP, left intact.
    Raw(Vec<u8>),
}

impl MarketReportTable {
    /// Parse a CSV, XLS, or XLSX report using its filename extension.
    pub fn parse(file_name: &str, bytes: &[u8]) -> Result<Self> {
        let format = match file_name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "csv" => MarketReportFormat::Csv,
            "xls" => MarketReportFormat::Xls,
            "xlsx" => MarketReportFormat::Xlsx,
            extension => {
                return Err(Error::decode(
                    "MISO market report",
                    format!("unsupported table extension: {extension}"),
                ))
            }
        };
        let sheets = match format {
            MarketReportFormat::Csv => vec![parse_csv_sheet(bytes)?],
            MarketReportFormat::Xls | MarketReportFormat::Xlsx => parse_workbook(bytes)?,
        };
        if sheets.is_empty() {
            return Err(Error::decode(
                "MISO market report",
                "workbook has no worksheets",
            ));
        }
        Ok(Self {
            file_name: file_name.to_owned(),
            format,
            sheets,
        })
    }
}

/// Interpret report bytes according to their filename extension, preserving unknown formats.
pub fn decode_market_report(file_name: &str, bytes: &[u8]) -> Result<MarketReportData> {
    match file_name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "csv" | "xls" | "xlsx" => Ok(MarketReportData::Table(MarketReportTable::parse(
            file_name, bytes,
        )?)),
        _ => Ok(MarketReportData::Raw(bytes.to_vec())),
    }
}

fn parse_csv_sheet(bytes: &[u8]) -> Result<ReportSheet> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes);
    let rows = reader
        .records()
        .enumerate()
        .map(|(index, record)| {
            let record = record.map_err(|error| {
                Error::decode("MISO market report CSV", format!("record {index}: {error}"))
            })?;
            Ok(record.iter().map(csv_report_cell).collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(split_sheet("csv", rows))
}

fn csv_report_cell(value: &str) -> ReportCell {
    let value = value.trim();
    if value.is_empty() {
        return ReportCell::Empty;
    }
    if let Ok(integer) = value.parse::<i64>() {
        if integer.to_string() == value {
            return ReportCell::Integer(integer);
        }
    }
    value
        .parse::<f64>()
        .map_or_else(|_| ReportCell::Text(value.to_owned()), ReportCell::Number)
}

fn parse_workbook(bytes: &[u8]) -> Result<Vec<ReportSheet>> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|error| Error::decode("MISO market report workbook", error))?;
    let names = workbook.sheet_names().clone();
    names
        .into_iter()
        .map(|name| {
            let range = workbook
                .worksheet_range(&name)
                .map_err(|error| Error::decode("MISO market report workbook", error))?;
            let rows = range
                .rows()
                .map(|row| row.iter().map(report_cell).collect())
                .collect();
            Ok(split_sheet(&name, rows))
        })
        .collect()
}

fn report_cell(cell: &Data) -> ReportCell {
    match cell {
        Data::Empty => ReportCell::Empty,
        Data::String(value) | Data::DateTimeIso(value) | Data::DurationIso(value) => {
            ReportCell::Text(value.clone())
        }
        Data::Int(value) => ReportCell::Integer(*value),
        Data::Float(value) => ReportCell::Number(*value),
        Data::Bool(value) => ReportCell::Boolean(*value),
        Data::DateTime(value) => ReportCell::Text(value.to_string()),
        Data::Error(error) => ReportCell::Text(format!("#ERROR:{error:?}")),
    }
}

fn split_sheet(name: &str, mut rows: Vec<Vec<ReportCell>>) -> ReportSheet {
    let maximum_populated = rows
        .iter()
        .map(|row| {
            row.iter()
                .filter(|cell| **cell != ReportCell::Empty)
                .count()
        })
        .max()
        .unwrap_or_default();
    let header_index = rows
        .iter()
        .position(|row| {
            row.iter()
                .filter(|cell| **cell != ReportCell::Empty)
                .count()
                == maximum_populated
        })
        .unwrap_or_default();
    let data = if rows.is_empty() {
        Vec::new()
    } else {
        rows.split_off(header_index)
    };
    let mut data = data.into_iter();
    let headers = data.next().unwrap_or_default();
    ReportSheet {
        name: name.to_owned(),
        preamble: rows,
        headers,
        rows: data.collect(),
    }
}

impl LmpReport {
    /// Parse the CSV text of an LMP report.
    pub fn parse(csv_bytes: &[u8]) -> Result<Self> {
        parse_report(csv_bytes)
    }

    /// The hourly values for `node` and `component`, if the report has them.
    pub fn series(&self, node: &str, component: Component) -> Option<&[Option<f64>]> {
        self.rows
            .iter()
            .find(|r| r.node == node && r.component == component)
            .map(|r| r.hourly.as_slice())
    }

    /// The hourly LMP for `node` at `hour_ending` (1 through 24).
    pub fn lmp(&self, node: &str, hour_ending: usize) -> Option<f64> {
        let idx = hour_ending.checked_sub(1)?;
        self.series(node, Component::Lmp)?
            .get(idx)
            .copied()
            .flatten()
    }

    /// The LMP rows of every node of `node_type`.
    pub fn lmp_rows(&self, node_type: &NodeType) -> impl Iterator<Item = &ReportRow> {
        let node_type = node_type.clone();
        self.rows
            .iter()
            .filter(move |r| r.component == Component::Lmp && r.node_type == node_type)
    }
}

fn parse_report(bytes: &[u8]) -> Result<LmpReport> {
    let what = "MISO LMP report";
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes);
    let mut preamble: Vec<String> = Vec::new();
    let mut hour_cols: Option<usize> = None;
    let mut rows = Vec::new();
    for (n, record) in reader.records().enumerate() {
        let record = record.map_err(|e| Error::decode(what, format!("record {n}: {e}")))?;
        let first = record.get(0).unwrap_or_default().trim();
        match hour_cols {
            None if first.eq_ignore_ascii_case("node") => {
                hour_cols = Some(
                    record
                        .iter()
                        .skip(3)
                        .filter(|h| h.trim().starts_with("HE"))
                        .count(),
                );
            }
            None => {
                if !first.is_empty() {
                    preamble.push(first.to_owned());
                }
            }
            Some(cols) => {
                let Some(component) = record.get(2).and_then(Component::parse) else {
                    continue;
                };
                let hourly = (3..3 + cols)
                    .map(|i| match record.get(i).map(str::trim) {
                        None | Some("") => Ok(None),
                        Some(cell) => cell.parse::<f64>().map(Some).map_err(|e| {
                            Error::decode(what, format!("row {first}: {cell:?}: {e}"))
                        }),
                    })
                    .collect::<Result<Vec<_>>>()?;
                rows.push(ReportRow {
                    node: first.to_owned(),
                    node_type: NodeType::from_label(record.get(1).unwrap_or_default()),
                    component,
                    hourly,
                });
            }
        }
    }
    if hour_cols.is_none() {
        return Err(Error::decode(
            what,
            "no `Node,Type,Value,HE 1..` header row",
        ));
    }
    let title = preamble.first().cloned().unwrap_or_default();
    let market_date = preamble
        .iter()
        .find_map(|l| NaiveDate::parse_from_str(l, "%m/%d/%Y").ok())
        .ok_or_else(|| Error::decode(what, "no market date line"))?;
    Ok(LmpReport {
        title,
        market_date,
        rows,
    })
}

impl Client {
    /// Fetch and parse an hourly LMP report for `date`.
    ///
    /// A 404 [`Error::Status`] means MISO has not published that file (yet, or any more).
    pub async fn lmp_report(&self, kind: LmpReportKind, date: NaiveDate) -> Result<LmpReport> {
        let bytes = self.market_report(&kind.file_name(date)).await?;
        parse_report(&bytes)
    }

    /// Download any file from the market report host by name, e.g. `20261116_rt_irsf.csv`.
    pub async fn market_report(&self, file_name: &str) -> Result<Vec<u8>> {
        let url = join(&self.endpoints().reports, file_name);
        self.get_bytes(&url, &[], &[]).await
    }

    /// Fetch and parse a tabular report, returning non-tabular reports as their original bytes.
    pub async fn market_report_data(&self, file_name: &str) -> Result<MarketReportData> {
        decode_market_report(file_name, &self.market_report(file_name).await?)
    }

    /// Fetch and parse a CSV, XLS, or XLSX report as worksheet tables.
    pub async fn market_report_table(&self, file_name: &str) -> Result<MarketReportTable> {
        MarketReportTable::parse(file_name, &self.market_report(file_name).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Day Ahead Market ExPost LMPs\n11/16/2026\n\n,,,All Hours-Ending are Eastern Standard Time (EST)\nNode,Type,Value,HE 1,HE 2,HE 3\nAECI,Interface,LMP,22.63,21.83,\nAECI,Interface,MCC,-.48,.67,1\nARKANSAS.HUB,Hub,LMP,21.76,20.08,19.23\n";

    #[test]
    fn parses_preamble_header_and_rows() {
        let r = LmpReport::parse(SAMPLE.as_bytes()).expect("parse");
        assert_eq!(r.title, "Day Ahead Market ExPost LMPs");
        assert_eq!(r.market_date.to_string(), "2026-11-16");
        assert_eq!(r.rows.len(), 3);
        assert_eq!(
            r.series("AECI", Component::Lmp),
            Some(&[Some(22.63), Some(21.83), None][..])
        );
        assert_eq!(
            r.series("AECI", Component::Mcc),
            Some(&[Some(-0.48), Some(0.67), Some(1.0)][..])
        );
        assert_eq!(r.lmp("ARKANSAS.HUB", 1), Some(21.76));
        assert_eq!(r.lmp("ARKANSAS.HUB", 4), None);
        assert_eq!(r.lmp("ARKANSAS.HUB", 0), None);
        assert_eq!(r.lmp_rows(&NodeType::Hub).count(), 1);
    }

    #[test]
    fn rejects_files_without_a_header_or_date() {
        assert!(LmpReport::parse(b"<html>nope</html>").is_err());
        assert!(LmpReport::parse(b"Title\n\nNode,Type,Value,HE 1\nA,Hub,LMP,1\n").is_err());
        assert!(
            LmpReport::parse(b"Title\n11/16/2026\nNode,Type,Value,HE 1\nA,Hub,LMP,abc\n").is_err()
        );
    }

    #[test]
    fn file_names_follow_miso_convention() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 7).expect("date");
        assert_eq!(
            LmpReportKind::DayAheadExPost.file_name(d),
            "20261107_da_expost_lmp.csv"
        );
        assert_eq!(
            LmpReportKind::RealTimeFinal.file_name(d),
            "20261107_rt_lmp_final.csv"
        );
    }

    #[test]
    fn unknown_node_types_survive() {
        assert_eq!(
            NodeType::from_label("Whatever"),
            NodeType::Other("Whatever".into())
        );
    }
}
