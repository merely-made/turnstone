use std::collections::VecDeque;
use std::time::Duration;

use cartography::canvas::{FALLBACK_DISPLAY_PERIOD, StepBudget};

pub const MAX_PERIOD_MS: f64 = FALLBACK_DISPLAY_PERIOD.as_nanos() as f64 / 1e6;
pub const MIN_PERIOD_MS: f64 = 1000.0 / 360.0;
const GAP_MS: f64 = 1000.0;
const RECENT_INTERVALS: usize = 120;
const ESTIMATE_INTERVALS: usize = 40;
const MIN_INTERVALS: usize = 16;
const QUORUM: f64 = 0.75;
const KEEP: f64 = 0.85;
const KEEP_FLOOR: f64 = 0.5;
const DESCEND_GAIN: f64 = 0.15;
const POLISH: f64 = 0.01;
const JITTER_MS: f64 = 0.1;
const CANDIDATE_INTERVALS: usize = 8;
const BOUND_SLACK: f64 = 0.02;
const TOLERANCES_PER_PERIOD: f64 = 6.0;
const WORKER_STALE_MS: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Worker,
    MainPending,
    MainDisabled,
    MainUnavailable,
    MainStale,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Worker => "worker",
            Source::MainPending => "main (worker pending)",
            Source::MainDisabled => "main (worker disabled)",
            Source::MainUnavailable => "main (no worker rAF)",
            Source::MainStale => "main (worker stale)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkerState {
    Pending,
    Live,
    Unavailable,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Period {
    Inferred { ms: f64, fit: f64 },
    Fallback { ms: f64, nearest: Option<f64> },
}

impl Period {
    pub fn ms(self) -> f64 {
        match self {
            Period::Inferred { ms, .. } | Period::Fallback { ms, .. } => ms,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FrameBudget {
    share: f64,
    margin: Duration,
    clock: fn() -> Duration,
    grain_ms: f64,
    intervals: VecDeque<f64>,
    last_ms: Option<f64>,
    worker: VecDeque<f64>,
    worker_state: WorkerState,
    worker_seen_ms: Option<f64>,
    source: Source,
    period: Period,
}

impl FrameBudget {
    pub fn new(share: f64, margin: Duration, clock: fn() -> Duration, grain: Duration) -> Self {
        Self {
            share,
            margin,
            clock,
            grain_ms: grain.as_secs_f64() * 1000.0,
            intervals: VecDeque::with_capacity(RECENT_INTERVALS),
            last_ms: None,
            worker: VecDeque::with_capacity(RECENT_INTERVALS),
            worker_state: WorkerState::Pending,
            worker_seen_ms: None,
            source: Source::MainPending,
            period: Period::Fallback {
                ms: MAX_PERIOD_MS,
                nearest: None,
            },
        }
    }

    pub fn frame(&mut self, now_ms: f64) -> StepBudget {
        if let Some(last) = self.last_ms {
            push(&mut self.intervals, now_ms - last);
        }
        self.last_ms = Some(now_ms);
        let worker_live = self.worker_state == WorkerState::Live
            && self.worker.len() >= MIN_INTERVALS
            && self
                .worker_seen_ms
                .is_some_and(|seen| now_ms - seen <= WORKER_STALE_MS);
        self.source = match self.worker_state {
            _ if worker_live => Source::Worker,
            WorkerState::Disabled => Source::MainDisabled,
            WorkerState::Unavailable => Source::MainUnavailable,
            WorkerState::Live if self.worker.len() >= MIN_INTERVALS => Source::MainStale,
            WorkerState::Live | WorkerState::Pending => Source::MainPending,
        };
        let from = if worker_live {
            &self.worker
        } else {
            &self.intervals
        };
        let recent: Vec<f64> = from
            .iter()
            .skip(from.len().saturating_sub(ESTIMATE_INTERVALS))
            .copied()
            .collect();
        self.period = period_of(&recent, self.grain_ms);
        self.budget()
    }

    pub fn worker_intervals(&mut self, batch: &[f64], now_ms: f64) {
        if matches!(
            self.worker_state,
            WorkerState::Disabled | WorkerState::Unavailable
        ) {
            return;
        }
        for &interval in batch {
            push(&mut self.worker, interval);
        }
        self.worker_state = WorkerState::Live;
        self.worker_seen_ms = Some(now_ms);
    }

    pub fn worker_unavailable(&mut self) {
        if self.worker_state != WorkerState::Disabled {
            self.worker_state = WorkerState::Unavailable;
        }
    }

    pub fn disable_worker(&mut self) {
        self.worker_state = WorkerState::Disabled;
    }

    pub fn source(&self) -> Source {
        self.source
    }

    pub fn grain_ms(&self) -> f64 {
        self.grain_ms
    }

    pub fn worker_interval_log(&self) -> impl Iterator<Item = f64> + '_ {
        self.worker.iter().copied()
    }

    pub fn budget(&self) -> StepBudget {
        StepBudget::of_period(
            Duration::from_secs_f64(self.period.ms() / 1000.0),
            self.share,
            self.clock,
            self.margin,
        )
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    pub fn margin(&self) -> Duration {
        self.margin
    }

    pub fn period(&self) -> Period {
        self.period
    }

    pub fn display_period_ms(&self) -> f64 {
        self.period.ms()
    }

    pub fn intervals(&self) -> impl Iterator<Item = f64> + '_ {
        self.intervals.iter().copied()
    }

    pub fn last_interval_ms(&self) -> f64 {
        self.intervals.back().copied().unwrap_or(MAX_PERIOD_MS)
    }
}

fn push(intervals: &mut VecDeque<f64>, interval: f64) {
    if interval > 0.0 && interval < GAP_MS {
        if intervals.len() == RECENT_INTERVALS {
            intervals.pop_front();
        }
        intervals.push_back(interval);
    }
}

fn period_of(intervals: &[f64], grain_ms: f64) -> Period {
    let fallback = |nearest| Period::Fallback {
        ms: MAX_PERIOD_MS,
        nearest,
    };
    if intervals.len() < MIN_INTERVALS {
        return fallback(None);
    }
    let tolerance = 2.0 * grain_ms + JITTER_MS;
    let (low, high) = (
        MIN_PERIOD_MS.max(TOLERANCES_PER_PERIOD * tolerance) * (1.0 - BOUND_SLACK),
        MAX_PERIOD_MS * (1.0 + BOUND_SLACK),
    );
    let mut shortest: Vec<f64> = intervals
        .iter()
        .map(|&i| (i / grain_ms).round() * grain_ms)
        .collect();
    shortest.sort_by(f64::total_cmp);
    shortest.dedup();
    shortest.truncate(CANDIDATE_INTERVALS);
    let mut candidates: Vec<f64> = shortest
        .iter()
        .flat_map(|&i| {
            let first = (i / high).ceil().max(1.0) as u32;
            let last = (i / low).floor() as u32;
            (first..=last).map(move |k| i / f64::from(k))
        })
        .collect();
    candidates.sort_by(|a, b| b.total_cmp(a));
    let mut nearest: Option<f64> = None;
    for &guess in &candidates {
        let ms = refined(intervals, guess);
        if !(low..=high).contains(&ms) {
            continue;
        }
        let fit = fit(intervals, ms, tolerance);
        if fit < QUORUM {
            nearest = Some(nearest.map_or(fit, |n: f64| n.max(fit)));
            continue;
        }
        let (ms, fit) = polished(intervals, &candidates, ms, fit, tolerance);
        let (ms, fit) = lifted(intervals, ms, fit, tolerance, high);
        let (ms, fit) = descended(intervals, ms, fit, tolerance, low);
        return Period::Inferred {
            ms: ms.clamp(MIN_PERIOD_MS, MAX_PERIOD_MS),
            fit,
        };
    }
    fallback(nearest)
}

fn fit(intervals: &[f64], ms: f64, tolerance: f64) -> f64 {
    let fitting = intervals
        .iter()
        .filter(|&&i| {
            let n = (i / ms).round();
            n >= 1.0 && (i - n * ms).abs() <= tolerance
        })
        .count();
    fitting as f64 / intervals.len() as f64
}

fn refined(intervals: &[f64], guess: f64) -> f64 {
    let mut ms = guess;
    for _ in 0..2 {
        let (moment, square) = intervals.iter().fold((0.0, 0.0), |(moment, square), &i| {
            let n = (i / ms).round();
            if n >= 1.0 && (i - n * ms).abs() <= ms / 6.0 {
                (moment + i * n, square + n * n)
            } else {
                (moment, square)
            }
        });
        if square == 0.0 {
            break;
        }
        ms = moment / square;
    }
    ms
}

fn polished(
    intervals: &[f64],
    candidates: &[f64],
    ms: f64,
    fit: f64,
    tolerance: f64,
) -> (f64, f64) {
    candidates
        .iter()
        .filter(|&&guess| (guess / ms - 1.0).abs() <= POLISH)
        .map(|&guess| {
            let near = refined(intervals, guess);
            (near, self::fit(intervals, near, tolerance))
        })
        .fold(
            (ms, fit),
            |best, near| if near.1 > best.1 { near } else { best },
        )
}

fn lifted(intervals: &[f64], mut ms: f64, mut fit: f64, tolerance: f64, high: f64) -> (f64, f64) {
    'lift: loop {
        for k in [2.0, 3.0] {
            if ms * k > high {
                continue;
            }
            let multiple = refined(intervals, ms * k);
            let kept = self::fit(intervals, multiple, tolerance);
            if kept >= KEEP * fit && kept >= KEEP_FLOOR {
                (ms, fit) = (multiple, kept);
                continue 'lift;
            }
        }
        return (ms, fit);
    }
}

fn descended(intervals: &[f64], mut ms: f64, mut fit: f64, tolerance: f64, low: f64) -> (f64, f64) {
    'descend: loop {
        for k in [2.0, 3.0] {
            if ms / k < low {
                continue;
            }
            let fraction = refined(intervals, ms / k);
            let gained = self::fit(intervals, fraction, tolerance);
            if gained >= fit + DESCEND_GAIN {
                (ms, fit) = (fraction, gained);
                continue 'descend;
            }
        }
        return (ms, fit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAIN: Duration = Duration::from_micros(100);

    const WINDOWS_300_LOADED: [f64; 40] = [
        516.6, 639.5, 419.9, 449.9, 589.1, 607.9, 413.3, 200.6, 656.5, 686.7, 474.2, 431.5, 382.9,
        382.9, 383.0, 440.0, 382.9, 547.0, 370.8, 352.6, 401.2, 364.7, 358.5, 376.9, 352.5, 412.2,
        462.1, 440.4, 370.8, 389.0, 346.4, 334.3, 334.3, 492.3, 389.1, 358.6, 346.4, 352.5, 335.5,
        322.0,
    ];
    const WINDOWS_24_LOADED: [f64; 40] = [
        109.4, 303.9, 316.1, 115.5, 297.8, 303.9, 103.4, 188.3, 253.0, 91.2, 85.1, 73.0, 60.6,
        243.3, 79.0, 79.0, 72.9, 66.9, 206.6, 72.9, 60.8, 60.9, 60.9, 66.7, 206.7, 66.9, 60.7,
        67.1, 66.6, 60.8, 200.6, 60.7, 60.8, 60.8, 66.8, 66.9, 188.6, 54.6, 60.7, 67.0,
    ];
    const WINDOWS_300: [f64; 40] = [
        284.8, 375.8, 272.7, 424.3, 345.4, 321.3, 236.4, 115.1, 303.0, 230.4, 296.9, 218.2, 224.3,
        230.2, 297.0, 206.1, 206.1, 206.0, 290.9, 206.1, 200.0, 206.0, 200.0, 285.0, 199.9, 200.0,
        193.9, 200.0, 194.0, 278.8, 187.8, 188.0, 199.9, 272.8, 194.0, 193.9, 272.7, 200.0, 194.1,
        272.6,
    ];
    const WINDOWS_24: [f64; 40] = [
        54.7, 121.5, 42.6, 48.5, 121.6, 109.5, 42.5, 91.2, 36.5, 36.4, 42.5, 30.4, 36.6, 36.4,
        36.5, 103.3, 36.4, 36.6, 36.4, 36.4, 30.5, 36.4, 36.5, 36.5, 36.5, 30.4, 36.4, 36.4, 103.4,
        30.4, 36.4, 42.6, 30.4, 36.5, 36.4, 30.4, 36.5, 30.4, 36.4, 30.5,
    ];

    const WINDOWS_300_EARLY: [f64; 20] = [
        899.6, 85.1, 48.6, 121.6, 230.9, 291.8, 212.8, 285.6, 212.8, 218.8, 303.9, 194.5, 200.6,
        97.3, 182.4, 182.3, 182.3, 188.4, 182.3, 182.4,
    ];

    const THINKPAD_300: [f64; 40] = [
        500.0, 483.2, 483.4, 316.6, 433.3, 283.4, 316.6, 166.6, 283.4, 300.0, 300.0, 399.9, 283.4,
        283.3, 283.3, 283.4, 283.3, 383.3, 266.6, 266.7, 283.3, 266.6, 266.7, 266.7, 250.0, 383.2,
        266.7, 250.0, 266.6, 266.7, 300.0, 283.4, 283.2, 400.0, 266.7, 266.6, 366.6, 250.1, 249.9,
        250.1,
    ];
    const THINKPAD_24_LOADED: [f64; 40] = [
        166.7, 350.0, 100.0, 116.7, 316.7, 116.5, 116.8, 216.6, 100.0, 116.7, 100.0, 300.0, 83.2,
        83.4, 100.0, 283.3, 83.3, 83.4, 83.3, 250.0, 100.0, 66.6, 83.4, 83.3, 250.0, 66.6, 83.4,
        83.3, 66.7, 233.3, 83.3, 100.0, 100.0, 250.0, 83.3, 83.4, 66.6, 83.4, 233.2, 66.7,
    ];
    const THINKPAD_300_LOADED_EARLY: [f64; 26] = [
        101.948, 200.1, 116.6, 283.4, 550.0, 716.5, 400.0, 616.7, 466.6, 450.0, 583.3, 433.3,
        600.0, 216.7, 566.6, 599.9, 416.7, 400.0, 399.9, 400.0, 416.7, 399.9, 333.4, 433.3, 300.0,
        299.9,
    ];

    const EVEN_MAIN: [f64; 40] = [
        12.1, 18.2, 12.1, 84.9, 24.2, 12.1, 12.1, 12.2, 12.1, 12.1, 12.2, 12.1, 12.0, 12.2, 12.1,
        12.1, 12.2, 12.0, 6.1, 12.1, 12.2, 12.0, 12.2, 12.1, 12.1, 12.2, 6.0, 12.2, 12.0, 12.2,
        12.1, 12.2, 12.1, 6.0, 12.1, 12.2, 12.0, 12.2, 12.0, 12.2,
    ];
    const EVEN_WORKER: [f64; 40] = [
        5.9, 6.0, 6.1, 6.1, 6.0, 6.1, 6.2, 5.9, 6.0, 6.2, 6.0, 6.0, 6.1, 6.0, 6.0, 6.2, 6.1, 5.9,
        6.2, 6.1, 6.0, 6.0, 6.1, 6.0, 6.1, 6.2, 6.1, 5.9, 6.0, 6.3, 5.9, 6.0, 6.3, 5.8, 6.1, 6.1,
        6.0, 6.1, 6.0, 6.1,
    ];
    const THINKPAD_WORKER: [f64; 40] = [
        16.6, 16.7, 16.7, 16.6, 16.7, 16.7, 16.6, 16.7, 16.6, 16.7, 16.6, 16.7, 16.7, 16.7, 16.7,
        16.6, 16.6, 16.7, 16.7, 16.6, 16.7, 16.7, 16.7, 16.6, 16.6, 16.7, 16.7, 16.7, 16.6, 16.7,
        16.7, 16.6, 16.7, 16.6, 16.7, 16.7, 16.6, 16.7, 16.7, 16.6,
    ];
    const FIREFOX_WORKER: [f64; 40] = [
        16.08, 17.1, 16.12, 17.1, 16.08, 17.1, 17.08, 16.1, 17.14, 16.12, 17.08, 16.9, 15.92, 17.1,
        16.12, 17.08, 17.08, 16.1, 17.1, 16.1, 17.08, 16.08, 17.12, 17.1, 16.08, 17.14, 16.1,
        17.08, 16.08, 17.08, 17.08, 16.28, 17.1, 16.1, 17.1, 16.1, 17.14, 16.1, 17.1, 17.02,
    ];
    const FIREFOX_MAIN: [f64; 40] = [
        67.0, 28.0, 39.0, 16.0, 33.0, 34.0, 35.0, 15.0, 83.76, 16.24, 23.0, 43.0, 34.0, 16.0, 91.0,
        26.0, 35.0, 30.0, 17.0, 33.0, 35.0, 32.0, 34.0, 17.0, 32.0, 34.0, 33.0, 34.0, 32.0, 34.0,
        17.0, 33.0, 33.0, 33.0, 34.0, 16.0, 34.0, 33.0, 33.0, 36.0,
    ];

    const THINKPAD_EVEN_MAIN: [f64; 40] = [
        31.7, 33.4, 33.3, 33.3, 33.4, 33.3, 33.3, 16.7, 33.3, 33.3, 33.4, 33.3, 33.4, 33.3, 33.3,
        16.6, 33.4, 33.3, 33.4, 33.3, 33.3, 33.4, 33.2, 16.7, 33.4, 33.3, 33.3, 33.4, 33.3, 33.3,
        33.4, 16.6, 50.1, 16.6, 33.3, 33.3, 33.4, 33.3, 33.4, 33.3,
    ];

    fn clock() -> Duration {
        Duration::ZERO
    }

    fn fresh() -> FrameBudget {
        FrameBudget::new(0.5, Duration::from_micros(200), clock, GRAIN)
    }

    struct Lcg(u64);

    impl Lcg {
        fn unit(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }

        fn pick(&mut self, from: &[u32]) -> u32 {
            from[(self.unit() * from.len() as f64) as usize % from.len()]
        }
    }

    fn planted(hz: f64, vsyncs: &[u32], grain_ms: f64, jitter_ms: f64, rng: &mut Lcg) -> Vec<f64> {
        let period = 1000.0 / hz;
        let read = |t: f64| (t / grain_ms).floor() * grain_ms;
        let mut true_at = 1000.0;
        let mut last = read(true_at);
        vsyncs
            .iter()
            .map(|&n| {
                true_at += f64::from(n) * period;
                let at = read(true_at + (rng.unit() * 2.0 - 1.0) * jitter_ms);
                let interval = at - last;
                last = at;
                interval
            })
            .collect()
    }

    fn vsyncs(rng: &mut Lcg, from: &[u32], count: usize) -> Vec<u32> {
        (0..count).map(|_| rng.pick(from)).collect()
    }

    fn read(intervals: &[f64], grain_ms: f64) -> Period {
        let recent = &intervals[intervals.len().saturating_sub(ESTIMATE_INTERVALS)..];
        period_of(recent, grain_ms)
    }

    fn assert_reads(name: &str, period: Period, ms: f64) {
        match period {
            Period::Inferred { ms: read, .. } => {
                assert!(
                    (read / ms - 1.0).abs() < 0.01,
                    "{name}: read {read} ms, not {ms}"
                );
            },
            other => panic!("{name}: {other:?}, not {ms} ms"),
        }
    }

    #[test]
    fn planted_traces_read_their_period_or_fall_back() {
        let hz = |hz: f64| 1000.0 / hz;
        let rng = &mut Lcg(7);
        let traces: Vec<(&str, Vec<f64>, f64, Option<f64>)> = vec![
            (
                "60 Hz, the positive control",
                {
                    let v = vsyncs(rng, &[1, 1, 2, 3], 60);
                    planted(60.0, &v, 0.1, 0.0, rng)
                },
                0.1,
                Some(hz(60.0)),
            ),
            (
                "165 Hz, 4 to 17 refreshes",
                {
                    let v = vsyncs(rng, &[4, 5, 6, 7, 9, 14, 17], 60);
                    planted(165.0, &v, 0.1, 0.0, rng)
                },
                0.1,
                Some(hz(165.0)),
            ),
            (
                "144 Hz on a 5 us clock",
                {
                    let v = vsyncs(rng, &[3, 4, 5], 60);
                    planted(144.0, &v, 0.005, 0.0, rng)
                },
                0.005,
                Some(hz(144.0)),
            ),
            (
                "a 30 fps cap at 60 Hz",
                planted(60.0, &[2; 60], 0.1, 0.0, rng),
                0.1,
                Some(hz(60.0)),
            ),
            (
                "a 30 fps cap at 144 Hz",
                {
                    let v = vsyncs(rng, &[4, 5], 60);
                    planted(144.0, &v, 0.1, 0.0, rng)
                },
                0.1,
                Some(hz(144.0)),
            ),
            (
                "variable refresh",
                (0..60)
                    .map(|_| (70.0 + rng.unit() * 330.0).round() / 10.0)
                    .collect(),
                0.1,
                None,
            ),
            (
                "a switch from 60 to 144 Hz",
                {
                    let mut v = planted(60.0, &[1; 40], 0.1, 0.0, rng);
                    let fast = vsyncs(rng, &[2, 3], 40);
                    v.extend(planted(144.0, &fast, 0.1, 0.0, rng));
                    v
                },
                0.1,
                Some(hz(144.0)),
            ),
            (
                "a switch from 144 to 60 Hz",
                {
                    let fast = vsyncs(rng, &[2, 3], 40);
                    let mut v = planted(144.0, &fast, 0.1, 0.0, rng);
                    v.extend(planted(60.0, &[1; 40], 0.1, 0.0, rng));
                    v
                },
                0.1,
                Some(hz(60.0)),
            ),
            (
                "a switch from 120 to 60 Hz",
                {
                    let fast = vsyncs(rng, &[1, 2, 3], 40);
                    let mut v = planted(120.0, &fast, 0.1, 0.0, rng);
                    let slow = vsyncs(rng, &[1, 2], 40);
                    v.extend(planted(60.0, &slow, 0.1, 0.0, rng));
                    v
                },
                0.1,
                Some(hz(60.0)),
            ),
            (
                "165 Hz with 15% outliers",
                {
                    let v = vsyncs(rng, &[5, 6, 7], 60);
                    planted(165.0, &v, 0.1, 0.0, rng)
                        .into_iter()
                        .map(|i| {
                            if rng.unit() < 0.15 {
                                (200.0 + rng.unit() * 1000.0).round() / 10.0
                            } else {
                                i
                            }
                        })
                        .collect()
                },
                0.1,
                Some(hz(165.0)),
            ),
            (
                "165 Hz with 0.1 ms of refresh jitter",
                {
                    let v = vsyncs(rng, &[5, 6, 7], 60);
                    planted(165.0, &v, 0.1, 0.1, rng)
                },
                0.1,
                Some(hz(165.0)),
            ),
            (
                "165 Hz, mostly six refreshes",
                {
                    let v = vsyncs(rng, &[6, 6, 6, 5, 7], 60);
                    planted(165.0, &v, 0.1, 0.0, rng)
                },
                0.1,
                Some(hz(165.0)),
            ),
        ];
        for (name, intervals, grain, period) in traces {
            match period {
                Some(ms) => assert_reads(name, read(&intervals, grain), ms),
                None => assert!(
                    matches!(read(&intervals, grain), Period::Fallback { ms, .. } if ms == MAX_PERIOD_MS),
                    "{name}: {:?}",
                    read(&intervals, grain)
                ),
            }
        }
    }

    #[test]
    fn logged_windows_read_this_panels_period() {
        assert!(fit(&WINDOWS_300_EARLY, 2.0 * 6.078, 0.3) >= QUORUM);
        assert_reads("300 nodes, early", period_of(&WINDOWS_300_EARLY, 0.1), 6.07);
        let early = &THINKPAD_300_LOADED_EARLY;
        assert!(fit(early, 1000.0 / 60.003 / 2.0, 0.3) >= fit(early, 1000.0 / 60.003, 0.3));
        for (name, window) in [
            ("ThinkPad, 300 nodes", &THINKPAD_300[..]),
            ("ThinkPad, 24 nodes, loaded", &THINKPAD_24_LOADED[..]),
            (
                "ThinkPad, 300 nodes, loaded, early",
                &THINKPAD_300_LOADED_EARLY[..],
            ),
        ] {
            assert_reads(name, period_of(window, 0.1), 1000.0 / 60.003);
        }
        for (name, window) in [
            ("300 nodes", WINDOWS_300),
            ("24 nodes", WINDOWS_24),
            ("300 nodes, loaded", WINDOWS_300_LOADED),
            ("24 nodes, loaded", WINDOWS_24_LOADED),
        ] {
            assert_reads(name, period_of(&window, 0.1), 6.07);
        }
    }

    #[test]
    fn even_multiples_overestimate_the_period() {
        let rng = &mut Lcg(3);
        let v = vsyncs(rng, &[2, 4, 6], 60);
        assert_reads(
            "even multiples",
            read(&planted(165.0, &v, 0.1, 0.0, rng), 0.1),
            2000.0 / 165.0,
        );
        let doubled = planted(60.0, &[2, 4, 2], 0.1, 0.0, rng);
        assert!(matches!(
            read(&doubled, 0.1),
            Period::Fallback { .. } | Period::Inferred { .. }
        ));
        let mut budget = fresh();
        budget.frame(1000.0);
        for &interval in doubled.iter().cycle().take(40) {
            let at = budget.last_ms.unwrap() + interval;
            budget.frame(at);
        }
        assert_eq!(
            budget.budget().per_frame.as_micros(),
            8_333,
            "two 60 Hz refreshes are past the cap"
        );
    }

    #[test]
    fn the_budget_follows_the_period_read() {
        let mut budget = fresh();
        let us = |budget: &FrameBudget| budget.budget().per_frame.as_micros();
        assert_eq!(us(&budget), 8_333, "60 Hz before any interval");
        let rng = &mut Lcg(11);
        budget.frame(1000.0);
        let v = vsyncs(rng, &[4, 5, 6], 60);
        for interval in planted(165.0, &v, 0.1, 0.0, rng) {
            let at = budget.last_ms.unwrap() + interval;
            budget.frame(at);
        }
        assert!(us(&budget).abs_diff(3_030) <= 2, "{}", us(&budget));
        let at = budget.last_ms.unwrap() + 1500.0;
        budget.frame(at);
        assert!(
            us(&budget).abs_diff(3_030) <= 2,
            "the gap is not an interval"
        );
        for interval in planted(60.0, &[1; 40], 0.1, 0.0, rng) {
            let at = budget.last_ms.unwrap() + interval;
            budget.frame(at);
        }
        assert!(
            us(&budget).abs_diff(8_333) <= 2,
            "165 Hz's intervals aged out: {}",
            us(&budget)
        );
        assert_eq!(budget.budget().margin, Duration::from_micros(200));
        assert_eq!(
            budget.intervals().count(),
            100,
            "60 + 40 intervals, the gap not one"
        );
    }

    #[test]
    fn the_worker_breaks_the_even_tie_and_the_main_thread_stands_in() {
        let feed = |budget: &mut FrameBudget, worker: bool| {
            budget.frame(1000.0);
            for (i, &interval) in EVEN_MAIN.iter().enumerate() {
                if worker {
                    let now = budget.last_ms.unwrap();
                    budget.worker_intervals(&EVEN_WORKER[i..=i], now);
                }
                let at = budget.last_ms.unwrap() + interval;
                budget.frame(at);
            }
        };
        let mut budget = fresh();
        feed(&mut budget, true);
        assert_eq!(budget.source(), Source::Worker);
        assert_reads("worker", budget.period(), 1000.0 / 165.0);

        let mut budget = fresh();
        budget.disable_worker();
        feed(&mut budget, true);
        assert_eq!(budget.source(), Source::MainDisabled);
        assert_reads("worker off", budget.period(), 2000.0 / 165.0);

        let mut budget = fresh();
        budget.worker_unavailable();
        feed(&mut budget, true);
        assert_eq!(budget.source(), Source::MainUnavailable);
        assert_reads("no worker rAF", budget.period(), 2000.0 / 165.0);

        let mut budget = fresh();
        feed(&mut budget, true);
        let at = budget.last_ms.unwrap() + 600.0;
        budget.frame(at);
        let at = budget.last_ms.unwrap() + 600.0;
        budget.frame(at);
        assert_eq!(budget.source(), Source::MainStale, "1.2 s without a batch");
    }

    #[test]
    fn worker_intervals_read_both_machines_and_a_coarse_clock() {
        assert_reads(
            "worker, 165 Hz",
            period_of(&EVEN_WORKER, 0.1),
            1000.0 / 165.0,
        );
        assert_reads(
            "ThinkPad worker",
            period_of(&THINKPAD_WORKER, 0.1),
            1000.0 / 60.003,
        );
        assert_reads(
            "Firefox worker",
            period_of(&FIREFOX_WORKER, 1.0),
            1000.0 / 60.003,
        );
        assert_reads(
            "ThinkPad main, mostly two refreshes",
            period_of(&THINKPAD_EVEN_MAIN, 0.1),
            1000.0 / 60.003,
        );
        assert!(fit(&FIREFOX_MAIN, 4.17, 2.1) >= QUORUM);
        let main = period_of(&FIREFOX_MAIN, 1.0).ms();
        assert!(
            (main / (1000.0 / 60.003) - 1.0).abs() < 0.01,
            "Firefox's main thread read {main} ms, not the period or the cap"
        );
    }
}
