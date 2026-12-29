use super::*;
use cambium::{ShellControl, shell_control};
use graphshell::forme_workspace;
use muniment::{Backend, IndexedDbBackend};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use turnstone::panes::{GraphId, PaneId, WorkspaceRecord, kind};
use uuid::Uuid;
use workbench::{
    DropTarget, FloatEvent, RelativeRect, TileEvent, TileId, TileTree, Workspace, WorkspaceEvent,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Viewport {
    width: u32,
    height: u32,
}

pub(super) struct Transfer {
    root: Element,
    token: Uuid,
    tile: TileId,
    slot: String,
    viewport: Option<Viewport>,
    logical: Cell<Option<(u32, u32)>>,
    presenter: RefCell<Option<Rc<cambium_genet_web_host::WebViewport<TreePage, Logic, Child>>>>,
    pending: Cell<bool>,
    epoch: Cell<Option<u64>>,
}

impl Transfer {
    fn call(&self, action: &str, payload: serde_json::Value) -> Option<serde_json::Value> {
        let callback = js_sys::Reflect::get(&self.root, &"turnstonePane".into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        let packet = json!({"action": action, "token": self.token, "payload": payload});
        let response = callback
            .call1(&self.root, &packet.to_string().into())
            .ok()?;
        serde_json::from_str(&response.as_string()?).ok()
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.call("stop", serde_json::Value::Null);
    }
}

#[wasm_bindgen]
pub fn wake_turnstone_pane() {
    let host = TREE.with(|tree| {
        let tree = tree.try_borrow().ok()?;
        let tree = tree.as_ref()?;
        tree.window.request_redraw();
        Some(tree.appearance.host().clone())
    });
    if let Some(host) = host
        && let Ok(mut host) = host.try_borrow_mut()
        && host.s.hidden
        && host
            .s
            .runner
            .as_ref()
            .and_then(|runner| current(runner.state()))
            .is_some()
    {
        host.prepare_frame();
    }
}

pub(super) fn button(page: &TreePage) -> Child {
    let Some(pane) = page.forme.as_ref().filter(|_| stage::active(page)) else {
        return Box::new(el("span", ()));
    };
    let label = if pane.stage.detached.is_some() {
        "Return pane"
    } else {
        "Detach pane"
    };
    let owner = pane.stage.owner;
    let tile = TileId(pane.stage.record.current.0);
    let token = pane.stage.detached.as_ref().map(|transfer| transfer.token);
    shell_control(
        label,
        label,
        ShellControl::default(),
        move |page: &mut TreePage, _| {
            page.instrument.panes_open = false;
            if let Some(pane) = &mut page.forme
                && pane.stage.owner == owner
                && pane.stage.detached.as_ref().map(|t| t.token) == token
            {
                if token.is_some() {
                    pane.stage.detached = None;
                } else if pane.stage.record.current.0 == tile.0 {
                    request(page, tile);
                }
            }
            page.shared.dirty.set(true);
        },
    )
}

pub(super) fn event(page: &mut TreePage, owner: GraphId, event: &mut WorkspaceEvent) -> bool {
    let Some(pane) = page.forme.as_ref().filter(|p| p.stage.owner == owner) else {
        return false;
    };
    if let WorkspaceEvent::Tile(TileEvent::Dragged {
        tile,
        to: DropTarget::Outside,
    }) = event
    {
        if pane.stage.detached.is_none() {
            request(page, *tile);
        }
        return true;
    }
    let Some(transfer) = pane
        .stage
        .detached
        .as_ref()
        .filter(|t| t.viewport.is_some())
    else {
        return false;
    };
    let WorkspaceEvent::Tile(action) = event else {
        return false;
    };
    if !matches!(
        action,
        TileEvent::Dragged {
            to: DropTarget::Stack { .. },
            ..
        } | TileEvent::DividerMoved { .. }
    ) {
        return false;
    }
    let Ok(frame) = pane.stage.record.layout.outer_workspace() else {
        return true;
    };
    map_path(frame.workspace.tiled(), transfer.tile, action).is_none()
}

fn map_path(mut tree: &TileTree, detached: TileId, action: &mut TileEvent) -> Option<()> {
    let path = match action {
        TileEvent::Dragged {
            to: DropTarget::Stack { stack, .. },
            ..
        } => stack,
        TileEvent::DividerMoved { split, .. } => split,
        _ => return None,
    };
    let mut source = Vec::new();
    let mut visible = path.0.iter();
    while let TileTree::Split { children, .. } = tree {
        let live: Vec<_> = children
            .iter()
            .enumerate()
            .filter(|(_, child)| child.tree.tiles().iter().any(|tile| tile.id != detached))
            .collect();
        let index = if live.len() == 1 {
            0
        } else if let Some(index) = visible.next() {
            *index
        } else {
            break;
        };
        let (original, child) = live.get(index)?;
        source.push(*original);
        tree = &child.tree;
    }
    if visible.next().is_some() {
        return None;
    }
    path.0 = source;
    match (action, tree) {
        (TileEvent::DividerMoved { fractions, .. }, TileTree::Split { children, .. })
            if fractions.len() == children.len() =>
        {
            Some(())
        },
        (
            TileEvent::Dragged {
                tile,
                to: DropTarget::Stack { index, .. },
            },
            TileTree::Stack(stack),
        ) => {
            let omitted = stack
                .tabs
                .iter()
                .filter(|tab| tab.id != *tile)
                .position(|tab| tab.id == detached);
            if omitted.is_some_and(|at| at <= *index) {
                *index = index.checked_add(1)?;
            }
            Some(())
        },
        _ => None,
    }
}

pub(super) fn request(page: &mut TreePage, tile: TileId) {
    let Some(product) = &page.product else { return };
    let Some(project) = &product.project else {
        return;
    };
    let Some(pane) = &mut page.forme else { return };
    let owner = pane.model().document.graph_id;
    if product.actual_session() != Some(owner) || pane.stage.detached.is_some() {
        return;
    }
    let Some((_, content, _)) = pane
        .stage
        .record
        .layout
        .iter_leaves()
        .find(|(id, _, _)| id.0 == tile.0)
    else {
        return;
    };
    let role = content.kind_id();
    if !project.available(role.as_str()) || !pane.stage.record.layout.showing(PaneId(tile.0)) {
        return;
    }
    let Some(slot) = pane.stage.key.clone() else {
        return;
    };
    let transfer = Transfer {
        root: page.root.clone(),
        token: Uuid::new_v4(),
        tile,
        slot,
        viewport: None,
        logical: Cell::new(None),
        presenter: RefCell::new(None),
        pending: Cell::new(true),
        epoch: Cell::new(None),
    };
    let accepted = transfer
        .call(
            "open",
            json!({
                "owner": owner,
                "tile": tile.0.to_string(),
                "role": role.as_str(),
                "title": content.display_label(),
            }),
        )
        .is_some_and(|response| response["accepted"] == true);
    if accepted {
        pane.stage.detached = Some(transfer);
        pane.stage.dirty = true;
    } else {
        floating(pane, tile);
    }
    page.shared.dirty.set(true);
}

pub(super) fn floating(pane: &mut forme::Pane, tile: TileId) {
    let event = WorkspaceEvent::Float(FloatEvent::Float {
        tile,
        rect: RelativeRect {
            x: 0.1,
            y: 0.1,
            width: 0.8,
            height: 0.8,
        },
    });
    match pane.stage.record.apply(event) {
        Ok(()) => pane.stage.dirty = true,
        Err(error) => pane.status = error,
    }
}

fn revision(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    session: Uuid,
    epoch: String,
    slot: String,
    revision: String,
    tile: String,
}

fn checkpoint(page: &TreePage, transfer: &Transfer) -> Option<Checkpoint> {
    let product = page.product.as_ref()?;
    let pane = page.forme.as_ref()?;
    let workspace = pane.session.committed();
    let id = product.actual_session()?;
    if workspace.document.graph_id != id
        || pane.stage.pending()
        || pane.saving
        || pane.session.busy()
        || pane.session.dirty()
        || pane.retry.is_some()
        || pane.previewing()
        || !pane.pending_read_commands.is_empty()
        || blocks::busy(page)
        || page.presentation.busy()
        || page.shared.reading.borrow().busy()
        || product.save_state == "error"
        || workspace.preferences.workspaces.get(&transfer.slot)?
            != &serde_json::to_value(&pane.stage.record).ok()?
    {
        return None;
    }
    Some(Checkpoint {
        session: id,
        epoch: product.committed_epoch()?.to_string(),
        revision: revision(pane.session.baseline()?),
        slot: transfer.slot.clone(),
        tile: transfer.tile.0.to_string(),
    })
}

pub(super) async fn reconcile(
    project: &turnstone::application::Application,
    profile: &str,
    saved: &str,
) -> Result<(), String> {
    let expected: Checkpoint = serde_json::from_str(saved).map_err(|_| "Invalid pane handoff")?;
    if expected.slot != project.workspace_key() {
        return Err("The detached pane belongs to another workspace".into());
    }
    let profile = graphshell::local_profile::LocalProfile::parse(profile)?;
    let backend = IndexedDbBackend::open("turnstone-local-v1", "muniment")
        .await
        .map_err(|error| error.to_string())?
        .read_only();
    let observed =
        GraphshellApp::observe_local(backend.clone(), &profile, js_sys::Date::now() as u64)
            .await
            .map_err(|error| error.to_string())?;
    if !observed.host.was_reopened()
        || observed.host.graph_session().id().0 != expected.session
        || observed.host.projection_epoch().0.to_string() != expected.epoch
    {
        return Err("The saved session has changed since detaching".into());
    }
    let bytes = backend
        .get(&forme_workspace::slot(expected.session))
        .await
        .map_err(|error| error.to_string())?
        .ok_or("The saved workspace is unavailable")?;
    if revision(&bytes) != expected.revision {
        return Err("A newer workspace needs reconciliation before taking over".into());
    }
    let session = forme_workspace::GraphshellFormeSession::from_bytes_with_limits(
        Some(&bytes),
        expected.session,
        observed.host.graph(),
        project.forme_limits(),
    )?;
    let saved = session
        .committed()
        .preferences
        .workspaces
        .get(&expected.slot)
        .ok_or("The saved application is unavailable")?;
    let record = WorkspaceRecord::restore(saved.clone(), GraphId::from_uuid(expected.session))?;
    let id = expected
        .tile
        .parse::<u64>()
        .map_err(|_| "Invalid pane identity")?;
    let Some((_, content, _)) = record
        .layout
        .iter_leaves()
        .find(|(pane, _, _)| pane.0 == id)
    else {
        return Err("The saved pane has been removed".into());
    };
    if !project.available(content.kind_id().as_str()) {
        return Err("The saved pane is unavailable in this application".into());
    }
    Ok(())
}

fn current(page: &TreePage) -> Option<&Transfer> {
    page.forme.as_ref()?.stage.detached.as_ref()
}

pub(super) fn reading(stage: &stage::Stage) -> bool {
    stage.detached.as_ref().is_some_and(|transfer| {
        stage.record.layout.pane_for_kind(kind::WORKBENCH) == Some(PaneId(transfer.tile.0))
    })
}

pub(super) fn read_size(stage: &stage::Stage) -> Option<(u32, u32)> {
    if !reading(stage) {
        return None;
    }
    stage.detached.as_ref()?.size()
}

impl Transfer {
    fn size(&self) -> Option<(u32, u32)> {
        let view = self.viewport?;
        Some(self.logical.get().unwrap_or((view.width, view.height)))
    }
}

pub(super) fn take_slot(stage: &stage::Stage, workspace: &mut Workspace) {
    if let Some(transfer) = stage
        .detached
        .as_ref()
        .filter(|transfer| transfer.viewport.is_some())
    {
        let _ = workspace.take_tile(transfer.tile);
    }
}

pub(super) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    let page = ctx.runner.state();
    let Some(pane) = &page.forme else { return };
    let Some(transfer) = &pane.stage.detached else {
        return;
    };
    let tile = transfer.tile;
    let transfer_owned = pane
        .stage
        .record
        .layout
        .iter_leaves()
        .any(|(p, _, _)| p.0 == tile.0);
    let status = if transfer_owned {
        let epoch = page
            .product
            .as_ref()
            .and_then(product::SavedProduct::committed_epoch);
        let pending = transfer.pending.get()
            || pane.stage.pending()
            || pane.saving
            || pane.session.dirty()
            || pane.retry.is_some()
            || transfer.epoch.replace(epoch) != epoch;
        let mut payload = json!({"viewport": transfer.viewport});
        if pending {
            payload["checkpoint"] = json!(checkpoint(page, transfer));
            if payload["checkpoint"].is_null() {
                payload["draft"] = json!({
                    "workspace": pane.stage.record,
                    "forme": pane.model(),
                });
            }
        }
        transfer.call("poll", payload)
    } else {
        None
    };
    let status = status.unwrap_or_default();
    let action = status["state"].as_str().unwrap_or("return");
    let viewport = serde_json::from_value::<Viewport>(status["viewport"].clone()).ok();
    transfer
        .pending
        .set(status["checkpoint"].as_bool().unwrap_or(false));
    if action == "opening" || (action == "active" && transfer.viewport == viewport) {
        return;
    }
    ctx.runner.update(|page| {
        let Some(pane) = &mut page.forme else { return };
        if action == "active"
            && let Some(viewport) = viewport
        {
            if let Some(transfer) = &mut pane.stage.detached {
                transfer.viewport = Some(viewport);
            }
        } else {
            pane.stage.detached = None;
            if transfer_owned && action == "fallback" {
                floating(pane, tile);
            }
        }
        page.shared.dirty.set(true);
    });
}

fn with_transfer<R>(token: &str, f: impl FnOnce(&Transfer) -> R) -> Result<R, JsValue> {
    TREE.with(|tree| {
        let tree = tree.try_borrow().ok()?;
        let host = tree.as_ref()?.appearance.host().try_borrow().ok()?;
        let transfer = current(host.s.runner.as_ref()?.state())?;
        (Uuid::parse_str(token).ok()? == transfer.token).then(|| f(transfer))
    })
    .ok_or_else(|| JsValue::from_str("This pane is no longer detached"))
}

#[wasm_bindgen]
pub async fn mount_turnstone_viewport(
    token: String,
    canvas: HtmlCanvasElement,
) -> Result<(), JsValue> {
    with_transfer(&token, |_| ())?;
    let mount = TREE
        .with(|tree| {
            let tree = tree.borrow();
            let tree = tree.as_ref()?;
            let mut hooks = super::hooks(tree.shared.clone());
            hooks.frame = Box::new(|ctx| {
                let size = (
                    ctx.logical_size.0.round().max(1.0) as u32,
                    ctx.logical_size.1.round().max(1.0) as u32,
                );
                if let Some(transfer) = current(ctx.runner.state())
                    && transfer.logical.replace(Some(size)) != Some(size)
                {
                    ctx.runner.update(|_| {});
                }
                true
            });
            hooks.after_wake = Box::new(|_| {});
            hooks.after_frame = Box::new(|ctx| {
                if graph_detached(ctx.runner.state()) {
                    let (graph, overlays) = gestures::layout_rects(ctx);
                    let mut state = ctx.runner.state().shared.gestures.borrow_mut();
                    state.graph_in_viewport = true;
                    state.graph = graph;
                    state.overlays = overlays;
                }
            });
            Some(
                tree.appearance
                    .viewport(canvas, "Turnstone".into(), view, hooks),
            )
        })
        .ok_or_else(|| JsValue::from_str("The application is closed"))?;
    let presenter = mount.await.map_err(|error| JsValue::from_str(&error))?;
    with_transfer(&token, |transfer| {
        transfer.presenter.replace(Some(Rc::new(presenter)));
    })
}

#[wasm_bindgen]
pub fn draw_turnstone_viewport(token: &str) -> Result<bool, JsValue> {
    let presenter = with_transfer(token, |transfer| transfer.presenter.borrow().clone())?;
    let presenter =
        presenter.ok_or_else(|| JsValue::from_str("The detached viewport is not ready"))?;
    presenter.draw().map_err(|error| JsValue::from_str(&error))
}

pub(super) fn graph_detached(page: &TreePage) -> bool {
    page.forme.as_ref().is_some_and(|pane| {
        pane.stage.detached.as_ref().is_some_and(|transfer| {
            transfer.viewport.is_some()
                && pane.stage.record.layout.pane_for_kind(kind::GRAPH)
                    == Some(PaneId(transfer.tile.0))
        })
    })
}

fn view(page: &TreePage) -> Child {
    let content = current(page)
        .and_then(|transfer| stage::detached_slot(page, transfer.tile, transfer.size()?));
    Box::new(el("section", content)
        .attr("class", "tree-instrument turnstone-workspace turnstone-detached-pane")
        .attr("role", "region")
        .attr("aria-label", "Detached pane")
        .attr("style", "display:flex;flex-direction:column;overflow:hidden;width:100%;height:100%;min-width:0;min-height:0;"))
}
