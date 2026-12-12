//! Diagnostic mode formatting and sampling; time-dependent checks are semantic.
use crate::args::Config;
use crate::output::OutputMode;
use crate::session::Session;
use hdrhistogram::Histogram;
use std::io::{self, Write};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Latencies {
    min: u64,
    max: u64,
    total: u128,
    count: u64,
}
impl Latencies {
    fn add(&mut self, value: u64) {
        self.count += 1;
        if self.count == 1 {
            self.min = value;
            self.max = value;
        } else {
            self.min = self.min.min(value);
            self.max = self.max.max(value);
        }
        self.total += value as u128;
    }
    fn format(
        &self,
        mode: OutputMode,
        percentiles: &[(Vec<u8>, f64)],
        histogram: &Histogram<u64>,
    ) -> Vec<u8> {
        let min = self.min as f64 / 1000.0;
        let max = self.max as f64 / 1000.0;
        let avg = self.total as f64 / self.count.max(1) as f64 / 1000.0;
        let mut line = match mode {
            OutputMode::Standard => format!(
                "min: {min:.3}, max: {max:.3}, avg: {avg:.3} ({} samples)",
                self.count
            ),
            OutputMode::Csv => format!("{min:.3},{max:.3},{avg:.3},{}", self.count),
            OutputMode::Raw => format!("{min:.3} {max:.3} {avg:.3} {}", self.count),
            OutputMode::Json => format!(
                "{{\"min\": {min:.3}, \"max\": {max:.3}, \"avg\": {avg:.3}, \"count\": {}",
                self.count
            ),
            OutputMode::QuotedJson => return Vec::new(),
        };
        if matches!(mode, OutputMode::Json) && !percentiles.is_empty() {
            line.push_str(", \"percentiles\": {");
        }
        for (index, (label, percentile)) in percentiles.iter().enumerate() {
            let value = source_percentile(histogram, *percentile) as f64 / 1000.0;
            match mode {
                OutputMode::Standard => line.push_str(&format!(
                    ", p{}: {value:.3}",
                    String::from_utf8_lossy(label)
                )),
                OutputMode::Csv => line.push_str(&format!(",{value:.3}")),
                OutputMode::Raw => line.push_str(&format!(" {value:.3}")),
                OutputMode::Json => line.push_str(&format!(
                    "{}\"{}\": {value:.3}",
                    if index == 0 { "" } else { ", " },
                    String::from_utf8_lossy(label)
                )),
                OutputMode::QuotedJson => {}
            }
        }
        if matches!(mode, OutputMode::Json) {
            if !percentiles.is_empty() {
                line.push('}');
            }
            line.push('}');
        }
        if !matches!(mode, OutputMode::Standard) {
            line.push('\n');
        }
        line.into_bytes()
    }
}

fn source_percentile(histogram: &Histogram<u64>, percentile: f64) -> u64 {
    let total = histogram.len();
    if total == 0 {
        return 0;
    }
    let rank =
        ((percentile.min(100.0) / 100.0 * total as f64 + 0.5).floor() as u64).clamp(1, total);
    let mut count = 0;
    for bucket in histogram.iter_recorded() {
        count += bucket.count_since_last_iteration();
        if count >= rank {
            let value = bucket.value_iterated_to();
            return if percentile == 0.0 {
                histogram.lowest_equivalent(value)
            } else {
                histogram.highest_equivalent(value)
            };
        }
    }
    0
}

pub fn latency(session: &mut Session, config: &Config, mode: OutputMode) -> io::Result<u8> {
    let mut histogram = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3)
        .map_err(|_| io::Error::other("Failed to initialize latency histogram"))?;
    let mut window = Instant::now();
    let interval = if config.interval == 0.0 {
        Duration::from_secs(1)
    } else {
        Duration::from_secs_f64(config.interval.max(0.0))
    };
    let history_interval = if config.interval == 0.0 {
        Duration::from_secs(15)
    } else {
        interval
    };
    let mut values = Latencies::default();
    loop {
        let start = Instant::now();
        if session.command(&[b"PING".to_vec()]).is_err() {
            eprintln!("\nI/O error");
            return Ok(1);
        }
        let elapsed = start.elapsed().as_micros().min(u64::MAX as u128) as u64;
        values.add(elapsed);
        let _ = histogram.record(elapsed.min(60_000_000));
        if matches!(mode, OutputMode::Standard) {
            print!("\x1b[0G\x1b[2K");
            io::stdout().write_all(&values.format(
                mode,
                &config.latency_percentiles,
                &histogram,
            ))?;
            io::stdout().flush()?;
        } else if config.latency_history || window.elapsed() > interval {
            io::stdout().write_all(&values.format(
                mode,
                &config.latency_percentiles,
                &histogram,
            ))?;
            if !config.latency_history {
                return Ok(0);
            }
        }
        if config.latency_history && window.elapsed() > history_interval {
            println!(
                " -- {:.2} seconds range",
                window.elapsed().as_millis() as f64 / 1000.0
            );
            window = Instant::now();
            values = Latencies::default();
            histogram.reset();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_latency_fields_match_original_csv_and_raw_bytes() {
        let mut values = Latencies::default();
        let mut hist = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).unwrap();
        for n in [100, 200, 300] {
            values.add(n);
            hist.record(n).unwrap();
        }
        assert_eq!(
            values.format(OutputMode::Csv, &[], &hist),
            b"0.100,0.300,0.200,3\n"
        );
        assert_eq!(
            values.format(OutputMode::Raw, &[], &hist),
            b"0.100 0.300 0.200 3\n"
        );
    }
    #[test]
    fn percentile_rank_uses_pinned_c_rounding_instead_of_rust_ceiling() {
        let mut values = Latencies::default();
        let mut histogram = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).unwrap();
        for sample in [1, 100] {
            values.add(sample);
            histogram.record(sample).unwrap();
        }
        assert!(
            values
                .format(OutputMode::Csv, &[(b"60".to_vec(), 60.0)], &histogram)
                .ends_with(b",0.001\n")
        );
    }
    #[test]
    fn percentile_json_retains_original_label_spelling() {
        let mut values = Latencies::default();
        let mut hist = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).unwrap();
        values.add(100);
        hist.record(100).unwrap();
        assert_eq!(values.format(OutputMode::Json,&[(b"099.90".to_vec(),99.9)],&hist),b"{\"min\": 0.100, \"max\": 0.100, \"avg\": 0.100, \"count\": 1, \"percentiles\": {\"099.90\": 0.100}}\n");
    }
}
