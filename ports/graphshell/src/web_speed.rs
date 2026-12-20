use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(crate) use graphshell::frame_budget::{FrameBudget, Period};
use cartography::canvas::physics_controls::{MAX_SPEED, speed_label};
use cartography::canvas::{Canvas, DEFAULT_BUDGET_SHARE, ElapsedStepConfig, Speed};

use crate::web_timing::now_ms;

const DEFAULT_MARGIN_STEPS: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PeriodSource {
    Worker,
    Main,
    PlantedFailure,
}

pub(crate) fn clock_grain() -> Duration {
    let mut step = f64::INFINITY;
    for _ in 0..5 {
        let start = now_ms();
        let mut next = start;
        for _ in 0..10_000_000 {
            next = now_ms();
            if next != start {
                break;
            }
        }
        if next > start {
            step = step.min(next - start);
        }
    }
    let ms = if step.is_finite() {
        step.clamp(0.001, 100.0)
    } else {
        0.1
    };
    Duration::from_secs_f64(ms / 1000.0)
}
const NOTE_INTERVAL_MS: f64 = 500.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpeedOptions {
    pub(crate) speed: Speed,
    pub(crate) share: f64,
    pub(crate) margin: Duration,
    pub(crate) grain: Duration,
    pub(crate) period_source: PeriodSource,
    pub(crate) plant: Option<(Duration, u64)>,
    pub(crate) plant_max_frame: Option<Duration>,
    pub(crate) plant_owed: bool,
    pub(crate) explicit: bool,
}

pub(crate) fn options() -> Result<SpeedOptions, String> {
    let search = web_sys::window()
        .ok_or("no window")?
        .location()
        .search()
        .map_err(|_| "cannot read page options")?;
    let params =
        web_sys::UrlSearchParams::new_with_str(&search).map_err(|_| "invalid page options")?;
    let speed = match params.get("physics_speed").as_deref() {
        Some(MAX_SPEED) => Speed::UNCAPPED,
        Some(value) => Speed::from_factor(value.parse().map_err(|_| "invalid physics_speed")?),
        None => Speed::REAL_TIME,
    };
    let share = match params.get("physics_budget_share") {
        Some(value) => value
            .parse::<f64>()
            .ok()
            .filter(|share| *share > 0.0 && *share <= 1.0)
            .ok_or("physics_budget_share wants a share in (0, 1]")?,
        None => DEFAULT_BUDGET_SHARE,
    };
    let grain = clock_grain();
    let margin = match params.get("physics_budget_margin_us") {
        Some(value) => Duration::from_micros(
            value
                .parse::<u64>()
                .map_err(|_| "physics_budget_margin_us wants whole microseconds")?,
        ),
        None => grain.mul_f64(DEFAULT_MARGIN_STEPS),
    };
    let period_source = match (
        params.get("physics_period_source").as_deref(),
        params.get("physics_plant_worker").as_deref(),
    ) {
        (_, Some("fail")) => PeriodSource::PlantedFailure,
        (Some("main"), _) => PeriodSource::Main,
        (None | Some("worker"), None) => PeriodSource::Worker,
        _ => {
            return Err(
                "physics_period_source wants worker or main, physics_plant_worker fail".into(),
            );
        },
    };
    let plant = match params.get("physics_plant_stall_ms") {
        Some(value) => {
            let stall = value
                .parse::<u64>()
                .map_err(|_| "physics_plant_stall_ms wants whole milliseconds")?;
            let every = match params.get("physics_plant_every") {
                Some(every) => every
                    .parse::<u64>()
                    .ok()
                    .filter(|every| *every > 0)
                    .ok_or("physics_plant_every wants a count above 0")?,
                None => 97,
            };
            Some((Duration::from_millis(stall), every))
        },
        None => None,
    };
    let plant_max_frame = match params.get("physics_plant_max_frame_ms") {
        Some(value) => {
            Some(Duration::from_millis(value.parse::<u64>().map_err(
                |_| "physics_plant_max_frame_ms wants whole milliseconds",
            )?))
        },
        None => None,
    };
    let plant_owed = match params.get("physics_plant_owed").as_deref() {
        Some("1x") => true,
        None => false,
        Some(_) => return Err("physics_plant_owed wants 1x".into()),
    };
    Ok(SpeedOptions {
        speed,
        share,
        margin,
        grain,
        period_source,
        plant,
        plant_max_frame,
        plant_owed,
        explicit: [
            "physics_speed",
            "physics_budget_share",
            "physics_budget_margin_us",
        ]
        .iter()
        .any(|name| params.has(name)),
    })
}

pub(crate) fn clock() -> Duration {
    Duration::from_secs_f64(now_ms().max(0.0) / 1000.0)
}

pub(crate) fn plant_max_frame(canvas: &Canvas, wait: Option<Duration>) {
    if let Some(wait) = wait
        && canvas.physics_speed() == Speed::UNCAPPED
    {
        let until = now_ms() + wait.as_secs_f64() * 1000.0;
        while now_ms() < until {}
    }
}

pub(crate) fn planted_owed(
    config: ElapsedStepConfig,
    speed: Speed,
    wall: Duration,
    plant: bool,
) -> ElapsedStepConfig {
    if !plant || speed <= Speed::REAL_TIME || speed == Speed::UNCAPPED {
        return config;
    }
    ElapsedStepConfig {
        max_elapsed: wall.min(config.max_elapsed).div_f32(speed.factor()),
        ..config
    }
}

pub(crate) fn frame_budget(options: SpeedOptions) -> FrameBudget {
    let clock = match options.plant {
        Some((stall, every)) => {
            PLANT_STALL_US.store(stall.as_micros() as u64, Ordering::Relaxed);
            PLANT_EVERY.store(every, Ordering::Relaxed);
            planted_clock
        },
        None => clock,
    };
    let mut budget = FrameBudget::new(options.share, options.margin, clock, options.grain);
    if options.period_source == PeriodSource::Main {
        budget.disable_worker();
    }
    budget
}

static PLANT_STALL_US: AtomicU64 = AtomicU64::new(0);
static PLANT_EVERY: AtomicU64 = AtomicU64::new(0);
static PLANT_READINGS: AtomicU64 = AtomicU64::new(0);

fn planted_clock() -> Duration {
    let every = PLANT_EVERY.load(Ordering::Relaxed);
    if every > 0 && PLANT_READINGS.fetch_add(1, Ordering::Relaxed) % every == every - 1 {
        let until = now_ms() + PLANT_STALL_US.load(Ordering::Relaxed) as f64 / 1000.0;
        while now_ms() < until {}
    }
    clock()
}

pub(crate) fn period_fields(budget: &FrameBudget) -> (&'static str, String) {
    match budget.period() {
        Period::Inferred { fit, .. } => ("inferred", format!("{fit:.2}")),
        Period::Fallback { nearest, .. } => (
            "fallback",
            nearest.map_or_else(|| "none".into(), |share| format!("{share:.2}")),
        ),
    }
}

pub(crate) fn apply(canvas: &mut Canvas, options: SpeedOptions, budget: &FrameBudget) {
    canvas.set_physics_speed(options.speed);
    canvas.set_physics_step_budget(Some(budget.budget()));
}

pub(crate) fn field(speed: Speed) -> String {
    if speed == Speed::UNCAPPED {
        MAX_SPEED.into()
    } else {
        speed.factor().to_string()
    }
}

pub(crate) fn board_line(speed: Speed) -> String {
    format!(
        "Board speed {}, from your Speed setting",
        speed_label(speed)
    )
}

pub(crate) fn reached(canvas: &Canvas) -> Option<String> {
    let pace = canvas.physics_pace();
    pace.effective_speed.map(|reached| {
        if pace.budget_bound {
            format!("Reached {reached:.1}x: the frame budget is full")
        } else {
            format!("Reached {reached:.1}x")
        }
    })
}

#[derive(Default)]
pub(crate) struct ReachedNote {
    shown: Option<String>,
    at_ms: f64,
}

impl ReachedNote {
    pub(crate) fn update(&mut self, canvas: &Canvas) -> (Option<String>, bool) {
        let now = now_ms();
        let next = reached(canvas);
        let changed = next.is_some() != self.shown.is_some()
            || (next != self.shown && now - self.at_ms >= NOTE_INTERVAL_MS);
        if changed {
            self.shown = next;
            self.at_ms = now;
        }
        (self.shown.clone(), changed)
    }
}
