use std::collections::VecDeque;
use std::time::Duration;

use graphshell::speed_bar::{self, BudgetFit, FitFrame};
use cartography::canvas::{Canvas, Speed};
use kernel::graph::NodeKey;
use taproot::ProbeSnapshot;

use super::Shared;

const WINDOW: usize = 30;
const SAMPLE: usize = 8;
const LOG_LINES: usize = 40;

#[derive(Default)]
pub(super) struct PaceWindow {
    sample: Vec<NodeKey>,
    last: Option<Vec<(f32, f32)>>,
    frames: VecDeque<Frame>,
    since_log: usize,
    logged: usize,
    above: usize,
    worst_over_budget_us: Option<i64>,
    over_grain: usize,
    worst_frame: Option<(Duration, Duration, u32, usize)>,
    floor_over: usize,
    marked: Option<f32>,
    grain_us: i64,
}

pub(super) fn record(shared: &Shared, canvas: &Canvas, moving: bool, budget: Duration) {
    let wall = Duration::from_secs_f64(shared.frame_budget.borrow().last_interval_ms() / 1000.0);
    let mut window = shared.pace.borrow_mut();
    window.record(canvas, moving, budget, wall);
    if !shared.speed.explicit || !moving || window.logged == LOG_LINES {
        return;
    }
    window.since_log += 1;
    if window.since_log < WINDOW {
        return;
    }
    window.since_log = 0;
    window.logged += 1;
    let pace = canvas.physics_pace();
    let summary = window.summary();
    let frame_budget = shared.frame_budget.borrow();
    shared.physics_log.borrow_mut().push(format!(
        "pace: speed {} effective {} bound {} ticks {} over {} frames drawn-moved {} \
         stepped {} compute-max {} us over-budget-max {} us budget {} us ({} of a {:.2} ms \
         display period, {} at {} from the {}; last frame {:.1} ms) margin {} us; every window: \
         worst {} us, {} frames past the grain",
        crate::web_speed::field(canvas.physics_speed()),
        pace.effective_speed
            .map_or_else(|| "none".into(), |speed| format!("{speed:.3}")),
        pace.budget_bound,
        pace.ticks,
        summary.frames,
        summary.moved,
        summary.stepped,
        summary.compute_max.as_micros(),
        summary.over_budget_us,
        budget.as_micros(),
        frame_budget.share(),
        frame_budget.display_period_ms(),
        crate::web_speed::period_fields(&frame_budget).0,
        crate::web_speed::period_fields(&frame_budget).1,
        frame_budget.source().label(),
        frame_budget.last_interval_ms(),
        frame_budget.margin().as_micros(),
        window.worst_field(),
        window.over_grain,
    ));
}

#[derive(Clone, Copy)]
struct Frame {
    drawn_moved: bool,
    stepped: bool,
    compute: Duration,
    admitted_until: Option<Duration>,
    budget: Duration,
    fit: Option<FitFrame>,
}

struct Summary {
    frames: usize,
    moved: usize,
    stepped: usize,
    compute_max: Duration,
    over_budget_us: i64,
}

impl PaceWindow {
    pub(super) fn with_grain(grain_us: i64) -> Self {
        Self {
            grain_us,
            ..Self::default()
        }
    }

    pub(super) fn record(
        &mut self,
        canvas: &Canvas,
        moving: bool,
        budget: Duration,
        wall: Duration,
    ) {
        if self.sample.is_empty() {
            let mut keys: Vec<NodeKey> = canvas.graph().nodes().map(|(key, _)| key).collect();
            keys.sort_by_key(|key| key.index());
            keys.truncate(SAMPLE);
            self.sample = keys;
        }
        let drawn: Vec<(f32, f32)> = self
            .sample
            .iter()
            .filter_map(|&key| canvas.screen_position_of(key))
            .collect();
        let previous = self.last.replace(drawn);
        if !moving {
            self.frames.clear();
            return;
        }
        let report = canvas.elapsed_step_report().unwrap_or_default();
        if canvas.physics_speed() > Speed::REAL_TIME {
            let micros = |duration: Duration| duration.as_micros().min(i64::MAX as u128) as i64;
            let grain = self.grain_us;
            match report.admitted_until {
                Some(until) if report.admitted > 0 => {
                    let over = micros(until) - micros(budget);
                    self.above += 1;
                    if self.worst_over_budget_us.is_none_or(|worst| over > worst) {
                        self.worst_frame = Some((budget, until, report.steps, self.above));
                    }
                    self.worst_over_budget_us =
                        Some(self.worst_over_budget_us.map_or(over, |w| w.max(over)));
                    if over > grain {
                        self.over_grain += 1;
                    }
                },
                _ => {
                    if micros(report.compute.unwrap_or_default()) - micros(budget) > grain {
                        self.floor_over += 1;
                    }
                },
            }
        }
        if self.frames.len() == WINDOW {
            self.frames.pop_front();
        }
        self.frames.push_back(Frame {
            drawn_moved: previous.as_ref() != self.last.as_ref(),
            stepped: report.steps > 0,
            compute: report.compute.unwrap_or_default(),
            admitted_until: report.admitted_until.filter(|_| report.admitted > 0),
            budget,
            fit: (canvas.physics_speed() > Speed::REAL_TIME).then(|| FitFrame {
                steps: report.steps,
                floor: report.steps.saturating_sub(report.admitted),
                compute: report.compute.unwrap_or_default(),
                budget,
                wall,
            }),
        });
    }

    fn bar(&self, speed: Speed, margin: Duration) -> Option<(f32, BudgetFit)> {
        if speed <= Speed::REAL_TIME || speed == Speed::UNCAPPED {
            return None;
        }
        let marked = self.marked.filter(|marked| *marked > 0.0)?;
        let frames: Vec<FitFrame> = self.frames.iter().filter_map(|frame| frame.fit).collect();
        let fit = speed_bar::budget_fit(&frames, margin)?;
        Some((speed_bar::bar(speed.factor(), marked, fit), fit))
    }

    fn worst_field(&self) -> String {
        self.worst_over_budget_us
            .map_or_else(|| "none".into(), |worst| worst.to_string())
    }

    fn summary(&self) -> Summary {
        let count = |f: fn(&Frame) -> bool| self.frames.iter().filter(|frame| f(frame)).count();
        let micros = |duration: Duration| duration.as_micros().min(i64::MAX as u128) as i64;
        Summary {
            frames: self.frames.len(),
            moved: count(|f| f.drawn_moved),
            stepped: count(|f| f.stepped),
            compute_max: self
                .frames
                .iter()
                .map(|frame| frame.compute)
                .max()
                .unwrap_or_default(),
            over_budget_us: self
                .frames
                .iter()
                .filter_map(|frame| {
                    frame
                        .admitted_until
                        .map(|until| micros(until) - micros(frame.budget))
                })
                .max()
                .unwrap_or(i64::MIN),
        }
    }
}

pub(super) fn pace_line(label: &str, canvas: &Canvas, shared: &Shared) -> String {
    let window = shared.pace.borrow();
    let frame_budget = shared.frame_budget.borrow();
    let shown = |speed: Option<f32>| speed.map_or_else(|| "none".into(), |s| format!("{s:.3}"));
    let effective = canvas.physics_pace().effective_speed;
    format!(
        "pace {label}: speed {} effective {} (marked {}, ratio {}) budget {} us margin {} us \
         display period {:.3} ms ({}, fitting {} of the recent intervals from the {}, a {} us \
         clock); every window: {} \
         frames the gate admitted ticks in, worst {} us over budget ({}), {} past the grain; \
         {} floor-only frames past it; bar {}",
        crate::web_speed::field(canvas.physics_speed()),
        shown(effective),
        shown(window.marked),
        match (effective, window.marked) {
            (Some(now), Some(marked)) if marked > 0.0 => format!("{:.3}", now / marked),
            _ => "none".into(),
        },
        frame_budget.budget().per_frame.as_micros(),
        frame_budget.margin().as_micros(),
        frame_budget.display_period_ms(),
        crate::web_speed::period_fields(&frame_budget).0,
        crate::web_speed::period_fields(&frame_budget).1,
        frame_budget.source().label(),
        window.grain_us,
        window.above,
        window.worst_field(),
        window.worst_frame.map_or_else(
            || "no frame".into(),
            |(budget, until, steps, nth)| format!(
                "frame {nth}: admitted ticks ended at {} us of {steps} ticks against a {} us \
                 budget",
                until.as_micros(),
                budget.as_micros()
            )
        ),
        window.over_grain,
        window.floor_over,
        bar_field(&window, canvas, &frame_budget),
    )
}

fn bar_field(
    window: &PaceWindow,
    canvas: &Canvas,
    frame_budget: &crate::web_speed::FrameBudget,
) -> String {
    let speed = canvas.physics_speed();
    let marked = window.marked.unwrap_or_default();
    window.bar(speed, frame_budget.margin()).map_or_else(
        || "none".into(),
        |(bar, fit)| {
            format!(
                "{bar:.3} (half the lesser of {}x the marked {marked:.3} and the {:.3} the \
                 budget fits, {:.1} ticks a frame at {:.1} us a tick)",
                speed.factor(),
                fit.speed,
                fit.ticks,
                fit.tick.as_secs_f64() * 1e6,
            )
        },
    )
}

pub(super) fn mark_line(label: &str, canvas: &Canvas, shared: &Shared) -> String {
    let effective = canvas.physics_pace().effective_speed;
    shared.pace.borrow_mut().marked = effective;
    format!(
        "pace mark {label}: speed {} effective {}",
        crate::web_speed::field(canvas.physics_speed()),
        effective.map_or_else(|| "none".into(), |speed| format!("{speed:.3}")),
    )
}

pub(super) fn intervals_line(label: &str, shared: &Shared) -> String {
    let frame_budget = shared.frame_budget.borrow();
    let main: Vec<String> = frame_budget
        .intervals()
        .map(|ms| format!("{ms:.3}"))
        .collect();
    let worker: Vec<String> = frame_budget
        .worker_interval_log()
        .map(|ms| format!("{ms:.3}"))
        .collect();
    format!(
        "intervals {label}: {}\nintervals-worker {label}: {}",
        main.join(" "),
        worker.join(" "),
    )
}

pub(super) fn fields(snapshot: ProbeSnapshot, canvas: &Canvas, shared: &Shared) -> ProbeSnapshot {
    let pace = canvas.physics_pace();
    let step = canvas.elapsed_step_report().unwrap_or_default();
    let summary = shared.pace.borrow().summary();
    let frame_budget = shared.frame_budget.borrow();
    snapshot
        .with_field(
            "physics-speed",
            crate::web_speed::field(canvas.physics_speed()),
        )
        .with_field(
            "physics-effective-speed",
            pace.effective_speed
                .map_or_else(|| "none".into(), |speed| format!("{speed:.3}")),
        )
        .with_field("physics-budget-bound", pace.budget_bound.to_string())
        .with_field(
            "physics-budget-us",
            frame_budget.budget().per_frame.as_micros().to_string(),
        )
        .with_field("physics-budget-share", frame_budget.share().to_string())
        .with_field(
            "display-period-ms",
            format!("{:.2}", frame_budget.display_period_ms()),
        )
        .with_field(
            "display-period-source",
            crate::web_speed::period_fields(&frame_budget).0,
        )
        .with_field("display-period-from", frame_budget.source().label())
        .with_field(
            "clock-grain-us",
            format!("{:.0}", frame_budget.grain_ms() * 1000.0),
        )
        .with_field(
            "frame-interval-ms",
            format!("{:.1}", frame_budget.last_interval_ms()),
        )
        .with_field("physics-ticks", pace.ticks.to_string())
        .with_field("physics-owed-steps", step.owed_steps.to_string())
        .with_field("pace-frames", summary.frames.to_string())
        .with_field("pace-drawn-moved", summary.moved.to_string())
        .with_field("pace-stepped", summary.stepped.to_string())
        .with_field(
            "pace-compute-max-us",
            summary.compute_max.as_micros().to_string(),
        )
        .with_field("pace-over-budget-us", summary.over_budget_us.to_string())
        .with_field(
            "pace-over-budget-worst-us",
            shared.pace.borrow().worst_field(),
        )
        .with_field(
            "pace-over-grain-frames",
            shared.pace.borrow().over_grain.to_string(),
        )
        .with_field("pace-gated-frames", shared.pace.borrow().above.to_string())
        .with_field(
            "physics-effective-marked",
            shared
                .pace
                .borrow()
                .marked
                .map_or_else(|| "none".into(), |speed| format!("{speed:.3}")),
        )
        .with_field(
            "physics-effective-over-marked",
            match (pace.effective_speed, shared.pace.borrow().marked) {
                (Some(now), Some(marked)) if marked > 0.0 => format!("{:.3}", now / marked),
                _ => "none".into(),
            },
        )
        .with_field(
            "physics-effective-over-bar",
            match (
                pace.effective_speed,
                shared
                    .pace
                    .borrow()
                    .bar(canvas.physics_speed(), frame_budget.margin()),
            ) {
                (Some(now), Some((bar, _))) if bar > 0.0 => format!("{:.3}", now / bar),
                _ => "none".into(),
            },
        )
        .with_field(
            "pace-floor-over-frames",
            shared.pace.borrow().floor_over.to_string(),
        )
        .with_field(
            "physics-budget-margin-us",
            frame_budget.margin().as_micros().to_string(),
        )
}
