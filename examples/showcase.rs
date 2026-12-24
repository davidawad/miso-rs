//! What the client covers, by family, read from the built-in endpoint list. Offline:
//! `cargo run --example showcase`.

use std::collections::BTreeMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = miso::endpoints()?;
    let endpoints = manifest
        .as_array()
        .ok_or("the endpoint list is not an array")?;
    let mut families: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for endpoint in endpoints {
        let field = |name: &str| endpoint.get(name).and_then(|value| value.as_str());
        families
            .entry(field("family").unwrap_or("other"))
            .or_default()
            .push(field("id").unwrap_or_default());
    }
    println!("{} MISO endpoints", endpoints.len());
    println!("{:<15} {:>5}  examples", "family", "count");
    for (family, ids) in &families {
        let shown = ids.iter().take(2).copied().collect::<Vec<_>>().join(", ");
        println!("{family:<15} {:>5}  {shown}", ids.len());
    }
    Ok(())
}
