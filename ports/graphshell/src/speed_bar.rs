use std::time::Duration;

use cartography::canvas::TICK_DT;

pub const BAR_SHARE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitFrame {
    pub steps: u32,
    pub floor: u32,
    pub compute: Duration,
    pub budget: Duration,
    pub wall: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BudgetFit {
    pub tick: Duration,
    pub ticks: f32,
    pub speed: f32,
}

pub fn budget_fit(frames: &[FitFrame], margin: Duration) -> Option<BudgetFit> {
    let steps: u64 = frames.iter().map(|frame| u64::from(frame.steps)).sum();
    let compute: Duration = frames.iter().map(|frame| frame.compute).sum();
    let wall: Duration = frames.iter().map(|frame| frame.wall).sum();
    if steps == 0 || compute.is_zero() || wall.is_zero() {
        return None;
    }
    let tick = compute.as_secs_f64() / steps as f64;
    let fits: f64 = frames
        .iter()
        .map(|frame| {
            let room = frame.budget.saturating_sub(margin).as_secs_f64();
            (room / tick).floor().max(f64::from(frame.floor))
        })
        .sum();
    Some(BudgetFit {
        tick: Duration::from_secs_f64(tick),
        ticks: (fits / frames.len() as f64) as f32,
        speed: (fits * f64::from(TICK_DT) / wall.as_secs_f64()) as f32,
    })
}

pub fn bar(factor: f32, marked: f32, fit: BudgetFit) -> f32 {
    BAR_SHARE * (factor * marked).min(fit.speed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARGIN: Duration = Duration::from_micros(200);

    fn frames(count: usize, steps: u32, floor: u32, tick_us: u64, wall_ms: u64) -> Vec<FitFrame> {
        vec![
            FitFrame {
                steps,
                floor,
                compute: Duration::from_micros(tick_us * u64::from(steps)),
                budget: Duration::from_millis(3),
                wall: Duration::from_millis(wall_ms),
            };
            count
        ]
    }

    #[test]
    fn the_budget_fits_its_share_less_the_margin_at_the_measured_tick_cost() {
        let fit = budget_fit(&frames(10, 50, 3, 20, 100), MARGIN).unwrap();
        assert_eq!(fit.tick, Duration::from_micros(20));
        assert_eq!(fit.ticks, 140.0);
        assert!((fit.speed - 140.0 / 60.0 / 0.1).abs() < 1e-3, "{fit:?}");
        let dear = budget_fit(&frames(10, 50, 3, 40, 100), MARGIN).unwrap();
        assert_eq!(dear.ticks, 70.0);
        assert!((dear.speed * 2.0 - fit.speed).abs() < 1e-3);
        let unmargined = budget_fit(&frames(10, 50, 3, 20, 100), Duration::ZERO).unwrap();
        assert_eq!(unmargined.ticks, 150.0);
    }

    #[test]
    fn a_floor_past_the_budget_counts_the_floor_it_ran() {
        let fit = budget_fit(&frames(4, 3, 3, 1_500, 200), MARGIN).unwrap();
        assert_eq!(fit.ticks, 3.0);
    }

    #[test]
    fn nothing_fits_until_a_tick_is_timed() {
        assert_eq!(budget_fit(&[], MARGIN), None);
        assert_eq!(budget_fit(&frames(4, 0, 0, 20, 100), MARGIN), None);
    }

    #[test]
    fn the_bar_is_half_the_lesser_of_the_dial_and_the_budget() {
        let fit = |speed| BudgetFit {
            tick: Duration::from_micros(60),
            ticks: 47.0,
            speed,
        };
        assert_eq!(bar(50.0, 0.25, fit(5.8)), 2.9);
        assert_eq!(bar(50.0, 1.0, fit(833.0)), 25.0);
    }
}
