//! Merges the endpoint-family manifests into the public machine-readable inventory.

use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let families = [
        "rtdata",
        "data_exchange",
        "market_reports",
        "giqueue",
        "broker",
    ];
    let mut endpoints = Vec::new();
    for family in families {
        let path = format!("endpoints.d/{family}.json");
        println!("cargo:rerun-if-changed={path}");
        let content = fs::read_to_string(&path)?;
        let rows: serde_json::Value = serde_json::from_str(&content)?;
        let rows = rows.as_array().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("family manifest {path} is not a JSON array"),
            )
        })?;
        endpoints.extend(rows.iter().cloned());
    }
    let output = serde_json::to_vec(&endpoints)?;
    let out_dir = env::var_os("OUT_DIR").ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Cargo did not set OUT_DIR")
    })?;
    let path = PathBuf::from(out_dir).join("endpoints.json");
    fs::write(path, output)?;
    Ok(())
}
