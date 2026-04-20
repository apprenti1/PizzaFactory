use std::time::Duration;

pub fn parse_duration(s: &str) -> Result<Duration, String> {
    if let Some(v) = s.strip_suffix("ms") {
        v.parse::<u64>()
            .map(Duration::from_millis)
            .map_err(|_| format!("invalid duration: '{s}'"))
    } else if let Some(v) = s.strip_suffix('s') {
        v.parse::<u64>()
            .map(Duration::from_secs)
            .map_err(|_| format!("invalid duration: '{s}'"))
    } else if let Some(v) = s.strip_suffix('m') {
        v.parse::<u64>()
            .map(|n| Duration::from_secs(n * 60))
            .map_err(|_| format!("invalid duration '{s}': expected format like '2s', '500ms', '1m'"))
    } else {
        Err(format!("invalid duration '{s}': expected format like '2s', '500ms', '1m'"))
    }
}

pub fn parse_gossip_rate(s: &str) -> Result<f64, String> {
    let v: f64 = s.parse().map_err(|_| format!("invalid float: '{s}'"))?;
    if (0.0..=1.0).contains(&v) {
        Ok(v)
    } else {
        Err(format!("gossip-rate must be between 0.0 and 1.0, got {v}"))
    }
}
