/// Compute statistics from a sorted list of durations (in milliseconds)
pub struct PingStats {
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub stddev: f64,
    pub jitter: f64,
    pub loss: f64,
}

/// Round to 3 decimal places
fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Calculate comprehensive ping statistics
/// - `results`: vector of RTTs in milliseconds (None = packet lost)
/// - `total_sent`: total number of probes sent
pub fn calculate_ping_stats(results: &[Option<f64>], total_sent: usize) -> PingStats {
    let successful: Vec<f64> = results.iter().filter_map(|r| *r).collect();
    let received = successful.len();
    let loss = if total_sent > 0 {
        ((total_sent - received) as f64 / total_sent as f64) * 100.0
    } else {
        0.0
    };

    if successful.is_empty() {
        return PingStats {
            avg: 0.0,
            min: 0.0,
            max: 0.0,
            p50: 0.0,
            p95: 0.0,
            p99: 0.0,
            stddev: 0.0,
            jitter: 0.0,
            loss: round3(loss),
        };
    }

    // Jitter must be computed on the ORIGINAL time-ordered sequence, not sorted.
    // `successful` preserves the chronological order of successful probes.
    let jitter = if successful.len() > 1 {
        successful
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f64>()
            / (successful.len() - 1) as f64
    } else {
        0.0
    };

    // Sort for percentile/min/max/stddev calculations
    let mut sorted = successful.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let avg = sorted.iter().sum::<f64>() / sorted.len() as f64;
    let min = sorted[0];
    let max = *sorted.last().unwrap();

    let p50 = percentile(&sorted, 50.0);
    let p95 = percentile(&sorted, 95.0);
    let p99 = percentile(&sorted, 99.0);

    let variance = sorted.iter().map(|v| (v - avg).powi(2)).sum::<f64>() / sorted.len() as f64;
    let stddev = variance.sqrt();

    PingStats {
        avg: round3(avg),
        min: round3(min),
        max: round3(max),
        p50: round3(p50),
        p95: round3(p95),
        p99: round3(p99),
        stddev: round3(stddev),
        jitter: round3(jitter),
        loss: round3(loss),
    }
}

/// Interpolated percentile of a **sorted ascending** slice.
/// Returns 0.0 for empty input.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (p / 100.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let frac = idx - lo as f64;
        sorted[lo] * (1.0 - frac) + sorted[hi] * frac
    }
}

/// Format speed in Mbps
pub fn to_mbps(bytes: u64, duration_ms: f64) -> f64 {
    if duration_ms == 0.0 {
        return 0.0;
    }
    (bytes as f64 * 8.0) / (duration_ms / 1000.0) / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ping_stats_all_success() {
        let results = vec![
            Some(10.0),
            Some(12.0),
            Some(11.0),
            Some(13.0),
            Some(10.5),
            Some(11.5),
            Some(12.5),
            Some(10.8),
            Some(11.2),
            Some(12.8),
        ];
        let stats = calculate_ping_stats(&results, 10);
        assert!(stats.loss < 0.01);
        assert!(stats.avg > 10.0 && stats.avg < 13.0);
        assert!(stats.min <= stats.avg);
        assert!(stats.max >= stats.avg);
    }

    #[test]
    fn test_ping_stats_with_loss() {
        let results = vec![Some(10.0), None, Some(12.0), None, Some(11.0)];
        let stats = calculate_ping_stats(&results, 5);
        assert!((stats.loss - 40.0).abs() < 0.1);
    }

    #[test]
    fn test_to_mbps() {
        let mbps = to_mbps(1_000_000, 1000.0); // 1MB in 1 second
        assert!((mbps - 8.0).abs() < 0.1);
    }
}
