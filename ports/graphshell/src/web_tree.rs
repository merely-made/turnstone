use std::cell::{Cell, RefCell};
use std::rc::Rc;

use cambium::{
    AnyView, DisclosureState, GenetCtx, GenetElement, Key, NamedKey, custom_leaf,
    disclosure_trigger, el, on_key, on_pointer, status_note, status_note_labelled,
};
use cambium_genet_web_host::{MountLifetime, WebCapture, WebWindow, mount_with_lifetime};
use cambium_rootstock::{
    AppCtx, CloseDisposition, Frame, HostFont, HostHooks, HostOptions, HostPointer, HostWindow,
    Init, ProducedTexture, ProducerContext, SourceAlpha, SourceEncoding, TextureProducer,
};
use cartography::canvas::Canvas;
use cartography::canvas::controls::CanvasCommand;
use graphshell::app::GraphshellApp;
use graphshell_host::mere_host::{
    FIXTURE_PERSONA_ADDRESS, FIXTURE_WEB_ADDRESS, SelectedPersonaRef,
};
use kernel::graph::Graph;
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use mandrake::{CaptureRecord, Lane, Product};
use muniment::MemoryBackend;
use netrender::{ColorLoad, NetrenderOptions};
use serde_json::json;
use taproot::ProbeSnapshot;
use taproot::Selector;
use wasm_bindgen::prelude::*;
use web_sys::{Element, Event, HtmlCanvasElement};

const SHELL_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.027,
    g: 0.047,
    b: 0.059,
    a: 1.0,
};
use super::web_graphs;
use super::web_scenario;
use super::web_timing::{FrameTiming, now_ms};

const CANVAS_KEY: u64 = 1;
const CANVAS_RASTER: u64 = 0x7472_6565;
const PAN_STEP: f32 = 42.0;
const ZOOM_STEP: f32 = 40.0;

fn focused_field_has_label(
    dom: &genet_scripted_dom::ScriptedDom,
    node: genet_scripted_dom::NodeId,
    label: &str,
) -> bool {
    dom.attribute(node, &Namespace::default(), &LocalName::from("aria-label")) == Some(label)
        && dom
            .attribute(
                node,
                &Namespace::default(),
                &LocalName::from("data-cambium-text-value"),
            )
            .is_some()
}
const TOOLS_WIDTH: u32 = 300;
const TOOLS_DOCK_MIN_WIDTH: u32 = TOOLS_WIDTH + 600;

const SHEET: &str = "\
    :root { font-family: IBM Plex Sans, sans-serif; font-size: 14px; color: var(--tabard-color-text, #dce3e8); background: var(--tabard-color-bg, #070c0f); } \
    main { display: flex; flex-direction: column; } \
    h1 { font-size: 16px; margin: 8px 12px 0; } \
    .tree-status { margin: 4px 12px 8px; } \
    .tree-controls { display:flex; gap:6px; padding:6px 12px; flex-wrap:wrap; } \
    .tree-controls button { background:var(--tabard-color-surface-2, #263640); color:var(--tabard-color-text, #dce3e8); padding:5px 10px; border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-controls .content-backdrop-toggle[aria-pressed=true] { background:var(--tabard-color-tertiary, #2d5a63); color:var(--tabard-color-on-tertiary, #dce3e8); border-color:var(--tabard-color-primary, #79a9be); } \
    .tree-controls button[disabled] { opacity:.45; } \
    .tree-grouping { max-height:180px; overflow-y:auto; padding:4px 12px; border-bottom:1px solid var(--tabard-color-border, #2c3b44); } \
    .tree-grouping h2 { font-size:14px; margin:2px 0; } \
    .tree-grouping p { font-size:12px; margin:3px 0; overflow-wrap:anywhere; } \
    .tree-grouping ul { margin:3px 0; padding-left:18px; } \
    .tree-grouping button { background:var(--tabard-color-surface-2, #263640); color:var(--tabard-color-text, #dce3e8); padding:4px 8px; margin:2px 4px; border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-grouped .tree-relations { max-height:110px; overflow-y:auto; padding:0 12px; overflow-wrap:anywhere; } \
    .tree-body { display:flex; flex-direction:row; flex:1 1 auto; min-height:0; position:relative; }     .tools-overlay { position:absolute; top:0; right:0; bottom:0; z-index:10; }     .tools-storage { margin:2px 0 6px; color:var(--tabard-color-text-dim, #9fb0bb); font-size:12px; } \
    .tree-graph { display:flex; flex-direction:column; flex:1 1 auto; min-width:0; position:relative; } \
    .forme-drop-cue { position:absolute; pointer-events:none; z-index:6; box-sizing:border-box; border:2px dashed currentColor; } \
    .forme-drop-stack { border:5px double currentColor; } \
    .forme-drop-label { display:block; width:230px; padding:4px 6px; color:var(--tabard-color-text, #dce3e8); background:var(--tabard-color-surface, #17232b); border:1px solid currentColor; font-size:12px; } \
    .tree-canvas { display: block; flex: 1 1 auto; min-height: 0; } \
    .tree-tools { flex:0 0 auto; width:279px; padding:4px 10px; background:var(--tabard-color-surface, #0d161b); border-left:1px solid var(--tabard-color-border, #2c3b44); overflow-y:auto; min-height:0; } \
    .tree-tools .disclosure-trigger { display:block; width:100%; text-align:left; font-size:14px; background:transparent; border:none; padding:2px 0 4px; margin:0; } \
    .tools-cards { margin:2px 0 4px; padding:0 0 0 16px; font-size:12px; color:var(--tabard-color-text, #dce3e8); } \
    .tools-cards li { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; line-height:18px; } \
    .tools-card-navigation { display:flex; align-items:center; gap:6px; font-size:12px; } \
    .tools-card-navigation button[aria-disabled=true] { opacity:.45; } \
    .tree-tools h2 { font-size:14px; margin:2px 0 4px; } \
    .tree-tools h3 { font-size:13px; margin:4px 0 2px; } \
    .tree-rules [data-cambium-text-value] { display:block; width:260px; min-height:26px; color:inherit; background:var(--tabard-color-surface-2, #263640); border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-rules pre, .tree-dynamics pre, .moot-opened-content { white-space:pre-wrap; overflow-wrap:anywhere; font-size:12px; } \
    .tree-coupling [data-cambium-text-value] { display:block; width:260px; min-height:26px; color:inherit; background:var(--tabard-color-surface-2, #263640); border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-query [data-cambium-text-value] { display:block; width:260px; min-height:26px; color:inherit; background:var(--tabard-color-surface-2, #263640); border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-inspection { overflow-wrap:anywhere; } \
    .tree-inspection p, .tree-inspection li { font-size:12px; } \
    .tree-tools .detail-section-title { font-weight:bold; margin:6px 0 4px; } \
    .tree-tools .detail-key { display:block; font-size:12px; color:var(--tabard-color-text-dim, #9fb0bb); } \
    .tree-tools .detail-value { display:block; margin:2px 0 8px; overflow-wrap:anywhere; } \
    .tools-section + .tools-section { margin-top:10px; border-top:1px solid var(--tabard-color-border, #2c3b44); padding-top:4px; } \
    .tools-switch button[aria-pressed=true] { background:var(--tabard-color-tertiary, #2d5a63); color:var(--tabard-color-on-tertiary, #dce3e8); border-color:var(--tabard-color-primary, #79a9be); } \
    .tools-active { margin:4px 0; color:var(--tabard-color-text, #f0dfb8); font-size:12px; } \
    .tree-tools label { display:block; margin:3px 0; } \
    .tree-tools .tools-caption { display:block; color:var(--tabard-color-text-dim, #9fb0bb); font-size:12px; } \
    .tree-tools button { background:var(--tabard-color-surface-2, #263640); color:var(--tabard-color-text, #dce3e8); padding:3px 10px; margin:2px 0 4px; border:1px solid var(--tabard-color-border-strong, #637581); } \
    img.action-symbol { width:1em;height:1em;vertical-align:middle;margin-right:.35em; } \
    .tools-overlays { display:flex; flex-wrap:wrap; margin:2px 0; } \
    .tools-overlays label { width:136px; margin:1px 0; } \
    .tools-overlays label.disabled { opacity:.45; } \
    .tools-note { margin:2px 0 4px; color:var(--tabard-color-text-dim, #c9b27c); font-size:12px; } \
    .tools-status { margin:4px 0; color:var(--tabard-color-text-dim, #9fb0bb); font-size:12px; } \
    .select-box { background:var(--tabard-color-surface-2, #263640); border:1px solid var(--tabard-color-border-strong, #637581); padding:2px 8px; } \
    .select-list { background:var(--tabard-color-surface-2, #17232b); border:1px solid var(--tabard-color-border-strong, #637581); z-index:20; width:262px; } \
    .select-option { padding:1px 8px; } \
    .select-option.highlighted { background:var(--tabard-color-surface-hover, #35505c); box-shadow:inset 3px 0 0 var(--tabard-color-primary, #79a9be); } \
    .tree-product { position:absolute;top:8px;left:12px;max-width:360px;max-height:90%;overflow-y:auto;z-index:5; } \
    .tree-product-workbench { position:static;flex:0 0 auto;max-width:none;max-height:140px;padding:4px 12px; } \
    .tree-product p { margin:4px 0; } \
    .tree-projection { position:absolute;top:8px;left:12px;right:310px;max-height:90%;overflow:auto;z-index:6;background:var(--tabard-color-surface, #17232b);padding:12px; } \
    .tree-practice { background:var(--tabard-color-surface, #1a211b);color:var(--tabard-color-text, #e4eadc); } \
    .practice-matrix-cell { background:#dbb86b44; border:1px solid #dbb86b; text-align:center; } \
    .practice-control { box-sizing:border-box; padding:8px; font-size:14px; } \
    .practice-button,.practice-card { background:var(--tabard-color-surface-2, #29352a);border:1px solid var(--tabard-color-border-strong, #627255); } \
    .practice-selected { background:var(--tabard-color-surface-hover, #3a4c30);border:2px solid var(--tabard-color-border-strong, #bdd59e); } \
    .practice-label,.practice-detail { display:block; } \
    .practice-heading { font-size:24px; } \
    .practice-detail { font-size:12px; } \
    .tree-detail { background:var(--tabard-color-surface-2, #17232b);border:1px solid var(--tabard-color-border, #637581);padding:12px; } \
    .tree-detail label { display:block;margin:8px 0; } \
    .tree-detail .detail-key { display:block; } \
    .tree-detail .detail-value { display:block;margin:2px 0 8px;overflow-wrap:anywhere; } \
    .tree-product [data-cambium-text-value] { display:block;width:280px;min-height:1.2em;height:26px;color:var(--tabard-color-text, #dce3e8);background:var(--tabard-color-surface-2, #263640);border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-projection [aria-label=\"Context recipes\"] { min-height:100px; } \
    .tree-tools [data-cambium-text-value], .tree-projection [data-cambium-text-value], .tree-command-menu [data-cambium-text-value] { display:block;box-sizing:border-box;width:100%;min-height:1.2em;height:26px;color:var(--tabard-color-text, #dce3e8);background:var(--tabard-color-surface-2, #263640);border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-product button { background:var(--tabard-color-surface-2, #263640);color:var(--tabard-color-text, #dce3e8);padding:5px 10px;border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-product .tablist { display:flex; flex-wrap:wrap; gap:4px; margin:4px 0; } \
    .tree-product .tab { cursor:pointer; background:var(--tabard-color-surface-2, #263640);color:var(--tabard-color-text, #dce3e8);padding:5px 10px;border:1px solid var(--tabard-color-border-strong, #637581); } \
    .tree-product .tab.selected { background:var(--tabard-color-tertiary, #2d5a63); color:var(--tabard-color-on-tertiary, #dce3e8); border-color:var(--tabard-color-primary, #79a9be); } \
    .tree-relations { margin:0 12px 6px; font-size:12px; } \
    .tree-relations h2 { font-size:13px; margin:0 0 2px; } \
    .tree-relations ul { margin:0; padding:0 0 0 16px; max-height:96px; overflow-y:auto; } \
    .tree-refusal { margin:4px 12px 8px; padding:8px; color:var(--tabard-color-text, #f3d2c6); background:var(--tabard-color-surface-2, #3a1f1a); border:1px solid var(--tabard-color-danger, #a4574a); } \
    .tree-relations ul, .history-changes { max-height:72px; } \
    .tree-history { margin:0 12px 6px; font-size:12px; } \
    .history-control { display:flex; flex-direction:row; align-items:center; gap:8px; } \
    .history-control button { background:var(--tabard-color-surface-2, #263640); color:var(--tabard-color-text, #dce3e8); padding:3px 10px; border:1px solid var(--tabard-color-border-strong, #637581); } \
    .history-control button[aria-disabled=true] { opacity:.45; } \
    .history-value { margin:4px 0 0; overflow-wrap:anywhere; } \
    .history-summary { margin:2px 0; color:var(--tabard-color-text, #f0dfb8); } \
    .history-changes { margin:0; padding:0 0 0 16px; overflow-y:auto; }";

fn tree_stylesheet(appearance: &str) -> String {
    #[cfg(feature = "product")]
    let workspace_sheet = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        cambium::GRAPH_CANVAS_SWATCH_CSS,
        cambium::TITLE_BAR_CSS,
        cambium::INSTRUMENT_CSS,
        cambium::SHELL_CSS,
        instrument::SHEET,
        personal::SHEET,
        cambium::WORKSPACE_CSS,
        stage::stylesheet()
    );
    #[cfg(not(feature = "product"))]
    let workspace_sheet = cambium::SHELL_CSS;
    #[cfg(feature = "applets")]
    let applet_sheet = applet::SHEET;
    #[cfg(not(feature = "applets"))]
    let applet_sheet = "";
    #[cfg(feature = "remote")]
    let reservoir_sheet = mere_view::MERE_VIEW_CSS;
    #[cfg(not(feature = "remote"))]
    let reservoir_sheet = "";
    format!(
        "{SHEET}\n{}\n{}\n{workspace_sheet}\n{applet_sheet}\n{reservoir_sheet}\n{}\n{}\n{appearance}",
        format!("{}\n{}", commands::SHEET, presenter::SHEET),
        forme_sheet(),
        cambium::BACKDROP_SCENE_CSS,
        cartography::canvas::InlineFaces::rule(cambium::FACE_CLASS)
    )
}

struct Shared {
    adapter_info: RefCell<Option<serde_json::Value>>,
    events: RefCell<Vec<String>>,
    #[cfg(feature = "product")]
    reading: RefCell<reading::Reading>,
    #[cfg(feature="product")]
    parts: RefCell<turnstone::document_parts::Views>,
    #[cfg(all(feature="remote",feature="product"))]
    contributions: RefCell<document_parts::coop::Panel>,
    #[cfg(feature = "moot-resources")]
    moot_resources: RefCell<graphshell::moot_resources::Host>,
    wheel_mode: Cell<cartography::canvas::gestures::WheelMode>,
    command_request: RefCell<Option<commands::Request>>,
    #[cfg(feature = "applets")]
    applet: RefCell<applet::Pane>,
    #[cfg(all(feature = "product", feature = "applets"))]
    block_adapters: block_adapters::Handle,
    appearance: crate::web_appearance::Handle,
    appearance_revision: Cell<u64>,

    canvas: RefCell<Canvas>,
    inline_faces: RefCell<std::sync::Arc<cartography::canvas::InlineFaces>>,
    dirty: Cell<bool>,
    map_display: controls::MapDisplay,
    moving: Cell<bool>,
    rest: rest::Rest,
    size: Cell<(u32, u32)>,
    physical_size: Cell<[u32; 2]>,
    gpu: RefCell<Option<(wgpu::Device, wgpu::Queue)>>,
    timing: RefCell<FrameTiming>,
    physics_config: cartography::canvas::ElapsedStepConfig,
    speed: crate::web_speed::SpeedOptions,
    pace: RefCell<speed::PaceWindow>,
    reached: RefCell<crate::web_speed::ReachedNote>,
    frame_budget: RefCell<crate::web_speed::FrameBudget>,
    period_worker: crate::web_period_worker::PeriodWorker,
    gpu_options: controls::GpuOptions,
    physics_device: RefCell<Option<PhysicsDevice>>,
    visibility: Option<RefCell<visibility::Visibility>>,
    release_watch: Cell<Option<(f32, f32)>>,
    release_step: Cell<Option<(f32, u32)>>,
    release_watch_world: Cell<Option<(f32, f32)>>,
    release_step_world: Cell<Option<f32>>,
    press_point: Cell<Option<(f32, f32)>>,
    release_log: RefCell<Vec<String>>,
    physics_log: RefCell<Vec<String>>,
    faces: Cell<Option<cartography::canvas::face_alignment::FaceAlignment>>,
    #[cfg(feature = "remote")]
    remote: Rc<RefCell<remote::TreeRemote>>,
    #[cfg(feature = "remote")]
    remote_shown: Cell<bool>,
    #[cfg(feature = "product")]
    selection_locked: Cell<bool>,
    plant: graphshell::canvas_reader::Plant,
    root: Element,
    gestures: RefCell<gestures::Gestures>,
}

impl Shared {
    fn selection_locked(&self) -> bool {
        #[cfg(feature = "product")]
        {
            return self.selection_locked.get();
        }
        #[cfg(not(feature = "product"))]
        {
            false
        }
    }

    fn remote_is_shown(&self) -> bool {
        #[cfg(feature = "remote")]
        {
            return self.remote_shown.get();
        }
        #[cfg(not(feature = "remote"))]
        {
            false
        }
    }

    fn reduced_motion(&self) -> bool {
        gestures::reduced_motion(&self.root)
    }

    fn pan(&self, dx: f32, dy: f32) {
        let mut canvas = self.canvas.borrow_mut();
        if self.reduced_motion() {
            cartography::canvas::gestures::pan_at_once(&mut *canvas, dx, dy);
        } else {
            CanvasCommand::Pan { dx, dy }.apply(&mut *canvas, self.size.get());
        }
        self.dirty.set(true);
    }

    fn with_gpu<R>(&self, f: impl FnOnce(Option<(&wgpu::Device, &wgpu::Queue)>) -> R) -> R {
        let gpu = self.gpu.borrow();
        f(gpu.as_ref().map(|(device, queue)| (device, queue)))
    }
}

struct CanvasProducer {
    shared: Rc<Shared>,
    generation: u64,
    scene: Option<cambium_rootstock::ProducedScene>,
    #[cfg(feature = "remote")]
    remote_visual: Option<producer_scene::RemoteVisual>,
    #[cfg(feature = "remote")]
    remote_semantic_revision: u64,
    #[cfg(feature = "remote")]
    remote_semantic_labels: Option<(u64, Vec<(u64, String)>)>,
    texture: Option<wgpu::Texture>,
}

fn attach_gpu(shared: &Shared, core: &genet_render_host::RenderCore) {
    if shared.gpu.borrow().is_some() {
        return;
    }
    #[cfg_attr(not(feature = "canvas-gpu"), allow(unused_variables))]
    let options = shared.gpu_options;
    #[cfg(feature = "canvas-gpu")]
    let physics = if options.enabled {
        let Ok(renderer) = cambium_rootstock::try_renderer(core) else {
            return;
        };
        Some(
            cartography::canvas::physics_device_for(&renderer.wgpu_device.core)
                .with_threshold(options.threshold)
                .with_max_stale_steps(options.max_stale_steps),
        )
    } else {
        None
    };
    *shared.gpu.borrow_mut() = Some((core.device().clone(), core.queue().clone()));
    #[cfg(feature = "canvas-gpu")]
    if let Some(device) = physics {
        shared
            .canvas
            .borrow_mut()
            .set_physics_device(Some(device.clone()));
        #[cfg(feature = "remote")]
        shared
            .remote
            .borrow_mut()
            .board
            .set_physics_device(Some(device.clone()));
        *shared.physics_device.borrow_mut() = Some(device);
    }
}

impl TextureProducer for CanvasProducer {
    fn render(&mut self, cx: &ProducerContext<'_>) -> Option<ProducedTexture> {
        attach_gpu(&self.shared, cx.core);
        let output = self.produce(cx.frame).ok()?;
        let [physical_width, physical_height] = cx.frame.physical_size;
        let raster_start = self.shared.timing.borrow().active().then(now_ms);
        let (texture, view) = cx.core.rasterize_scaled_for(
            CANVAS_RASTER,
            &output.scene,
            physical_width,
            physical_height,
            ColorLoad::Clear(SHELL_CLEAR),
            cx.frame.layout_scale,
        );
        if let Some(start) = raster_start {
            self.shared
                .timing
                .borrow_mut()
                .stages([("rasterize", now_ms() - start)]);
        }
        self.texture = Some(texture);
        Some(ProducedTexture {
            view,
            generation: output.source_revision,
            alpha: output.alpha,
            encoding: output.encoding,
        })
    }
    fn portable_scene(
        &mut self,
        frame: &cambium_rootstock::ProducerFrameInfo,
    ) -> Result<cambium_rootstock::ProducedScene, cambium_rootstock::PortableProducerError> {
        self.produce(frame)
    }
    fn portable_scene_update(
        &mut self,
        frame: &cambium_rootstock::ProducerFrameInfo,
        admitted_source: Option<(u64, u64)>,
    ) -> Result<cambium_rootstock::PortableSceneUpdate, cambium_rootstock::PortableProducerError>
    {
        use cambium_rootstock::{PortableProducerError, PortableSceneUpdate};
        match self.produce_update(frame)? {
            PortableSceneUpdate::Retain {
                source_identity,
                source_revision,
            } if admitted_source != Some((source_identity, source_revision)) => self
                .scene
                .clone()
                .map(PortableSceneUpdate::Produced)
                .ok_or(PortableProducerError::InvalidSource),
            update => Ok(update),
        }
    }
    fn suspend(&mut self) {
        self.shared.canvas.borrow_mut().reset_frame_time();
        self.texture = None;
        #[cfg(feature = "remote")]
        {
            self.remote_visual = None;
        }
        self.shared.gpu.borrow_mut().take();
        self.shared.physics_device.borrow_mut().take();
        #[cfg(feature = "canvas-gpu")]
        {
            self.shared.canvas.borrow_mut().set_physics_device(None);
        }
        #[cfg(all(feature = "canvas-gpu", feature = "remote"))]
        {
            self.shared
                .remote
                .borrow_mut()
                .board
                .set_physics_device(None);
        }
        self.shared.timing.borrow_mut().release_device();
    }

    fn semantics(&self) -> Option<cambium_rootstock::ProducerSemantics> {
        #[cfg(feature = "remote")]
        if self.shared.remote_is_shown() {
            let (width, height) = self.shared.size.get();
            return Some(remote::board_semantics(
                &self.shared.remote.borrow(),
                width,
                height,
            ));
        }
        Some(graphshell::canvas_reader::describe_canvas(
            &self.shared.canvas.borrow(),
            self.shared.plant,
        ))
    }

    #[cfg(feature = "remote")]
    fn semantic_revision(&self) -> Option<u64> {
        (self.shared.remote_is_shown()
            && self.remote_visual.is_some()
            && !self.shared.dirty.get()
            && self.remote_semantic_revision != u64::MAX)
            .then_some(self.remote_semantic_revision)
    }

    #[cfg(feature = "remote")]
    fn semantic_label_changes(&self, base: u64) -> Option<Vec<(u64, String)>> {
        let (previous, labels) = self.remote_semantic_labels.as_ref()?;
        (*previous == base).then(|| labels.clone())
    }

    #[cfg(feature = "remote")]
    fn semantic_geometry(&self) -> Option<cambium_rootstock::ProducerSemanticGeometry> {
        self.semantic_revision()?;
        self.remote_visual.as_ref()?.geometry
    }

    fn act(&mut self, key: u64, id: &str) -> bool {
        if self.shared.remote_is_shown() || self.shared.selection_locked() {
            return false;
        }
        let done = graphshell::canvas_reader::canvas_act(
            &mut self.shared.canvas.borrow_mut(),
            key,
            id,
            self.shared.plant,
        );
        if done {
            self.shared.dirty.set(true);
        }
        done
    }
}

pub(crate) struct TreePage {
    #[cfg(feature = "moot-resources")]
    moot_resources_seen: u64,
    commands: commands::State,
    #[cfg(feature = "content-backdrop")]
    content_backdrop: content_backdrop::Controls,
    presenter: Option<presenter::Pane>,
    #[cfg(feature = "product")]
    forme: Option<forme::Pane>,
    #[cfg(feature = "product")]
    forme_owner: forme::OwnerLifecycle,
    #[cfg(feature = "product")]
    forme_error: Option<String>,
    #[cfg(feature = "product")]
    inspected_link: Option<graphshell::link_inspection::LinkTarget>,
    #[cfg(feature = "product")]
    link_history_open: bool,
    #[cfg(feature = "product")]
    opened_link_layout: Option<scenograph::link::OpenedLinkLayout>,
    #[cfg(feature = "product")]
    opened_link_error: Option<String>,
    #[cfg(feature = "product")]
    inspected_statement: Option<String>,
    #[cfg(feature = "product")]
    inspected_link_member: Option<cambium::LinkMemberTarget>,
    #[cfg(feature = "product")]
    field_inspector: field_inspection::Pane,
    #[cfg(feature = "product")]
    presentation: presentation::Pane,
    #[cfg(feature = "product")]
    query_views: query_view::Pane,
    #[cfg(feature = "product")]
    backdrop: Rc<RefCell<backdrop::Pane>>,
    #[cfg(feature = "product")]
    blocks: blocks::Pane,
    #[cfg(feature = "product")]
    promoted_links: promoted_links::Pane,
    #[cfg(feature = "product")]
    dynamics_inspector: dynamics_inspection::Pane,
    #[cfg(feature = "product")]
    node_presentation: node_presentation::Pane,
    #[cfg(feature = "product")]
    comms: comms_pane::Pane,
    #[cfg(feature = "applets")]
    applet_seen: u64,
    #[cfg(feature = "applets")]
    applet_generation: u32,
    #[cfg(feature = "applets")]
    applet_query: cambium::TextInput,
    shared: Rc<Shared>,
    root: Element,
    projection_source: Option<String>,
    appearance_controls: appearance::Controls,
    source: String,
    nodes: usize,
    picked: Option<String>,
    #[cfg(feature = "product")]
    product: Option<product::SavedProduct>,
    #[cfg(feature = "product")]
    practice: Option<practice::Practice>,
    responsive_links: Option<graphshell::responsive_links::ResponsiveLinksFixture>,
    dataset: HostedDataset,
    grouping: Option<graphshell::host_dataset_view::GroupedHostDataset>,
    grouping_evidence: bool,
    grouping_error: Option<String>,
    history: Option<history::HostedHistory>,
    physics: physics::PhysicsPanel,
    physics_section: DisclosureState,
    #[cfg(feature = "remote")]
    session: remote::Session,
    #[cfg(feature = "remote")]
    sections: remote::Sections,
    #[cfg(feature = "remote")]
    draft: remote::DraftControls,
    #[cfg(feature = "remote")]
    remote_seen: u64,
    #[cfg(feature = "remote")]
    mere_view: mere_view::MereViewState,
    #[cfg(feature = "remote")]
    remote_link_seen: bool,
    viewer_tools: bool,
    viewer_controls_open: bool,
    #[cfg(feature = "product")]
    instrument: instrument::State,
    #[cfg(feature = "product")]
    bench: personal::Bench,
    #[cfg(feature = "product")]
    personal: personal::Surface,
    size: (u32, u32),
}

pub(crate) enum HostedDataset {
    None,
    Loaded(Vec<graphshell::host_dataset_view::ViewedRelation>),
    Refused(String),
}

impl HostedDataset {
    fn state(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Loaded(_) => "loaded",
            Self::Refused(_) => "refused",
        }
    }
}

fn hosted_dataset(page: &TreePage) -> Option<Child> {
    match &page.dataset {
        HostedDataset::None => None,
        HostedDataset::Refused(error) => Some(Box::new(
            el("p", error.clone())
                .attr("class", "tree-refusal")
                .attr("role", "alert")
                .attr("id", "gs-dataset-refusal"),
        )),
        HostedDataset::Loaded(relations) if relations.is_empty() => None,
        HostedDataset::Loaded(relations) => Some(Box::new(
            el(
                "section",
                (
                    el("h2", "Relations"),
                    el(
                        "ul",
                        relations
                            .iter()
                            .map(|relation| {
                                let mut children: Vec<Child> =
                                    vec![Box::new(el("span", relation.spoken()))];
                                if page.grouping_evidence {
                                    for witness in &relation.witnesses {
                                        children
                                            .push(Box::new(el("p", grouping::evidence(witness))));
                                    }
                                }
                                Box::new(el("li", children).attr("role", "listitem")) as Child
                            })
                            .collect::<Vec<_>>(),
                    )
                    .attr("role", "list"),
                ),
            )
            .attr("class", "tree-relations")
            .attr("role", "region")
            .attr("aria-label", "Relations"),
        )),
    }
}

impl TreePage {
    fn product_menu_open(&self) -> bool {
        #[cfg(feature = "product")]
        {
            return self
                .product
                .as_ref()
                .is_some_and(|product| product.menu_open());
        }
        #[cfg(not(feature = "product"))]
        {
            false
        }
    }

    fn resident_mere_shown(&self) -> bool {
        #[cfg(feature = "remote")]
        {
            return self.session == remote::Session::Remote
                && self.shared.remote.borrow().reservoir.is_some();
        }
        #[cfg(not(feature = "remote"))]
        {
            false
        }
    }

    fn status(&self) -> String {
        #[cfg(feature = "remote")]
        if self.session == remote::Session::Remote {
            let remote = self.shared.remote.borrow();
            #[cfg(feature = "remote")]
            if let Some(session) = &remote.reservoir {
                let model = session.model();
                let layout = model
                    .layouts
                    .iter()
                    .find(|(id, _)| id == &model.layout)
                    .map_or(model.layout.as_str(), |(_, label)| label.as_str());
                let focus = session.focus_key();
                let record = focus.as_ref().and_then(|key| session.records().get(key));
                let layout = if layout.is_empty() {
                    String::new()
                } else {
                    format!(" · {layout}")
                };
                return format!(
                    "Resident mere: {} · {} records · {}{} · record: {} · {}",
                    model.title,
                    model.graph.nodes.len(),
                    remote.status(),
                    layout,
                    record.map_or("none", |card| card.title.as_str()),
                    if session.primary().is_none() {
                        "no attachment"
                    } else if session.read_only() {
                        "read-only"
                    } else {
                        "writable"
                    },
                );
            }
            return format!(
                "{} · {} cards · {}",
                remote.label(),
                remote.card_count(),
                remote.status(),
            );
        }
        if let Some(pane) = &self.presenter {
            let (shown, total) = (
                pane.model.visible.len(),
                pane.model.envelope.dataset.occurrences.len(),
            );
            let shown = if shown == total {
                format!("{total} shown")
            } else {
                format!("{shown} of {total} shown")
            };
            return format!("{shown} · {} selected", pane.model.selected.len());
        }
        let selected = self.shared.canvas.borrow().selected_members().len();
        #[cfg(feature = "product")]
        let address = self
            .product
            .as_ref()
            .filter(|product| product.selected.is_some())
            .map(|product| product.address.as_str());
        #[cfg(not(feature = "product"))]
        let address: Option<&str> = None;
        format!(
            "{} documents · {} selected · {}",
            self.shared.canvas.borrow().graph().node_count(),
            selected,
            address.or(self.picked.as_deref()).unwrap_or("none")
        )
    }
}

type Child = Box<dyn AnyView<TreePage, (), GenetCtx, GenetElement>>;
type Logic = fn(&TreePage) -> Child;

fn map_view(page: &TreePage) -> Child {
    let canvas = custom_leaf::<TreePage, ()>(CANVAS_KEY, 1, 1)
        .attr("style", "display:block;width:100%;min-width:0;height:1px");
    let graph = cambium::request_focus(
        on_key(
            on_pointer(
                cambium::on_hover(
                    canvas
                        .attr("class", "tree-canvas")
                        .attr("role", "img")
                        .attr("tabindex", "0")
                        .attr("aria-label", "Graph"),
                    |page: &mut TreePage, event: cambium::HoverEvent| {
                        let (x, y) = if event.phase == cambium::HoverPhase::Leave {
                            (-10000., -10000.)
                        } else {
                            event.local
                        };
                        if page.resident_mere_shown() {
                            return;
                        }
                        page.shared.canvas.borrow_mut().cursor_moved(x, y);
                        page.shared.dirty.set(true);
                        event.defer_rebuild();
                    },
                ),
                |page: &mut TreePage, event: cambium::PointerEvent| page.pointer(event),
            ),
            |page: &mut TreePage, event: cambium::KeyEvent| {
                if !blocks_active(page) && commands::shortcut(page, &event) {
                    return;
                }
                #[cfg(feature = "product")]
                if field_inspection::cancel_pick(page, &event.key) {
                    event.prevent_default();
                    return;
                }
                #[cfg(feature = "product")]
                if page
                    .forme
                    .as_ref()
                    .is_some_and(|pane| pane.session.editing())
                    && forme::shortcut(page, &event)
                {
                    event.prevent_default();
                    return;
                }
                #[cfg(feature = "product")]
                if !event.mods.ctrl && !event.mods.meta && !event.mods.alt
                    && !blocks_active(page) && document_parts::key(page, &event.key)
                {
                    event.prevent_default();
                    event.stop_propagation();
                    return;
                }
                if keys(page, &event.key) {
                    event.prevent_default();
                }
            },
        ),
        page.commands.focus_graph,
    );
    #[cfg(feature = "product")]
    let field_controls = focus_card::field_controls(page);
    #[cfg(not(feature = "product"))]
    let field_controls: Option<Child> = None;
    let graph=el("div",(graph,field_controls))
        .attr("class","tree-map-canvas")
        .attr("style","position:relative;display:flex;flex-direction:column;flex:1 1 auto;min-width:0;min-height:0;");
    Box::new(graph)
}

fn view(page: &TreePage) -> Child {
    #[cfg(feature = "remote-cards-receipt")]
    if let Some(view) = shared_scales::view(page) {
        return view;
    }
    #[cfg(feature = "product")]
    if let Some(proof) = blocks::woodshed_passage(page) {
        return proof;
    }
    if let Some(view) = responsive_links::view(page) {
        return view;
    }
    #[cfg(feature = "product")]
    if let Some(view) = practice::view(page) {
        return view;
    }
    #[cfg(feature = "applets")]
    if {
        let applet = page.shared.applet.borrow();
        applet.mount.is_some() && !applet.show_workspace
    } {
        return applet::view(page);
    }
    let (width, height) = page.size;
    let document_active = blocks_active(page);
    #[cfg(feature = "product")]
    let shared_workspace = stage::active(page);
    #[cfg(not(feature = "product"))]
    let shared_workspace = false;
    let docked = !shared_workspace && !document_active && tools_docked(page);
    let graph = map_view(page);
    if cfg!(feature = "page-controls") {
        return host_panel::graph_only(graph, page.size);
    }
    #[cfg(feature = "product")]
    let workbench = if page.forme.as_ref().and_then(|pane| detach::read_size(&pane.stage)).is_some() {
        None
    } else {
        forme_workbench(page)
    };
    #[cfg(not(feature = "product"))]
    let workbench = forme_workbench(page);
    let showing_workbench = workbench.is_some();
    let inline_product_controls = showing_workbench || !instrument_class(page).is_empty();
    #[cfg(feature = "product")]
    let (graph_controls, document_controls) = (
        instrument::graph_controls(page),
        instrument::document_controls(page),
    );
    #[cfg(not(feature = "product"))]
    let (graph_controls, document_controls) = (true, true);
    #[cfg(feature = "product")]
    let scene_header = if document_active {
        blocks::toolbar(page)
    } else {
        None
    };
    #[cfg(not(feature = "product"))]
    let scene_header: Option<Child> = None;
    #[cfg(feature = "product")]
    let backdrop_workspace = blocks::workspace(page).or_else(|| backdrop::workspace(page));
    #[cfg(not(feature = "product"))]
    let backdrop_workspace: Option<Child> = None;
    #[cfg(feature = "product")]
    let app_header = instrument::app_header(page);
    #[cfg(not(feature = "product"))]
    let app_header: Option<Child> = None;
    #[cfg(feature = "product")]
    let drop_feedback = (!showing_workbench && !document_active)
        .then(|| forme::drop_feedback(page))
        .flatten();
    #[cfg(not(feature = "product"))]
    let drop_feedback: Option<Child> = None;
    #[cfg(feature = "product")]
    let panes_dismiss = instrument::dismiss(page);
    #[cfg(not(feature = "product"))]
    let panes_dismiss: Option<Child> = None;
    let body: Child = Box::new(
        on_key(
            el(
                "main",
                (
                    app_header.unwrap_or_else(|| {
                        Box::new(el(
                            "h1",
                            page.presenter
                                .as_ref()
                                .map_or("Graphshell, one tree", |p| p.options.caption.as_str())
                                .to_owned(),
                        ))
                    }),
                    (!document_active && {
                        #[cfg(feature = "product")]
                        {
                            page.product.is_none()
                        }
                        #[cfg(not(feature = "product"))]
                        {
                            true
                        }
                    })
                    .then(|| Box::new(status_note("tree-status", page.status())) as Child),
                    (!document_active).then(|| history::region(page)),
                    (!document_active)
                        .then(|| page.presenter.is_none().then(|| hosted_dataset(page)))
                        .flatten()
                        .flatten(),
                    (!document_active)
                        .then(|| page.presenter.is_none().then(|| grouping::controls(page)))
                        .flatten()
                        .flatten(),
                    (!document_active && {
                        #[cfg(feature = "product")]
                        {
                            page.product.is_none()
                        }
                        #[cfg(not(feature = "product"))]
                        {
                            true
                        }
                    })
                    .then(|| {
                        let mut controls: Vec<Child> = Vec::new();
                        if !page.viewer_controls_open {
                            controls.push(cambium::shell_control(
                                "Commands",
                                "Graph commands",
                                Default::default(),
                                |page: &mut TreePage, _| commands::open_keyboard(page),
                            ));
                            controls.push(cambium::shell_control(
                                "Inspect",
                                "Graph tools",
                                cambium::ShellControl {
                                    pressed: Some(page.tools_open()),
                                    ..Default::default()
                                },
                                |page: &mut TreePage, _| {
                                    page.set_tools(!page.tools_open());
                                    page.shared.dirty.set(true);
                                },
                            ));
                            controls.push(cambium::shell_control(
                                "Fit",
                                "Fit graph",
                                Default::default(),
                                |page: &mut TreePage, _| {
                                    CanvasCommand::FitVisible
                                        .apply(&mut *page.shared.canvas.borrow_mut(), page.size);
                                    page.shared.dirty.set(true);
                                },
                            ));
                        }
                        controls.push(cambium::shell_control(
                            "View controls",
                            "View controls",
                            cambium::ShellControl {
                                expanded: Some(page.viewer_controls_open),
                                ..Default::default()
                            },
                            |page: &mut TreePage, _| {
                                page.viewer_controls_open = !page.viewer_controls_open;
                                page.shared.dirty.set(true);
                            },
                        ));
                        Box::new(el("div", controls).attr("class", "viewer-toolbar")) as Child
                    }),
                    (!document_active
                        && graph_controls
                        && ({
                            #[cfg(feature = "product")]
                            {
                                page.product.is_some() || page.viewer_controls_open
                            }
                            #[cfg(not(feature = "product"))]
                            {
                                page.viewer_controls_open
                            }
                        }))
                    .then(|| {
                        if page.presenter.is_some() {
                            presenter::toolbar(page)
                        } else {
                            controls::toolbar(page)
                        }
                    }),
                    (!document_active
                        && document_controls
                        && ({
                            #[cfg(feature = "product")]
                            {
                                page.product.is_some() || page.viewer_controls_open
                            }
                            #[cfg(not(feature = "product"))]
                            {
                                page.viewer_controls_open
                            }
                        }))
                    .then(|| forme_toolbar(page)),
                    #[cfg(feature = "product")]
                    (!document_active && inline_product_controls && document_controls)
                        .then(|| product::controls(page)),
                    el(
                        "div",
                        (
                            activity_rail(page),
                            document_rail(page),
                            #[cfg(feature = "product")]
                            (!document_active && !inline_product_controls && document_controls)
                                .then(|| product::controls(page)),
                            #[cfg(feature = "product")]
                            (!document_active).then(|| product::projection_editor(page)),
                            #[cfg(feature = "product")]
                            (!document_active).then(|| product::menu(page)),
                            el(
                                "div",
                                (
                                    scene_header,
                                    {
                                        #[cfg(feature = "product")]
                                        let fallback =
                                            scope_navigation::overmap(page).or(backdrop_workspace);
                                        #[cfg(not(feature = "product"))]
                                        let fallback = backdrop_workspace;
                                        fallback.unwrap_or_else(|| {
                                            #[cfg(feature = "product")]
                                            if shared_workspace {
                                                return stage::view(page, graph, workbench);
                                            }
                                            workbench.unwrap_or(graph)
                                        })
                                    },
                                    drop_feedback,
                                ),
                            )
                            .attr("class", "tree-graph"),
                            presenter::panel(page),
                            if document_active || shared_workspace {
                                None
                            } else if docked {
                                Some(tools_region(page))
                            } else {
                                page.tools_open().then(|| {
                                    Box::new(
                                        el("div", tools_region(page))
                                            .attr("class", "tools-overlay"),
                                    ) as Child
                                })
                            },
                        ),
                    )
                    .attr(
                        "class",
                        if page.presenter.is_some()
                            && !presenter::docked(page)
                            && !host_panel::active(page)
                        {
                            "tree-body tree-presenter-stacked"
                        } else {
                            "tree-body"
                        },
                    ),
                    panes_dismiss,
                    #[cfg(feature = "product")]
                    stage::activity_menu(page),
                    #[cfg(feature = "product")]
                    reading::zoom::panel(page),
                    #[cfg(feature = "product")]
                    notebook::view(page),
                    commands::view(page),
                ),
            )
            .attr(
                "class",
                format!(
                    "{} {} {}",
                    if page.grouping.is_some() {
                        "tree-grouped"
                    } else {
                        ""
                    },
                    if presenter::browsing(page) {
                        "tree-presenter tree-browsing"
                    } else if page.presenter.is_some() {
                        "tree-presenter"
                    } else {
                        ""
                    },
                    instrument_class(page)
                ),
            )
            .attr(
                "style",
                format!("position:relative;width:{width}px;height:{height}px;"),
            ),
            |page: &mut TreePage, event| {
                #[cfg(feature = "product")]
                if stage::activity_key(page, &event.key)
                    || (matches!(event.key, Key::Named(NamedKey::Escape))
                        && (personal::cancel(page) || stage::cancel_activity(page)))
                {
                    event.prevent_default();
                    event.stop_propagation();
                    return;
                }
                #[cfg(feature = "product")]
                if (page.instrument.panes_open
                    || page.instrument.navigation.open
                    || page.instrument.binding_open)
                    && matches!(event.key, cambium::Key::Named(cambium::NamedKey::Escape))
                {
                    page.instrument.panes_open = false;
                    page.instrument.navigation.open = false;
                    page.instrument.binding_open = false;
                    page.shared.dirty.set(true);
                    event.prevent_default();
                    event.stop_propagation();
                    return;
                }
                if !blocks_active(page) {
                    commands::shortcut(page, &event);
                }
            },
        )
        .capture(true)
        .focusable(false),
    );
    body
}

fn instrument_class(page: &TreePage) -> &'static str {
    #[cfg(feature = "product")]
    if instrument::enabled(page) {
        return "instrument-workspace tree-instrument";
    }
    #[cfg(not(feature = "product"))]
    let _ = page;
    ""
}

fn blocks_active(page: &TreePage) -> bool {
    #[cfg(feature = "product")]
    return blocks::active(page);
    #[cfg(not(feature = "product"))]
    {
        let _ = page;
        false
    }
}

impl TreePage {
    fn tools_open(&self) -> bool {
        #[cfg(feature = "product")]
        if stage::active(self) {
            return self
                .forme
                .as_ref()
                .is_some_and(|pane| pane.stage.record.active(turnstone::panes::kind::INSPECTOR));
        }
        self.viewer_tools
    }

    fn set_tools(&mut self, open: bool) {
        #[cfg(feature = "product")]
        if stage::active(self) {
            if self.tools_open() != open {
                stage::toggle(self, turnstone::panes::kind::INSPECTOR);
            }
            return;
        }
        self.viewer_tools = open;
    }
}

fn tools_docked(page: &TreePage) -> bool {
    if !page.tools_open() {
        return false;
    }
    page.presenter.is_none() && page.size.0 >= TOOLS_DOCK_MIN_WIDTH
}

fn tools_region(page: &TreePage) -> Child {
    let mut children: Vec<Child> = Vec::new();
    #[cfg(not(feature = "product"))]
    {
        children.extend(appearance::view(page));
        #[cfg(feature = "moot-resources")]
        children.push(moot_resources::section(page));
        #[cfg(feature = "remote")]
        children.extend(reservoir::view(page));
        if !page.resident_mere_shown() {
            children.push(physics::section(page));
        }
        #[cfg(feature = "remote")]
        children.push(remote::section(page));
    }
    #[cfg(feature = "product")]
    {
        personal::inspection(page, &mut children);
    }
    Box::new(
        el("aside", children)
            .attr("class", "tree-tools workspace-controls")
            .attr("aria-label", "Graph tools"),
    )
}

impl TreePage {
    fn command(&mut self, command: &str) -> bool {
        #[cfg(feature = "product")]
        if personal::handles(command) {
            return self.invoke_control(command);
        }
        #[cfg(feature = "remote")]
        if remote::run_command(self, command) {
            self.shared
                .events
                .borrow_mut()
                .push(format!("command {command}"));
            return true;
        }
        if self.resident_mere_shown() {
            return false;
        }
        #[cfg(feature = "product")]
        if command == connection::SHOW_SELECTED {
            connection::show_selected(self);
            return true;
        }
        #[cfg(feature = "product")]
        if matches!(command, "forme:peek" | "forme:enter") {
            if !self.shared.selection_locked() && !self.shared.remote_is_shown() {
                focus_card::field_command(
                    self,
                    if command == "forme:peek" {
                        cambium::ScopeFieldCommand::Peek
                    } else {
                        cambium::ScopeFieldCommand::Enter
                    },
                );
            }
            return true;
        }
        if let Some(action) = controls::named_command(command) {
            if let CanvasCommand::Pan { dx, dy } = action {
                self.shared.pan(dx, dy);
                self.shared
                    .events
                    .borrow_mut()
                    .push(format!("command {command}"));
                return true;
            }
            action.apply(&mut *self.shared.canvas.borrow_mut(), self.size);
            crate::web_suggestions::after_command(action, &self.shared.canvas.borrow());
            self.shared
                .events
                .borrow_mut()
                .push(format!("command {command}"));
            self.shared.dirty.set(true);
            return true;
        }
        #[cfg(feature = "product")]
        let Some(product) = &mut self.product else {
            return false;
        };
        #[cfg(feature = "product")]
        let mut canvas = self.shared.canvas.borrow_mut();
        #[cfg(feature = "product")]
        match product.run_command(command, &mut canvas, &self.physics.layout_id, self.size) {
            Ok(()) => {
                self.shared
                    .events
                    .borrow_mut()
                    .push(format!("command {command}"));
                self.shared.dirty.set(true);
                true
            },
            Err(error) => {
                product.status = error;
                false
            },
        }
        #[cfg(not(feature = "product"))]
        {
            false
        }
    }
}

fn keys(page: &mut TreePage, key: &Key) -> bool {
    if page.resident_mere_shown() {
        return false;
    }
    if matches!(key, Key::Named(NamedKey::Escape)) {
        #[cfg(feature = "product")]
        if let Some(product) = &mut page.product {
            if product.menu_open() {
                product.close_menu();
                return true;
            }
        }
    }
    #[cfg(feature = "product")]
    if matches!(key, Key::Named(NamedKey::Enter))
        && page.shared.canvas.borrow().key_moving().is_none()
        && page.shared.canvas.borrow().focused_member().is_some()
    {
        scope_navigation::command(
            page,
            graphshell::scope_policy::ScopeCommand::To(
                graphshell::scope_policy::ScopeLevel::Document.into(),
            ),
        );
        return true;
    }
    use graphshell::canvas_reader::{MoveKey, key_move};
    if page.shared.selection_locked() {
        return match key {
            Key::Named(
                NamedKey::ArrowLeft
                | NamedKey::ArrowRight
                | NamedKey::ArrowUp
                | NamedKey::ArrowDown
                | NamedKey::Enter
                | NamedKey::Escape,
            ) => true,
            Key::Character(text) => text == "+" || text == "=" || text == "-",
            _ => false,
        };
    }
    let move_key = match key {
        Key::Named(NamedKey::ArrowLeft) => Some(MoveKey::Left),
        Key::Named(NamedKey::ArrowRight) => Some(MoveKey::Right),
        Key::Named(NamedKey::ArrowUp) => Some(MoveKey::Up),
        Key::Named(NamedKey::ArrowDown) => Some(MoveKey::Down),
        Key::Named(NamedKey::Enter) => Some(MoveKey::Drop),
        Key::Named(NamedKey::Escape) => Some(MoveKey::Back),
        _ => None,
    };
    if let Some(move_key) = move_key
        && key_move(&mut page.shared.canvas.borrow_mut(), move_key, PAN_STEP)
    {
        page.shared.dirty.set(true);
        return true;
    }
    #[cfg(feature = "product")]
    if let Some(product) = &mut page.product {
        match key {
            Key::Named(NamedKey::Enter) => {
                let mut canvas = page.shared.canvas.borrow_mut();
                let _ = product.run_command(
                    "node:edit",
                    &mut canvas,
                    &page.physics.layout_id,
                    page.size,
                );
                page.shared
                    .events
                    .borrow_mut()
                    .push("command node:edit".into());
                return true;
            },
            Key::Named(NamedKey::Escape) if product.detail_open => {
                product.detail_open = false;
                page.shared
                    .events
                    .borrow_mut()
                    .push("command close-detail".into());
                return true;
            },
            _ => {},
        }
    }
    let command = match key {
        Key::Named(NamedKey::ArrowLeft) => "pan-left",
        Key::Named(NamedKey::ArrowRight) => "pan-right",
        Key::Named(NamedKey::ArrowUp) => "pan-up",
        Key::Named(NamedKey::ArrowDown) => "pan-down",
        Key::Character(text) if text == "+" || text == "=" => "view:zoom_in",
        Key::Character(text) if text == "-" => "view:zoom_out",
        _ => return false,
    };
    page.command(command)
}

struct Tree {
    _rest: rest::Watch,
    shared: Rc<Shared>,
    window: WebWindow,
    lane: Option<Lane<TreeLane>>,
    appearance: cambium_genet_web_host::Mounted<TreePage, Logic, Child>,
    gestures: gestures::GestureOwner,
    root: Element,
    requested_presenter: Option<String>,
}

struct MountedTreeGuard(Option<cambium_genet_web_host::Mounted<TreePage, Logic, Child>>);
impl std::ops::Deref for MountedTreeGuard {
    type Target = cambium_genet_web_host::Mounted<TreePage, Logic, Child>;
    fn deref(&self) -> &Self::Target {
        self.0.as_ref().expect("startup owns host")
    }
}
impl Drop for MountedTreeGuard {
    #[inline(never)]
    fn drop(&mut self) {
        if let Some(mounted) = &self.0 {
            mounted.dispose();
        }
    }
}
fn remove_epoch_canvas(root: &Element, epoch: u64) {
    if let Ok(Some(canvas)) =
        root.query_selector(&format!("canvas[data-graphshell-canvas='{epoch}']"))
    {
        canvas.remove();
    }
}

thread_local! {
    static TREE: RefCell<Option<Tree>> = const { RefCell::new(None) };
    static TREE_EPOCH: Cell<u64> = const { Cell::new(0) };
    static TREE_PENDING: RefCell<Option<Element>> = const { RefCell::new(None) };
    static TREE_PENDING_CANVAS: RefCell<Option<(u64, HtmlCanvasElement)>> = const { RefCell::new(None) };
}

pub(crate) fn mounted() -> bool {
    TREE.with(|tree| tree.borrow().is_some())
}

#[wasm_bindgen]
pub fn dispose_tree(root: Element) {
    let pending = TREE_PENDING.with(|pending| {
        let matches = pending
            .borrow()
            .as_ref()
            .is_some_and(|owner| owner.is_same_node(Some(&root)));
        if matches {
            pending.borrow_mut().take();
        }
        matches
    });
    if pending {
        TREE_EPOCH.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
        TREE_PENDING_CANVAS.with(|canvas| {
            if let Some((epoch, canvas)) = canvas.borrow_mut().take() {
                remove_epoch_canvas(&root, epoch);
                canvas.remove();
            }
        });
    }
    TREE.with(|tree| {
        let matches = tree
            .borrow()
            .as_ref()
            .is_some_and(|tree| tree.root.is_same_node(Some(&root)));
        if matches {
            if let Some(tree) = tree.borrow_mut().take() {
                tree.appearance.dispose();
                tree.window.canvas().remove();
                match &tree.requested_presenter {
                    Some(value) => {
                        let _ = root.set_attribute("data-presenter", value);
                    },
                    None => {
                        let _ = root.remove_attribute("data-presenter");
                    },
                }
            }
        }
    });
    for attribute in [
        "data-ready",
        "data-context-generation",
        "data-presentation-sequence",
        "data-selected-render-backend",
        "data-compute-available",
    ] {
        let _ = root.remove_attribute(attribute);
    }
}

#[wasm_bindgen]
pub fn mount_tree(root: Element) -> Result<(), JsValue> {
    mount_selected(root, Project::default())
}

#[cfg(feature = "product")]
type Project = Option<turnstone::application::Application>;
#[cfg(not(feature = "product"))]
type Project = ();

fn mount_selected(root: Element, project: Project) -> Result<(), JsValue> {
    #[cfg(feature = "product")]
    if root.has_attribute("data-turnstone") != project.is_some() {
        return Err(JsValue::from_str(
            "Turnstone requires a prepared application",
        ));
    }
    if !root.is_connected() {
        return Err(JsValue::from_str("the mount root is not connected"));
    }
    if mounted() || TREE_PENDING.with(|pending| pending.borrow().is_some()) {
        return Err(JsValue::from_str(
            "Graphshell is already mounted on this page",
        ));
    }
    let owns_title = root.has_attribute("data-owns-title");
    let failure_root = root.clone();
    let epoch = TREE_EPOCH.with(|epoch| {
        let next = epoch.get().wrapping_add(1);
        epoch.set(next);
        next
    });
    TREE_PENDING.with(|pending| *pending.borrow_mut() = Some(root.clone()));
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(error) = boot(root.clone(), epoch, project).await {
            remove_epoch_canvas(&failure_root, epoch);
            if TREE_EPOCH.with(|current| current.get() != epoch) {
                return;
            }
            TREE_PENDING.with(|pending| pending.borrow_mut().take());
            TREE_PENDING_CANVAS.with(|pending| pending.borrow_mut().take());
            if !root.is_connected() {
                let _ = root.set_attribute("data-mount-state", "cancelled");
                return;
            }
            let _ = failure_root.set_attribute("data-mount-error", &error);
            web_sys::console::error_1(&error.clone().into());
            if let Some(document) = web_sys::window()
                .and_then(|window| window.document())
                .filter(|_| owns_title)
            {
                document.set_title(&format!("GRAPHSHELL TREE FAIL: {error}"));
            }
        }
    });
    Ok(())
}

#[inline(never)]
fn boot(
    root: Element,
    epoch: u64,
    project: Project,
) -> std::pin::Pin<Box<impl std::future::Future<Output = Result<(), String>>>> {
    Box::pin(boot_inner(root, epoch, project))
}

fn page_fonts() -> Vec<HostFont> {
    let face = |bytes: &[u8]| HostFont {
        family: None,
        bytes: bytes.to_vec(),
    };
    #[allow(unused_mut)]
    let mut fonts = vec![face(include_bytes!("../web/IBMPlexSans-Regular.ttf"))];
    #[cfg(feature = "product")]
    fonts.extend([
        face(include_bytes!("../web/IBMPlexMono-Regular.ttf")),
        face(include_bytes!("../web/Newsreader-Regular.ttf")),
    ]);
    fonts
}

async fn boot_inner(root: Element, epoch: u64, project: Project) -> Result<(), String> {
    #[cfg(not(feature = "product"))]
    let _ = project;
    if !root.is_connected() || TREE_EPOCH.with(|current| current.get() != epoch) {
        return Err("appearance boot cancelled".into());
    }
    let live_root = root.clone();
    let lifetime = MountLifetime::with_liveness(move || {
        live_root.is_connected() && TREE_EPOCH.with(|current| current.get() == epoch)
    });
    #[cfg(feature = "product")]
    owner_waypoint::configure(&root);
    let document = root.owner_document().ok_or("the root has no document")?;
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .map_err(|_| "could not create the canvas")?
        .dyn_into()
        .map_err(|_| "the canvas is not a canvas")?;
    canvas.set_id("gs-graphshell-canvas");
    canvas
        .set_attribute("data-graphshell-canvas", &epoch.to_string())
        .map_err(|_| "cannot identify owned canvas")?;
    canvas
        .set_attribute(
            "style",
            "display:block;width:100%;height:100%;touch-action:pan-x pan-y;",
        )
        .map_err(|_| "could not size the canvas")?;
    root.append_child(&canvas)
        .map_err(|_| "could not place the canvas")?;
    TREE_PENDING_CANVAS.with(|pending| *pending.borrow_mut() = Some((epoch, canvas.clone())));
    let width = canvas.client_width().max(1) as u32;
    let height = canvas.client_height().max(1) as u32;

    #[cfg(feature = "product")]
    let practice = practice::open(&root)?;
    let responsive_links = responsive_links::open(&root)?;
    let hosted = crate::web_dataset::supplied_history(&root);
    let presenter_options = presenter::requested(&root)?;
    if presenter_options.is_some() && hosted.is_none() {
        return Err("Inspector presenter requires a disclosed host dataset".into());
    }
    #[cfg(feature = "product")]
    let mut product = if hosted.is_some() {
        None
    } else {
        product::open(&root, project).await?
    };
    #[cfg(feature = "product")]
    let (bench, personal) = personal::load(product.as_mut()).await;
    #[cfg(feature = "product")]
    let blocks = blocks::load(product.as_ref(), root.has_attribute("data-n2-woodshed")).await;
    #[cfg(feature = "product")]
    let (mut forme, mut forme_error) = match &product {
        Some(p) => match forme::Pane::open(p).await {
            Ok(pane) => (Some(pane), None),
            Err(error) => (
                None,
                Some(format!(
                    "Workbench could not be restored · {error}. The saved record has been retained."
                )),
            ),
        },
        None => (None, None),
    };
    #[cfg(feature = "product")]
    let presentation = presentation::Pane::open(product.as_ref()).await;
    let mut dataset = HostedDataset::None;
    let mut grouping = None;
    let mut hosted_history = None;
    let mut placed = None;
    let (graph, source) = if let Some(hosted) = hosted {
        match hosted
            .and_then(|history| history::HostedHistory::open(history, grouping::requested(&root)?))
        {
            Ok((hosted, view, grouped)) => {
                hosted_history = Some(hosted);
                grouping = grouped;
                dataset = HostedDataset::Loaded(view.relations);
                placed = Some(view.positions);
                (
                    view.graph,
                    format!("host dataset, revision {}", view.revision),
                )
            },
            Err(error) => {
                dataset = HostedDataset::Refused(error);
                (Graph::new(), "host dataset refused".to_string())
            },
        }
    } else {
        #[cfg(feature = "product")]
        if let Some(product) = &product {
            placed = product.initial_fixture_positions();
            (product.graph(), "saved graph".to_string())
        } else {
            match web_graphs::requested() {
                Some((nodes, seed)) => (
                    web_graphs::generated(nodes, seed, web_graphs::links()),
                    format!("generated, seed {seed}"),
                ),
                None => (fixture_graph()?, "fixture".to_string()),
            }
        }
        #[cfg(not(feature = "product"))]
        match web_graphs::requested() {
            Some((nodes, seed)) => (
                web_graphs::generated(nodes, seed, web_graphs::links()),
                format!("generated, seed {seed}"),
            ),
            None => (fixture_graph()?, "fixture".to_string()),
        }
    };
    let nodes = graph.node_count();
    let presenter = match presenter_options {
        Some(options) => {
            let history = hosted_history
                .as_ref()
                .ok_or("Inspector source was refused")?;
            let envelope = history.envelope_at(history.index)?;
            let mut model = graphshell::host_presenter::HostPresenter::new(envelope);
            model.set_visible(
                graph
                    .nodes()
                    .filter_map(|(_, node)| {
                        Some((
                            node.url().strip_prefix("urn:host-dataset:")?.to_owned(),
                            node.id,
                        ))
                    })
                    .collect(),
            );
            Some(presenter::Pane {
                model,
                options,
                roster_open: false,
                evidence_open: false,
                folds_open: false,
                history_open: false,
                checkpoint_source_open: false,
                selection_open: false,
            })
        },
        None => None,
    };
    let requested_presenter = root.get_attribute("data-presenter");
    let speed_options = crate::web_speed::options()?;
    #[cfg(feature = "product")]
    let has_product = product.is_some();
    #[cfg(not(feature = "product"))]
    let has_product = false;
    let appearance = crate::web_appearance::mount_retained(
        root.clone(),
        has_product && root.has_attribute("data-appearance-application"),
    )?;
    let appearance_controls = appearance::Controls::new(&appearance.borrow());
    let initial_sheet = tree_stylesheet(&appearance.borrow().sheet());
    let appearance_revision = Cell::new(appearance.borrow().revision);
    let shared = Rc::new(Shared {
        adapter_info: RefCell::new(None),
        events: RefCell::new(Vec::new()),
        #[cfg(feature = "product")]
        reading: RefCell::new(reading::Reading::default()),
        #[cfg(feature="product")]
        parts: RefCell::default(),
        #[cfg(all(feature="remote",feature="product"))]
        contributions: RefCell::default(),
        #[cfg(feature = "moot-resources")]
        moot_resources: RefCell::new(graphshell::moot_resources::Host::default()),
        wheel_mode: Cell::new(gestures::requested_wheel(&root)?),
        command_request: RefCell::new(None),
        #[cfg(feature = "applets")]
        applet: RefCell::new(applet::Pane::default()),
        #[cfg(all(feature = "product", feature = "applets"))]
        block_adapters: Default::default(),
        appearance,
        appearance_revision,

        inline_faces: RefCell::new(std::sync::Arc::new(cartography::canvas::InlineFaces::new(
            cartography::canvas::TextFacePalette::new(Default::default(), &[]),
        ))),
        canvas: RefCell::new({
            let mut canvas = match &placed {
                Some(positions) => web_graphs::placed_canvas(graph, positions, width, height),
                None => web_graphs::prepared_canvas(graph, width, height),
            };
            #[cfg(feature = "remote-cards-receipt")]
            shared_scales::prepare(&root, &mut canvas, width, height);
            canvas.set_suggestion_settings(crate::web_suggestions::load());
            canvas
        }),
        dirty: Cell::new(true),
        map_display: controls::MapDisplay::load(has_product && presenter.is_none()),
        moving: Cell::new(false),
        rest: rest::Rest::default(),
        size: Cell::new((width, height)),
        physical_size: Cell::new([0, 0]),
        gpu: RefCell::new(None),
        timing: RefCell::new(FrameTiming::default()),
        physics_config: controls::physics_config()?,
        speed: speed_options,
        pace: RefCell::new(speed::PaceWindow::with_grain(
            speed_options.grain.as_micros() as i64,
        )),
        reached: RefCell::new(crate::web_speed::ReachedNote::default()),
        frame_budget: RefCell::new(crate::web_speed::frame_budget(speed_options)),
        period_worker: crate::web_period_worker::PeriodWorker::start(speed_options.period_source),
        gpu_options: controls::gpu_options()?,
        physics_device: RefCell::new(None),
        visibility: visibility::requested()?,
        release_watch: Cell::new(None),
        release_step: Cell::new(None),
        release_watch_world: Cell::new(None),
        release_step_world: Cell::new(None),
        press_point: Cell::new(None),
        release_log: RefCell::new(Vec::new()),
        physics_log: RefCell::new(Vec::new()),
        faces: Cell::new(None),
        #[cfg(feature = "remote")]
        remote: Rc::new(RefCell::new(remote::TreeRemote::new())),
        #[cfg(feature = "remote")]
        remote_shown: Cell::new(false),
        #[cfg(feature = "product")]
        selection_locked: Cell::new(false),
        plant: controls::reader_plant()?,
        root: root.clone(),
        gestures: RefCell::new(gestures::Gestures::default()),
    });
    #[cfg(feature = "product")]
    if let Some(product) = &mut product {
        product.restore_canvas_link_hides(&mut shared.canvas.borrow_mut());
    }

    shared
        .appearance
        .borrow()
        .apply_canvas(&mut shared.canvas.borrow_mut());
    *shared.inline_faces.borrow_mut() = std::sync::Arc::new(
        shared
            .appearance
            .borrow()
            .inline_faces(&shared.canvas.borrow()),
    );
    if shared.reduced_motion() {
        shared.canvas.borrow_mut().set_physics_paused(true);
    }
    #[cfg(feature = "product")]
    if let Some(pane) = &forme {
        if let Err(error) = pane.install(&mut shared.canvas.borrow_mut()) {
            forme_error = Some(format!("Workbench could not be projected · {error}"));
            forme = None;
        }
    }
    if let Some(slice) = controls::meaning_slice()? {
        shared.canvas.borrow_mut().set_meaning_slice(slice);
    }
    crate::web_speed::apply(
        &mut shared.canvas.borrow_mut(),
        shared.speed,
        &shared.frame_budget.borrow(),
    );
    visibility::install(&shared, &document, &lifetime)?;
    let choice = match root
        .get_attribute("data-render-backend")
        .as_deref()
        .unwrap_or("auto")
    {
        "auto" => cambium_rootstock::PresentationChoice::Auto,
        "webgpu" => cambium_rootstock::PresentationChoice::WebGpu,
        "webgl2" => cambium_rootstock::PresentationChoice::WebGl2,
        value => return Err(format!("invalid render_backend: {value}")),
    };
    if root.has_attribute("data-presentation-diagnostics") {
        canvas
            .set_attribute("data-presentation-diagnostics", "true")
            .map_err(|_| "cannot enable presentation diagnostics")?;
    }
    let options = HostOptions {
        presentation_choice: choice,
        wgpu_portable_scene: true,
        #[cfg(feature = "remote-cards-receipt")]
        force_full_dom_layout: root.has_attribute("data-force-full-layout"),
        title: "Graphshell, one tree".into(),
        vector_images: {
            let shared = shared.clone();
            Some(Rc::new(move |url: &str, scale: f32| {
                if let Some(symbol) = url
                    .strip_prefix("action-symbol:")
                    .and_then(pictograph::symbols::Symbol::named)
                {
                    let ink = shared.appearance.borrow().chrome_ink();
                    return Some(std::sync::Arc::new(pictograph::symbols::SymbolImage::new(
                        symbol, ink, scale,
                    ))
                        as std::sync::Arc<dyn cambium_rootstock::VectorImage>);
                }
                shared.inline_faces.borrow().resolve_image(url, scale)
            }))
        },
        netrender: Box::new(|| NetrenderOptions {
            tile_cache_size: Some(1024),
            enable_vello: true,
            optional_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }),
        ..Default::default()
    };
    let page_shared = shared.clone();
    let page_root = root.clone();
    #[cfg(feature = "product")]
    let workspace_brand = root.get_attribute("data-workspace-brand");
    let physics = physics::PhysicsPanel::new(&shared.canvas.borrow(), web_graphs::LAYOUT);
    let mounted = mount_with_lifetime(
        canvas.clone(),
        options,
        lifetime,
        move |_window, _commands, _wake| Init {
            state: TreePage {
                #[cfg(feature = "moot-resources")]
                moot_resources_seen: 0,
                commands: commands::State::default(),
                #[cfg(feature = "content-backdrop")]
                content_backdrop: content_backdrop::Controls::default(),
                presenter,
                #[cfg(feature = "product")]
                forme,
                #[cfg(feature = "product")]
                forme_owner: forme::OwnerLifecycle::default(),
                #[cfg(feature = "product")]
                forme_error,
                #[cfg(feature = "product")]
                #[cfg(feature = "product")]
                inspected_link: None,
                #[cfg(feature = "product")]
                link_history_open: false,
                #[cfg(feature = "product")]
                opened_link_layout: None,
                #[cfg(feature = "product")]
                opened_link_error: None,
                #[cfg(feature = "product")]
                inspected_statement: None,
                #[cfg(feature = "product")]
                inspected_link_member: None,
                #[cfg(feature = "product")]
                field_inspector: field_inspection::Pane::default(),
                #[cfg(feature = "product")]
                presentation,
                #[cfg(feature = "product")]
                query_views: query_view::Pane::default(),
                #[cfg(feature = "product")]
                backdrop: Rc::new(RefCell::new(backdrop::Pane::default())),
                #[cfg(feature = "product")]
                blocks,
                #[cfg(feature = "product")]
                promoted_links: promoted_links::Pane::default(),
                #[cfg(feature = "product")]
                dynamics_inspector: dynamics_inspection::Pane::default(),
                #[cfg(feature = "product")]
                node_presentation: node_presentation::Pane::default(),
                #[cfg(feature = "product")]
                comms: comms_pane::Pane::default(),
                #[cfg(feature = "applets")]
                applet_seen: 0,
                #[cfg(feature = "applets")]
                applet_generation: 0,
                #[cfg(feature = "applets")]
                applet_query: cambium::TextInput::new(""),
                shared: page_shared,
                root: page_root,
                projection_source: None,
                appearance_controls,
                source,
                nodes,
                picked: None,
                #[cfg(feature = "product")]
                product: product.map(|mut product| {
                    product.bind_queue_wake(_wake);
                    product
                }),
                #[cfg(feature = "product")]
                practice,
                responsive_links,
                dataset,
                grouping,
                grouping_evidence: false,
                grouping_error: None,
                history: hosted_history,
                physics,
                physics_section: DisclosureState::new("tools-physics", "Arrangement and physics")
                    .expanded(true),
                viewer_tools: false,
                viewer_controls_open: false,
                #[cfg(feature = "product")]
                bench,
                #[cfg(feature = "product")]
                personal,
                #[cfg(feature = "product")]
                instrument: instrument::State {
                    brand: workspace_brand,
                    ..Default::default()
                },
                #[cfg(feature = "remote")]
                session: remote::Session::Local,
                #[cfg(feature = "remote")]
                sections: remote::Sections::default(),
                #[cfg(feature = "remote")]
                draft: remote::DraftControls::default(),
                #[cfg(feature = "remote")]
                remote_seen: 0,
                #[cfg(feature = "remote")]
                mere_view: mere_view::MereViewState::default(),
                #[cfg(feature = "remote")]
                remote_link_seen: false,
                size: (width, height),
            },
            logic: view as Logic,
            sheet: initial_sheet,
            fonts: page_fonts(),
            images: Vec::new(),
        },
        hooks(shared.clone()),
    )
    .await?;
    let mut mounted = MountedTreeGuard(Some(mounted));
    if !root.is_connected() || TREE_EPOCH.with(|current| current.get() != epoch) {
        mounted.dispose();
        return Err("appearance boot cancelled".into());
    }
    let backend = mounted
        .host()
        .borrow()
        .s
        .presentation_driver
        .as_ref()
        .map(|driver| driver.backend());
    let selected = if backend == Some(cambium_rootstock::PresentationBackend::WebGl2) {
        "webgl2"
    } else {
        "webgpu"
    };
    root.set_attribute("data-selected-render-backend", selected)
        .map_err(|_| "cannot report backend")?;
    root.set_attribute(
        "data-compute-available",
        if selected == "webgpu" {
            "true"
        } else {
            "false"
        },
    )
    .map_err(|_| "cannot report compute")?;
    if selected == "webgl2"
        && web_sys::window()
            .and_then(|w| w.location().search().ok())
            .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
            .and_then(|params| params.get("gpu"))
            .as_deref()
            == Some("on")
    {
        mounted.dispose();
        return Err("GPU physics requires the WebGPU presentation backend".into());
    }
    let zoom_host = mounted.host().clone();
    let release_host = mounted.host().clone();
    let gesture_owner = gestures::install(
        &root,
        mounted.window().canvas().clone(),
        shared.clone(),
        gestures::HostHandle {
            ui_zoom: Rc::new(move || zoom_host.borrow().ui_zoom()),
            release: Box::new(move || release_host.borrow_mut().release()),
            window: mounted.window().clone(),
        },
    )?;
    let rest = rest::watch(&root, mounted.window().clone())?;
    root.set_attribute("data-presenter", "tree")
        .map_err(|_| "could not identify presenter")?;
    root.set_attribute("data-ready", "true")
        .map_err(|_| "could not mark the page ready")?;
    TREE.with(|tree| {
        *tree.borrow_mut() = Some(Tree {
            _rest: rest,
            shared,
            window: mounted.window().clone(),
            lane: None,
            root: root.clone(),
            appearance: mounted.0.take().expect("viewer takes mounted host"),
            gestures: gesture_owner,
            requested_presenter,
        })
    });
    if root.has_attribute("data-owns-title") {
        document.set_title(if root.has_attribute("data-turnstone") {
            "Turnstone"
        } else if root.tag_name().eq_ignore_ascii_case("graphshell-view") {
            "GRAPHSHELL H3 READY · Graphshell"
        } else {
            "Graphshell, one tree"
        });
    }
    TREE_PENDING.with(|pending| pending.borrow_mut().take());
    TREE_PENDING_CANVAS.with(|pending| pending.borrow_mut().take());
    Ok(())
}

fn fixture_graph() -> Result<Graph, String> {
    let persona = SelectedPersonaRef {
        persona: FIXTURE_PERSONA_ADDRESS.to_string(),
        profile: "profile:graphshell-tree".to_string(),
    };
    let app =
        GraphshellApp::fixture(MemoryBackend::new(), persona).map_err(|error| error.to_string())?;
    Ok(app.host.graph().clone())
}

#[cfg(feature = "product")]
fn poll_saved_product(ctx: &mut AppCtx<TreePage, Logic, Child>, shared: &Shared) {
    #[cfg(feature="remote")]
    document_parts::coop::poll(shared);
    if ctx
        .runner
        .state()
        .product
        .as_ref()
        .is_some_and(|product| product.ready())
    {
        ctx.runner.update(|page| {
            if let Some(product) = &mut page.product {
                let mut canvas = shared.canvas.borrow_mut();
                if product.poll(&mut canvas) {
                    page.nodes = canvas.graph().nodes().count();
                    page.picked = canvas.focused_url().map(str::to_owned);
                }
            }
        });
        shared.dirty.set(true);
    }
    let wanted = product::page_links::wanted(ctx.runner.state());
    if ctx
        .runner
        .state()
        .product
        .as_ref()
        .is_some_and(|product| product.page_links_need(&wanted))
    {
        ctx.runner.update(|page| {
            if let Some(product) = &mut page.product {
                product.read_page_links(wanted.clone());
            }
        });
    }
    {
        let page = ctx.runner.state();
        let locked = page
            .product
            .as_ref()
            .is_some_and(|product| product.selection_locked())
            || blocks::busy(page)
            || page.forme.as_ref().is_some_and(|forme| forme.saving)
            || page.presentation.busy();
        if shared.selection_locked.replace(locked) != locked
            || !shared.root.has_attribute("data-writer-busy")
        {
            let _ = shared
                .root
                .set_attribute("data-writer-busy", if locked { "true" } else { "false" });
        }
    }
    if ctx
        .runner
        .state()
        .product
        .as_ref()
        .is_some_and(|product| product.queue_ready() || product.goal_ready())
    {
        ctx.wake.wake();
    }
}

fn hooks(shared: Rc<Shared>) -> HostHooks<TreePage, Logic, Child> {
    let frame_shared = shared.clone();
    let after_shared = shared.clone();
    HostHooks {
        prepare_presentation: Box::new(|_, _| None),
        frame: Box::new(move |ctx| {
            if let Some(core) = ctx.render_core {
                attach_gpu(&frame_shared, core);
            }
            if ctx.runner.state().appearance_controls.changed() {
                ctx.runner.update(appearance::apply);
            }
            let incoming = ctx
                .runner
                .state()
                .root
                .get_attribute("data-projection-dataset");
            if incoming != ctx.runner.state().projection_source {
                ctx.runner.update(|page| {
                    page.projection_source = incoming.clone();
                    #[cfg(feature = "product")]
                    if let Some(json) = incoming {
                        let definition = page.root.get_attribute("data-projection-definition");
                        if let Some(product) = &mut page.product {
                            product.load_projection_input(&json, definition.as_deref());
                        }
                    }
                });
            }
            #[cfg(feature = "product")]
            if practice::needs_frame(ctx.runner.state()) {
                ctx.runner.update(|page| {
                    practice::advance(page, now_ms() as f64);
                });
            }
            #[cfg(feature = "moot-resources")]
            {
                let version = frame_shared.moot_resources.borrow().version;
                if version != ctx.runner.state().moot_resources_seen {
                    ctx.runner.update(|page| {
                        page.moot_resources_seen = version;
                        page.set_tools(true);
                    });
                }
            }
            if let Some(request) = frame_shared.command_request.borrow_mut().take() {
                if !matches!(&request, commands::Request::Context { .. }) {
                    ctx.runner.update(|page| page.commands.focus_graph = false);
                }
                ctx.runner.update(|page| commands::open(page, request));
            }
            if presenter::needs_capture(ctx.runner.state()) {
                ctx.runner.update(|page| {
                    page.capture_host_selection();
                });
            }
            host_panel::hold_flags(&frame_shared);
            if let Some(request) = host_panel::take(&frame_shared.root) {
                ctx.runner.update(|page| host_panel::apply(page, &request));
            }
            host_panel::publish(ctx.runner.state());
            #[cfg(feature = "applets")]
            {
                let (version, generation) = {
                    let pane = frame_shared.applet.borrow();
                    (pane.version, pane.generation())
                };
                if ctx.runner.state().applet_seen != version {
                    ctx.runner.update(|page| {
                        page.applet_seen = version;
                        if page.applet_generation != generation {
                            page.applet_generation = generation;
                            page.applet_query = cambium::TextInput::new("");
                        }
                    });
                }
            }
            {
                let mut appearance = frame_shared.appearance.borrow_mut();
                if let Err(message) = appearance.refresh(false) {
                    web_sys::console::error_1(&message.into());
                }
                if frame_shared.appearance_revision.get() != appearance.revision {
                    appearance.apply_canvas(&mut frame_shared.canvas.borrow_mut());
                    *frame_shared.inline_faces.borrow_mut() =
                        std::sync::Arc::new(appearance.inline_faces(&frame_shared.canvas.borrow()));
                    frame_shared.appearance_revision.set(appearance.revision);
                    *ctx.set_sheet = Some(tree_stylesheet(&appearance.sheet()));
                    frame_shared.dirty.set(true);
                }
            }
            #[cfg(feature = "product")]
            poll_saved_product(ctx, &frame_shared);
            #[cfg(feature = "product")]
            if forme::owner_ready(ctx.runner.state()) {
                ctx.runner.update(forme::poll_owner);
            }
            #[cfg(feature = "product")]
            coupling::poll(ctx);
            #[cfg(feature = "product")]
            if query_view::ready(ctx.runner.state()) {
                ctx.runner.update(query_view::poll);
            }
            #[cfg(feature = "product")]
            if promoted_links::ready(ctx.runner.state()) {
                ctx.runner.update(promoted_links::poll);
            }
            #[cfg(feature = "product")]
            field_inspection::reveal(ctx);
            #[cfg(feature = "product")]
            coupling::reveal(ctx);
            #[cfg(feature = "product")]
            if ctx.runner.state().forme.as_ref().is_some_and(|f| f.ready()) {
                ctx.runner.update(|page| {
                    forme::poll(page);
                });
            }
            #[cfg(feature = "product")]
            owner_waypoint::ready(ctx.runner.state());
            #[cfg(feature = "product")]
            if ctx.runner.state().presentation.ready()
                || ctx
                    .runner
                    .state()
                    .presentation
                    .owner_changed(ctx.runner.state().product.as_ref())
            {
                ctx.runner.update(presentation::poll);
            }
            #[cfg(feature = "product")]
            {
                if let Some(inputs) = presentation::refresh(ctx.runner.state()) {
                    ctx.runner.update(|page| presentation::update(page, inputs));
                }
                presentation::install(ctx.runner.state());
                if let Some(input) = node_presentation::refresh(ctx.runner.state()) {
                    ctx.runner
                        .update(|page| node_presentation::update(page, input));
                }
                node_presentation::install(ctx.runner.state());
                if let Some(report) = dynamics_inspection::refresh(ctx.runner.state()) {
                    ctx.runner
                        .update(|page| dynamics_inspection::update(page, report));
                }
            }
            #[cfg(feature = "remote-cards-receipt")]
            shared_scales::register(ctx);
            #[cfg(feature = "remote")]
            let (generation, linked) = {
                let remote = frame_shared.remote.borrow();
                (remote.generation, remote.live.is_some())
            };
            #[cfg(feature = "remote")]
            if ctx.runner.state().remote_seen != generation {
                ctx.runner.update(|page| {
                    page.remote_seen = generation;
                    #[cfg(feature = "remote-cards-receipt")]
                    remote::cards_receipt::show_fixture(page);
                    #[cfg(feature = "remote")]
                    reservoir::relayout(page);
                    if linked && !page.remote_link_seen {
                        page.remote_link_seen = true;
                        page.sections.remote.expanded = true;
                    }
                });
            }
            if ctx.runner.state().physics.transition.is_some()
                || frame_shared.canvas.borrow().has_stop_return()
            {
                ctx.runner.update(|page| page.advance_arrangement(now_ms()));
            }
            if ctx.runner.state().physics.speed_pending() {
                ctx.runner.update(TreePage::apply_speed);
            }
            let (note, changed) = frame_shared
                .reached
                .borrow_mut()
                .update(&frame_shared.canvas.borrow());
            if changed {
                ctx.runner.update(|page| page.physics.speed_note = note);
            }
            let size = (
                ctx.logical_size.0.round().max(1.0) as u32,
                ctx.logical_size.1.round().max(1.0) as u32,
            );
            if ctx.runner.state().size != size {
                ctx.runner.update(|page| page.size = size);
            }
            if !ctx.producers.contains(CANVAS_KEY) {
                let producer = CanvasProducer {
                    shared: frame_shared.clone(),
                    generation: 0,
                    scene: None,
                    #[cfg(feature = "remote")]
                    remote_visual: None,
                    #[cfg(feature = "remote")]
                    remote_semantic_revision: 0,
                    #[cfg(feature = "remote")]
                    remote_semantic_labels: None,
                    texture: None,
                };
                if let Err(error) = ctx.producers.register(CANVAS_KEY, producer, &[]) {
                    web_sys::console::error_1(
                        &format!("could not register the canvas producer: {error:?}").into(),
                    );
                }
            }
            #[cfg(feature = "product")]
            {
                if personal::needs_poll(ctx.runner.state()) {
                    ctx.runner.update(personal::poll);
                }
                if scope_navigation::needs_poll(ctx.runner.state()) {
                    ctx.runner.update(scope_navigation::poll);
                }
                if location::needs_poll(ctx.runner.state()) {
                    ctx.runner.update(location::poll);
                }
                stage::measure(ctx);
                personal::measure(ctx);
                #[cfg(feature = "product")]
                detach::measure(ctx);
                scope_navigation::refresh(ctx.runner.state());
                reading::prepare(ctx.runner.state());
                document_parts::sets::poll(ctx.runner.state());
                document_parts::media::poll(ctx);
                if reading::needs_progress_save(ctx.runner.state()) {
                    ctx.runner.update(reading::persist_progress);
                }
                if connection::is_stale(ctx.runner.state()) {
                    ctx.runner.update(connection::refresh);
                }
                focus_card::register(ctx);
                backdrop::register(ctx);
                blocks::register(ctx);
                frame_shared.reading.borrow_mut().register(ctx);
                if frame_shared.reading.borrow_mut().poll() {
                    ctx.runner.update(|_| {});
                }
                let requests = frame_shared.reading.borrow_mut().take_requests();
                for (source, address) in requests {
                    if let Ok(Some(mere_document_lanes::retained_clip::ClipRequest::Export(clip))) =
                        mere_document_lanes::retained_clip::request(&address)
                    {
                        #[cfg(feature = "product")]
                        let product = ctx.runner.state().product.as_ref();
                        #[cfg(feature = "product")]
                        let owner = product.and_then(|p| p.retained_scope());
                        #[cfg(feature = "product")]
                        let store = product.and_then(|p| p.retained_store());
                        #[cfg(not(feature = "product"))]
                        let (owner, store) = (None, None);
                        frame_shared
                            .reading
                            .borrow_mut()
                            .export_clip(source, clip, owner, store);
                        ctx.runner.update(|_| {});
                        continue;
                    }
                    let target =
                        frame_shared
                            .canvas
                            .borrow()
                            .graph()
                            .nodes()
                            .find_map(|(_, node)| {
                                (node.url() == address
                                    && (node.body.is_some()
                                        || matches!(
                                        mere_document_lanes::retained_clip::request(&address),
                                        Ok(Some(
                                            mere_document_lanes::retained_clip::ClipRequest::Read(
                                                _
                                            )
                                        ))
                                    )))
                                .then_some(node.id)
                            });
                    #[cfg(feature = "product")]
                    if target.is_none()
                        && (graphshell::smolweb::reads(&address)
                            || graphshell::signed_clip::reads(&address))
                    {
                        ctx.runner.update(|page| {
                            let from = forme::document(page, source);
                            location::read_smolweb(page, &address, Some(from));
                        });
                        continue;
                    }
                    if let Some(target) = target {
                        ctx.runner
                            .update(|page| focus_card::reference(page, source, target));
                    } else {
                        frame_shared.reading.borrow_mut().set_status(
                            source,
                            format!("That destination's content is not retained here: {address}"),
                        );
                        ctx.runner.update(|_| {});
                    }
                }
            }
            frame_shared.with_gpu(|gpu| frame_shared.timing.borrow_mut().frame_begin(gpu));
            rest::wants_frame(ctx.runner.state())
        }),
        after_dispatch: Box::new(|ctx| {
            #[cfg(feature = "product")]
            if forme::graph_change_ready(ctx.runner.state()) {
                ctx.runner.update(forme::after_graph_change);
            }
            #[cfg(feature = "product")]
            field_inspection::reveal(ctx);
            #[cfg(feature = "product")]
            coupling::reveal(ctx);
            #[cfg(feature = "product")]
            ctx.runner.state().shared.selection_locked.set(
                ctx.runner
                    .state()
                    .product
                    .as_ref()
                    .is_some_and(|product| product.selection_locked()),
            );
        }),
        after_frame: Box::new(move |ctx| {
            #[cfg(feature = "remote-cards-receipt")]
            {
                remote::cards_receipt::observe_frame(ctx);
                shared_scales::observe(ctx);
            }
            if ctx
                .runner
                .state()
                .root
                .has_attribute("data-presentation-diagnostics")
            {
                let _ = ctx.runner.state().root.set_attribute(
                    "data-physics-moving",
                    &after_shared.moving.get().to_string(),
                );
            }
            if let Some(stamp) = ctx.presentation {
                let _ = ctx.runner.state().root.set_attribute(
                    "data-context-generation",
                    &stamp.context_generation.0.to_string(),
                );
                let _ = ctx
                    .runner
                    .state()
                    .root
                    .set_attribute("data-presentation-sequence", &stamp.sequence.to_string());
            }
            #[cfg(feature = "remote")]
            {
                let remote = after_shared.remote.borrow();
                let root = &ctx.runner.state().root;
                let _ = root.set_attribute("data-remote-state", remote.status());
                if let Some(mounted) = remote.mounted() {
                    let _ = root.set_attribute(
                        "data-remote-generation",
                        &mounted.scene.tables.generation.to_string(),
                    );
                    let _ = root.set_attribute(
                        "data-remote-revision",
                        &mounted.scene.revision.0.to_string(),
                    );
                } else {
                    let _ = root.remove_attribute("data-remote-generation");
                    let _ = root.remove_attribute("data-remote-revision");
                }
            }
            if after_shared.adapter_info.borrow().is_none() {
                if let Some(info) = ctx.render_core.and_then(|core| {
                    cambium_rootstock::try_renderer(core)
                        .ok()
                        .map(|renderer| renderer.wgpu_device.core.adapter.get_info())
                }) {
                    *after_shared.adapter_info.borrow_mut() = Some(json!({
                        "name": info.name, "backend": format!("{:?}", info.backend),
                        "device_type": format!("{:?}", info.device_type),
                        "vendor": info.vendor, "device": info.device,
                        "driver": info.driver, "driver_info": info.driver_info,
                        "source": "shared host RenderCore adapter",
                    }));
                }
            }

            #[cfg(feature = "product")]
            let graph_here = !detach::graph_detached(ctx.runner.state());
            #[cfg(not(feature = "product"))]
            let graph_here = true;
            if graph_here {
                let (graph, overlays) = gestures::layout_rects(ctx);
                let mut gestures = after_shared.gestures.borrow_mut();
                gestures.graph_in_viewport = false;
                gestures.graph = graph;
                gestures.overlays = overlays;
            }
            lane::overlay_observation::publish(ctx, &after_shared);
            after_shared.with_gpu(|gpu| {
                let mut timing = after_shared.timing.borrow_mut();
                timing.frame_end(gpu);
                if let Some(profile) = &ctx.frame_profile {
                    timing.producer(profile.producers.render_us, profile.producers.stage_us);
                }
                timing.poll();
            });
            TREE.with(|tree| {
                if !cfg!(feature = "without-scenarios")
                    && let Some(tree) = tree.borrow_mut().as_mut()
                    && let Some(lane) = tree.lane.as_mut()
                {
                    lane.after_frame(ctx);
                }
            });
        }),
        after_wake: Box::new(move |_ctx| {
            #[cfg(feature = "product")]
            poll_saved_product(_ctx, &shared);
        }),
        close_request: Box::new(|_ctx, _request| CloseDisposition::KeepVisible),
        focused_text: Box::new(|runner| {
            #[cfg(feature = "product")]
            if let Some(slot) = personal::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = location::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = product::focused_command_text(runner) {
                return Some(slot);
            }
            if !cfg!(feature = "page-controls")
                && let Some(slot) = commands::focused_text(runner)
            {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = coupling::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = presentation::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = blocks::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = query_view::focused_text(runner) {
                return Some(slot);
            }
            #[cfg(feature = "product")]
            if let Some(slot) = promoted_links::focused_text(runner) {
                return Some(slot);
            }
            appearance::focused_text(runner)
        }),
        #[cfg(feature = "product")]
        key_intercept: Box::new(personal::shortcut),
        #[cfg(not(feature = "product"))]
        key_intercept: Box::new(|_runner, _press| false),
    }
}

pub(crate) fn run(text: &str) -> Result<(), String> {
    let shared = TREE
        .with(|tree| tree.borrow().as_ref().map(|tree| tree.shared.clone()))
        .ok_or("the tree has not booted")?;
    if cfg!(feature = "without-scenarios") {
        return Err("this viewer was built without scenarios".to_string());
    }
    let lane = Lane::new(
        TreeLane {
            shared,
            errors: Vec::new(),
            pointer: None,
            drop: None,
            drop_world: None,
            camera_mark: None,
        },
        Some(taproot::Scenario::parse(text).map_err(|e| e.to_string())?),
        None,
        None,
        Rc::new(Cell::new(0)),
    )
    .with_capture_backend(WebCapture);
    web_scenario::mark(&super::document()?, "running", None)?;
    TREE.with(|tree| {
        if let Some(tree) = tree.borrow_mut().as_mut() {
            tree.lane = Some(lane);
            tree.window.request_redraw();
        }
    });
    Ok(())
}

fn publish(ok: bool, text: &str, shared: &Shared, saved: Option<serde_json::Value>) {
    let result = if ok { "ok" } else { "fail" };
    let log: Vec<&str> = text.lines().skip(1).collect();
    let report = json!({
        "result": result,
        "log": log,
        "timings": shared.timing.borrow().json(),
        "canvas_logical_size": shared.size.get(),
        "canvas_physical_size": shared.physical_size.get(),
        "saved_graph": saved,
        "renderer_adapter": shared.adapter_info.borrow().clone(),
    });
    let outcome = super::document().and_then(|document| {
        if let Ok(element) = web_scenario::page_element(&document, "scenario-log") {
            element.set_text_content(Some(text));
        }
        web_scenario::mark(&document, result, Some(&report.to_string()))?;
        let event = Event::new("graphshell-scenario-complete")
            .map_err(|_| "could not create the completion event".to_string())?;
        document
            .dispatch_event(&event)
            .map_err(|_| "could not announce the completion".to_string())?;
        Ok(())
    });
    if let Err(error) = outcome {
        web_sys::console::error_1(&error.into());
    }
}

#[cfg(feature = "canvas-gpu")]
use cartography::canvas::PhysicsDevice;

#[cfg(not(feature = "canvas-gpu"))]
enum PhysicsDevice {}

#[cfg(not(feature = "canvas-gpu"))]
impl PhysicsDevice {
    fn answers(&self) -> u64 {
        match *self {}
    }

    fn threshold(&self) -> usize {
        match *self {}
    }
}

#[cfg(not(feature = "canvas-gpu"))]
#[derive(Clone, Copy, Debug, Default)]
struct RepulsionStats {
    device_steps: u64,
    cpu_steps: u64,
    submissions: u64,
    failures: u64,
    mismatched: u64,
    waiting: u64,
    stale: u64,
    last_age: u64,
}

#[cfg(not(feature = "canvas-gpu"))]
trait NoRepulsionLane {
    fn repulsion_stats(&self) -> Option<RepulsionStats>;
}

#[cfg(not(feature = "canvas-gpu"))]
impl NoRepulsionLane for cartography::canvas::Canvas {
    fn repulsion_stats(&self) -> Option<RepulsionStats> {
        None
    }
}

#[cfg(feature = "product")]
#[cfg(feature = "remote-cards-receipt")]
mod shared_scales;
#[cfg(feature = "product")]
mod admission;
mod appearance;
#[cfg(feature = "applets")]
mod applet;
#[cfg(feature = "product")]
mod backdrop;
#[cfg(all(feature = "product", feature = "applets"))]
mod block_adapters;
#[cfg(feature = "product")]
mod blocks;
mod commands;
#[cfg(feature = "product")]
mod comms_pane;
#[cfg(feature = "content-backdrop")]
mod content_backdrop;
mod controls;
#[cfg(feature = "product")]
mod personal;
#[cfg(feature = "product")]
mod notebook;
#[cfg(feature = "product")]
mod connection;
#[cfg(feature = "product")]
mod coupling;
#[cfg(any(feature = "product", feature = "content-backdrop"))]
mod download;
#[cfg(feature = "product")]
mod dynamics_inspection;
#[cfg(feature = "product")]
mod field_inspection;
#[cfg(feature = "product")]
mod focus_card;
#[cfg(feature = "product")]
mod forme;
mod gesture_steps;
mod gestures;
mod grouping;
mod history;
mod host_boundary;
mod host_panel;
#[cfg(feature = "product")]
mod inspection;
#[cfg(feature = "product")]
mod instrument;
mod lane;
#[cfg(feature = "product")]
mod link_inspection;
#[cfg(feature = "product")]
mod location;
#[cfg(feature = "moot-resources")]
mod moot_resources;
#[cfg(feature = "product")]
mod navigation;
#[cfg(feature = "product")]
mod node_presentation;
mod observe;
#[cfg(feature = "product")]
mod owner_waypoint;
mod physics;
#[cfg(feature = "product")]
mod practice;
#[cfg(feature = "product")]
mod presentation;
mod presenter;
mod producer_scene;
#[cfg(feature = "product")]
mod product;
#[cfg(feature = "product")]
mod promoted_links;
#[cfg(feature = "product")]
mod query_view;
#[cfg(feature = "product")]
mod reading;
#[cfg(feature="product")]
mod document_parts;
#[cfg(feature = "remote")]
mod remote;
#[cfg(feature = "remote")]
mod reservoir;
#[cfg(feature = "product")]
mod roster;
#[cfg(feature = "product")]
mod scope_navigation;
#[cfg(feature = "product")]
mod source_binding;
mod speed;
#[cfg(feature = "product")]
mod stage;
#[cfg(feature = "product")]
mod detach;
mod visibility;

#[cfg(feature = "remote")]
pub(crate) fn connect_remote(signal_url: String, invite: Option<String>) -> Result<(), String> {
    remote::connect(signal_url, invite)
}
use lane::TreeLane;

fn forme_toolbar(page: &TreePage) -> Child {
    #[cfg(feature = "product")]
    return forme::toolbar(page);
    #[cfg(not(feature = "product"))]
    {
        let _ = page;
        Box::new(el("span", ()))
    }
}
fn forme_workbench(page: &TreePage) -> Option<Child> {
    #[cfg(feature = "product")]
    return forme::workbench(page);
    #[cfg(not(feature = "product"))]
    {
        let _ = page;
        None
    }
}
fn forme_sheet() -> String {
    #[cfg(feature = "product")]
    return format!(
        "{}{}{}{}",
        cambium::FRISKET_CSS,
        forme::SHEET,
        blocks::SHEET,
        product::GOAL_SHEET
    );
    #[cfg(not(feature = "product"))]
    String::new()
}

#[cfg(feature = "product")]
mod ordinary_link_paths;
mod responsive_links;
mod rest;
pub(crate) use rest::wake;

mod rails;
use rails::{activity_rail, document_rail};
