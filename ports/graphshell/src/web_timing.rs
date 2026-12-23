use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use graphshell::frame_pacing::{InputDelays, Refreshes, Summary};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, closure::Closure};

thread_local! {
    static HIDDEN_EPOCH: Cell<u64> = const { Cell::new(0) };
    static VISIBILITY_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static INPUTS: RefCell<Option<InputDelays>> = const { RefCell::new(None) };
}

fn hidden_epoch() -> u64 {
    HIDDEN_EPOCH.with(Cell::get)
}

fn observe_visibility() -> Result<(), String> {
    if VISIBILITY_INSTALLED.with(Cell::get) {
        return Ok(());
    }
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("no document")?;
    let observed_document = document.clone();
    let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |_| {
        if observed_document.hidden() {
            HIDDEN_EPOCH.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
        }
    });
    document
        .add_event_listener_with_callback("visibilitychange", listener.as_ref().unchecked_ref())
        .map_err(|_| "could not observe timing visibility")?;
    listener.forget();
    let inputs = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| {
        INPUTS.with_borrow_mut(|inputs| {
            if let Some(inputs) = inputs {
                inputs.input(event.time_stamp());
            }
        });
    });
    for kind in [
        "pointermove",
        "pointerdown",
        "pointerup",
        "wheel",
        "keydown",
    ] {
        document
            .add_event_listener_with_callback_and_bool(kind, inputs.as_ref().unchecked_ref(), true)
            .map_err(|_| "could not observe timing input")?;
    }
    inputs.forget();
    VISIBILITY_INSTALLED.with(|installed| installed.set(true));
    Ok(())
}

const GPU_FRAMES: u32 = 2000;

pub(crate) type Gpu<'a> = Option<(&'a wgpu::Device, &'a wgpu::Queue)>;

pub(crate) fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map(|performance| performance.now())
        .unwrap_or_default()
}

pub(crate) fn page_hidden() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.hidden())
}

#[derive(Default)]
pub(crate) struct FrameTiming {
    window: Option<Window>,
    closing: Option<Closing>,
    reports: Vec<Report>,
    marks: Option<GpuMarks>,
}

struct Window {
    label: String,
    intervals_ms: Vec<f64>,
    cpu_ms: Vec<f64>,
    producer_render_us: Vec<f64>,
    producer_stage_us: Vec<f64>,
    stages_ms: BTreeMap<&'static str, Vec<f64>>,
    counts: BTreeMap<&'static str, [usize; 2]>,
    last_start: Option<f64>,
    frame_start: Option<f64>,
    hidden: bool,
    hidden_epoch: u64,
    gpu_frames: u32,
    gpu_open: bool,
    refreshes: Option<Refreshes>,
    refreshes_60hz: Option<Refreshes>,
    inputs: InputDelays,
}

struct Closing {
    window: Window,
    readback: Option<(wgpu::Buffer, Arc<AtomicBool>)>,
}

struct Report {
    label: String,
    frames: usize,
    interval_ms: Summary,
    refreshes: Option<Refreshes>,
    refreshes_60hz: Option<Refreshes>,
    input_to_visible_ms: Option<Summary>,
    inputs_unshown: usize,
    cpu_ms: Summary,
    gpu_ms: Option<Summary>,
    producer_render_us: Option<Summary>,
    producer_stage_us: Option<Summary>,
    stages_ms: BTreeMap<&'static str, Summary>,
    counts: BTreeMap<&'static str, [usize; 2]>,
    memory_bytes: usize,
    hidden: bool,
}

fn summary_json(summary: &Summary) -> Value {
    json!({ "p50": round(summary.p50), "p95": round(summary.p95), "p99": round(summary.p99),
        "max": round(summary.max) })
}

fn refreshes_json(refreshes: Refreshes) -> Value {
    json!({
        "period_ms": round(refreshes.period_ms),
        "offered": refreshes.offered,
        "missed": refreshes.missed,
        "missed_share": refreshes.missed_share(),
    })
}

fn summary_line(summary: &Summary, name: &str) -> String {
    format!(
        "{name} p50={:.3} p95={:.3} p99={:.3} max={:.3}",
        summary.p50, summary.p95, summary.p99, summary.max
    )
}

fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

struct GpuMarks {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    period_ns: f32,
}

impl GpuMarks {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frame timing"),
            ty: wgpu::QueryType::Timestamp,
            count: GPU_FRAMES * 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timing resolve"),
            size: u64::from(GPU_FRAMES * 2) * 8,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        Some(Self {
            set,
            resolve,
            period_ns: queue.get_timestamp_period(),
        })
    }

    fn mark(&self, device: &wgpu::Device, queue: &wgpu::Queue, index: u32) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame timing mark"),
        });
        drop(encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("frame timing mark"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.set,
                beginning_of_pass_write_index: Some(index),
                end_of_pass_write_index: None,
            }),
        }));
        queue.submit([encoder.finish()]);
    }

    fn read(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frames: u32,
    ) -> (wgpu::Buffer, Arc<AtomicBool>) {
        let bytes = u64::from(frames * 2) * 8;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame timing readback"),
            size: bytes.max(8),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame timing readback"),
        });
        if frames > 0 {
            encoder.resolve_query_set(&self.set, 0..frames * 2, &self.resolve, 0);
            encoder.copy_buffer_to_buffer(&self.resolve, 0, &readback, 0, bytes);
        }
        queue.submit([encoder.finish()]);
        let done = Arc::new(AtomicBool::new(false));
        let flag = done.clone();
        readback.slice(..).map_async(wgpu::MapMode::Read, move |_| {
            flag.store(true, Ordering::Release)
        });
        (readback, done)
    }
}

impl FrameTiming {
    pub(crate) fn release_device(&mut self) {
        self.marks.take();
        if let Some(window) = &mut self.window {
            window.gpu_frames = 0;
            window.gpu_open = false;
        }
        if let Some(closing) = &mut self.closing {
            if let Some((buffer, _)) = closing.readback.take() {
                buffer.unmap();
            }
        }
    }
    pub(crate) fn start(&mut self, label: &str, gpu: Gpu<'_>) -> Result<(), String> {
        if self.window.is_some() || self.closing.is_some() {
            return Err(format!("timing start {label}: a window is still open"));
        }
        observe_visibility()?;
        if self.marks.is_none()
            && let Some((device, queue)) = gpu
        {
            self.marks = GpuMarks::new(device, queue);
        }
        self.window = Some(Window {
            label: label.to_string(),
            intervals_ms: Vec::new(),
            cpu_ms: Vec::new(),
            producer_render_us: Vec::new(),
            producer_stage_us: Vec::new(),
            stages_ms: BTreeMap::new(),
            counts: BTreeMap::new(),
            last_start: None,
            frame_start: None,
            hidden: page_hidden(),
            hidden_epoch: hidden_epoch(),
            gpu_frames: 0,
            gpu_open: false,
            refreshes: None,
            refreshes_60hz: None,
            inputs: InputDelays::default(),
        });
        INPUTS.set(Some(InputDelays::default()));
        Ok(())
    }

    pub(crate) fn frame_begin(&mut self, gpu: Gpu<'_>) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        let now = now_ms();
        if let Some(last) = window.last_start {
            window.intervals_ms.push(now - last);
        }
        window.last_start = Some(now);
        INPUTS.with_borrow_mut(|inputs| {
            if let Some(inputs) = inputs {
                inputs.frame(now);
            }
        });
        window.frame_start = Some(now);
        window.hidden |= page_hidden() || window.hidden_epoch != hidden_epoch();
        if let (Some(marks), Some((device, queue))) = (&self.marks, gpu)
            && window.gpu_frames < GPU_FRAMES
        {
            marks.mark(device, queue, window.gpu_frames * 2);
            window.gpu_open = true;
        }
    }

    pub(crate) fn frame_end(&mut self, gpu: Gpu<'_>) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        if let Some(start) = window.frame_start.take() {
            window.cpu_ms.push(now_ms() - start);
        }
        if window.gpu_open
            && let (Some(marks), Some((device, queue))) = (&self.marks, gpu)
        {
            marks.mark(device, queue, window.gpu_frames * 2 + 1);
            window.gpu_frames += 1;
        }
        window.gpu_open = false;
    }

    pub(crate) fn producer(&mut self, render_us: u64, stage_us: u64) {
        if let Some(window) = self.window.as_mut() {
            window.producer_render_us.push(render_us as f64);
            window.producer_stage_us.push(stage_us as f64);
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.window.is_some()
    }

    pub(crate) fn stages(&mut self, stages: impl IntoIterator<Item = (&'static str, f64)>) {
        if let Some(window) = self.window.as_mut() {
            for (name, ms) in stages {
                window.stages_ms.entry(name).or_default().push(ms);
            }
        }
    }

    pub(crate) fn counts(&mut self, counts: impl IntoIterator<Item = (&'static str, usize)>) {
        if let Some(window) = self.window.as_mut() {
            for (name, count) in counts {
                let range = window.counts.entry(name).or_insert([count, count]);
                range[0] = range[0].min(count);
                range[1] = range[1].max(count);
            }
        }
    }

    pub(crate) fn stop(&mut self, gpu: Gpu<'_>, period_ms: f64) -> Result<(), String> {
        let mut window = self
            .window
            .take()
            .ok_or_else(|| "timing stop: no window is open".to_string())?;
        window.hidden |= page_hidden() || window.hidden_epoch != hidden_epoch();
        window.refreshes = Refreshes::of(&window.intervals_ms, period_ms);
        window.refreshes_60hz = Refreshes::of(&window.intervals_ms, period_ms.max(1000.0 / 60.0));
        window.inputs = INPUTS.take().unwrap_or_default();
        let readback = match (&self.marks, gpu) {
            (Some(marks), Some((device, queue))) => {
                Some(marks.read(device, queue, window.gpu_frames))
            },
            _ => None,
        };
        self.closing = Some(Closing { window, readback });
        self.poll();
        Ok(())
    }

    pub(crate) fn poll(&mut self) -> bool {
        let Some(closing) = self.closing.take() else {
            return false;
        };
        let gpu_ms = match &closing.readback {
            Some((_, done)) if !done.load(Ordering::Acquire) => {
                self.closing = Some(closing);
                return true;
            },
            Some((buffer, _)) => {
                let period = self.marks.as_ref().map_or(1.0, |marks| marks.period_ns);
                let times = match buffer.slice(..).get_mapped_range() {
                    Ok(data) => data
                        .chunks_exact(16)
                        .take(closing.window.gpu_frames as usize)
                        .map(|pair| {
                            let begin =
                                u64::from_le_bytes(pair[..8].try_into().unwrap_or_default());
                            let end = u64::from_le_bytes(pair[8..].try_into().unwrap_or_default());
                            end.saturating_sub(begin) as f64 * f64::from(period) / 1.0e6
                        })
                        .collect::<Vec<f64>>(),
                    Err(_) => Vec::new(),
                };
                buffer.unmap();
                Summary::of(&times)
            },
            None => None,
        };
        let window = closing.window;
        self.reports.push(Report {
            label: window.label,
            frames: window.cpu_ms.len(),
            interval_ms: Summary::of(&window.intervals_ms).unwrap_or(Summary {
                p50: 0.0,
                p95: 0.0,
                p99: 0.0,
                max: 0.0,
            }),
            cpu_ms: Summary::of(&window.cpu_ms).unwrap_or(Summary {
                p50: 0.0,
                p95: 0.0,
                p99: 0.0,
                max: 0.0,
            }),
            refreshes: window.refreshes,
            refreshes_60hz: window.refreshes_60hz,
            input_to_visible_ms: Summary::of(window.inputs.shown_ms()),
            inputs_unshown: window.inputs.unshown(),
            gpu_ms,
            producer_render_us: Summary::of(&window.producer_render_us),
            producer_stage_us: Summary::of(&window.producer_stage_us),
            stages_ms: window
                .stages_ms
                .into_iter()
                .filter_map(|(name, values)| Summary::of(&values).map(|summary| (name, summary)))
                .collect(),
            counts: window.counts,
            memory_bytes: core::arch::wasm32::memory_size(0) * 65_536,
            hidden: window.hidden,
        });
        false
    }

    pub(crate) fn any_hidden(&self) -> bool {
        self.reports.iter().any(|report| report.hidden)
    }

    pub(crate) fn gpu_timed(&self) -> bool {
        self.marks.is_some()
    }

    pub(crate) fn receipt_lines(&self) -> Vec<String> {
        self.reports
            .iter()
            .map(|report| {
                let mut parts = vec![
                    format!("timing {} frames={}", report.label, report.frames),
                    summary_line(&report.interval_ms, "interval_ms"),
                    summary_line(&report.cpu_ms, "cpu_ms"),
                ];
                if let Some(refreshes) = report.refreshes {
                    parts.push(format!(
                        "refresh_ms={:.3} missed={}/{}",
                        refreshes.period_ms, refreshes.missed, refreshes.offered
                    ));
                }
                if let Some(delay) = report.input_to_visible_ms {
                    parts.push(summary_line(&delay, "input_to_visible_ms"));
                }
                match report.gpu_ms {
                    Some(gpu) => parts.push(summary_line(&gpu, "gpu_ms")),
                    None => parts.push("gpu_ms none".to_string()),
                }
                if let Some(render) = report.producer_render_us {
                    parts.push(summary_line(&render, "producer_render_us"));
                }
                if let Some(stage) = report.producer_stage_us {
                    parts.push(summary_line(&stage, "producer_stage_us"));
                }
                for (name, summary) in &report.stages_ms {
                    parts.push(summary_line(summary, name));
                }
                if report.hidden {
                    parts.push("HIDDEN".to_string());
                }
                parts.join(" ")
            })
            .collect()
    }

    pub(crate) fn json(&self) -> Value {
        Value::Array(
            self.reports
                .iter()
                .map(|report| {
                    json!({
                        "label": report.label,
                        "frames": report.frames,
                        "interval_ms": summary_json(&report.interval_ms),
                        "refreshes": report.refreshes.map(refreshes_json),
                        "refreshes_60hz": report.refreshes_60hz.map(refreshes_json),
                        "input_to_visible_ms": report.input_to_visible_ms.map(|s| summary_json(&s)),
                        "inputs_unshown": report.inputs_unshown,
                        "cpu_ms": summary_json(&report.cpu_ms),
                        "gpu_ms": report.gpu_ms.map(|gpu| summary_json(&gpu)),
                        "producer_render_us": report.producer_render_us.map(|s| summary_json(&s)),
                        "producer_stage_us": report.producer_stage_us.map(|s| summary_json(&s)),
                        "stages_ms": report.stages_ms.iter().map(|(name, s)| (*name, summary_json(s))).collect::<BTreeMap<_, _>>(),
                        "counts": report.counts.iter().map(|(name, [min,max])| (*name, json!({"min":min,"max":max}))).collect::<BTreeMap<_, _>>(),
                        "memory_bytes": report.memory_bytes,
                        "hidden": report.hidden,
                    })
                })
                .collect(),
        )
    }
}
