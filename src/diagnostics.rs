//! Diagnostic mode formatting and sampling; time-dependent checks are semantic.
use crate::args::Config;
use crate::extra_diagnostics::{
    COutput, IgnoredWrites, RawOutput, now, pause, reconnecting, stdout_buffer_size,
};
use crate::input::interval_micros;
use crate::output::OutputMode;
use crate::session::Session;
use hdrhistogram::Histogram;
use std::io::{self, IsTerminal, Write};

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
        histogram: Option<&Histogram<u64>>,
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
            let value = histogram.map_or(0, |h| source_percentile(h, *percentile)) as f64 / 1000.0;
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

// redis-cli stores -i in signed microseconds before dividing to milliseconds.
fn intervals(seconds: f64) -> (i64, i64) {
    let micros = interval_micros(seconds);
    if micros == 0 {
        (1000, 15000)
    } else {
        (micros / 1000, micros / 1000)
    }
}
fn history_range(milliseconds: i64) -> Vec<u8> {
    format!(" -- {:.2} seconds range\n", milliseconds as f32 / 1000.0).into_bytes()
}
fn sample_duration(start: i64, end: i64) -> u64 {
    end.saturating_sub(start).max(0) as u64
}

pub fn latency(session: &mut Session, config: &Config, mode: OutputMode) -> io::Result<u8> {
    let mut raw = RawOutput;
    let mut out = COutput::new(&mut raw, io::stdout().is_terminal(), stdout_buffer_size());
    let mut errors = IgnoredWrites(io::stderr().lock());
    let result = latency_loop(session, config, mode, &mut out);
    let status = match result {
        Ok(()) => 0,
        Err(error) => {
            errors.write_all(&error.0)?;
            1
        }
    };
    out.flush()?;
    Ok(status)
}
fn latency_loop(
    session: &mut Session,
    config: &Config,
    mode: OutputMode,
    out: &mut impl Write,
) -> Result<(), crate::extra_diagnostics::Failure> {
    let (interval, history_interval) = intervals(config.interval);
    let mut window = now() / 1000;
    let mut histogram = if config.latency_percentiles.is_empty() {
        None
    } else {
        Some(
            Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).map_err(|_| {
                crate::extra_diagnostics::Failure(
                    b"Failed to initialize latency histogram\n".to_vec(),
                )
            })?,
        )
    };
    let mut values = Latencies::default();
    loop {
        let start = now();
        reconnecting(session, config, &[b"PING".to_vec()], out)?;
        let elapsed = sample_duration(start, now());
        values.add(elapsed);
        if let Some(histogram) = &mut histogram {
            let _ = histogram.record(elapsed.min(60_000_000));
        }
        if matches!(mode, OutputMode::Standard) {
            out.write_all(b"\x1b[0G\x1b[2K")?;
            out.write_all(&values.format(mode, &config.latency_percentiles, histogram.as_ref()))?;
            out.flush()?;
        } else if config.latency_history || now() / 1000 - window > interval {
            out.write_all(&values.format(mode, &config.latency_percentiles, histogram.as_ref()))?;
            if !config.latency_history {
                return Ok(());
            }
        }
        if config.latency_history && now() / 1000 - window > history_interval {
            out.write_all(&history_range(now() / 1000 - window))?;
            window = now() / 1000;
            values = Latencies::default();
            if let Some(histogram) = &mut histogram {
                histogram.reset();
            }
        }
        pause(10_000);
    }
}

#[cfg(test)]
mod tests {
    // redis-cli.c latencyMode: signed microseconds, integer milliseconds,
    // strict greater-than comparison, and float history range arithmetic.
    #[test]
    fn upstream_latency_integer_intervals_and_clock_rollback() {
        assert_eq!(super::intervals(0.0), (1000, 15000));
        assert_eq!(super::intervals(0.0000009), (1000, 15000));
        assert_eq!(super::intervals(0.0019999), (1, 1));
        assert_eq!(super::intervals(-0.0019999), (-1, -1));
        for seconds in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e100] {
            assert_eq!(
                super::intervals(seconds),
                (i64::MIN / 1000, i64::MIN / 1000)
            );
        }
        assert_eq!(super::sample_duration(20, 19), 0);
        assert_eq!(super::sample_duration(19, 21), 2);
        assert_eq!(super::history_range(1065), b" -- 1.07 seconds range\n");
    }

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
            values.format(OutputMode::Csv, &[], Some(&hist)),
            b"0.100,0.300,0.200,3\n"
        );
        assert_eq!(
            values.format(OutputMode::Raw, &[], Some(&hist)),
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
                .format(OutputMode::Csv, &[(b"60".to_vec(), 60.0)], Some(&histogram))
                .ends_with(b",0.001\n")
        );
    }
    #[test]
    fn percentile_json_retains_original_label_spelling() {
        let mut values = Latencies::default();
        let mut hist = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).unwrap();
        values.add(100);
        hist.record(100).unwrap();
        assert_eq!(values.format(OutputMode::Json,&[(b"099.90".to_vec(),99.9)],Some(&hist)),b"{\"min\": 0.100, \"max\": 0.100, \"avg\": 0.100, \"count\": 1, \"percentiles\": {\"099.90\": 0.100}}\n");
    }
}
