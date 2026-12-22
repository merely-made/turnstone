#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

impl Summary {
    pub fn of(values: &[f64]) -> Option<Self> {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let max = *sorted.last()?;
        let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
        Some(Self {
            p50: at(0.5),
            p95: at(0.95),
            p99: at(0.99),
            max,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refreshes {
    pub period_ms: f64,
    pub offered: u64,
    pub missed: u64,
}

impl Refreshes {
    pub fn of(intervals_ms: &[f64], period_ms: f64) -> Option<Self> {
        if period_ms.is_nan() || period_ms <= 0.0 || intervals_ms.is_empty() {
            return None;
        }
        let offered = intervals_ms
            .iter()
            .map(|interval| (interval / period_ms).round().max(1.0) as u64)
            .sum::<u64>();
        Some(Self {
            period_ms,
            offered,
            missed: offered - intervals_ms.len() as u64,
        })
    }

    pub fn missed_share(self) -> f64 {
        self.missed as f64 / self.offered as f64
    }
}

#[derive(Debug, Default)]
pub struct InputDelays {
    waiting: Vec<f64>,
    drawn: Vec<f64>,
    shown_ms: Vec<f64>,
}

impl InputDelays {
    pub fn input(&mut self, at_ms: f64) {
        self.waiting.push(at_ms);
    }

    pub fn frame(&mut self, now_ms: f64) {
        self.shown_ms
            .extend(self.drawn.drain(..).map(|at| (now_ms - at).max(0.0)));
        self.drawn.append(&mut self.waiting);
    }

    pub fn shown_ms(&self) -> &[f64] {
        &self.shown_ms
    }

    pub fn unshown(&self) -> usize {
        self.waiting.len() + self.drawn.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_frame_counts_every_refresh_it_missed() {
        let intervals = [16.6, 16.7, 50.0, 16.5, 9.0];
        let refreshes = Refreshes::of(&intervals, 16.667).unwrap();
        assert_eq!((refreshes.offered, refreshes.missed), (7, 2));
        assert!((refreshes.missed_share() - 2.0 / 7.0).abs() < 1e-9);
        assert_eq!(Refreshes::of(&intervals, 0.0), None);
        assert_eq!(Refreshes::of(&[], 16.667), None);
    }

    #[test]
    fn an_input_counts_as_shown_when_the_frame_after_its_own_begins() {
        let mut delays = InputDelays::default();
        delays.input(5.0);
        delays.frame(10.0);
        delays.input(12.0);
        assert!(delays.shown_ms().is_empty());
        delays.frame(26.0);
        assert_eq!(delays.shown_ms(), [21.0]);
        assert_eq!(delays.unshown(), 1);
        delays.frame(42.0);
        assert_eq!(delays.shown_ms(), [21.0, 30.0]);
        assert_eq!(delays.unshown(), 0);
    }

    #[test]
    fn the_worst_hundredth_is_reported_apart_from_the_worst_frame() {
        let mut values: Vec<f64> = (1..=200).map(f64::from).collect();
        values.push(1000.0);
        let summary = Summary::of(&values).unwrap();
        assert_eq!((summary.p99, summary.max), (199.0, 1000.0));
        assert_eq!(Summary::of(&[]), None);
    }
}
