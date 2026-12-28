use super::*;

pub(super) fn active(page: &TreePage) -> bool {
    page.presenter.is_some() && page.root.get_attribute("data-panel").as_deref() == Some("host")
}

pub(super) fn graph_only(graph: Child, (width, height): (u32, u32)) -> Child {
    Box::new(
        el(
            "main",
            el("div", el("div", graph).attr("class", "tree-graph")).attr("class", "tree-body"),
        )
        .attr("class", "tree-presenter tree-browsing")
        .attr(
            "style",
            format!("position:relative;width:{width}px;height:{height}px;"),
        ),
    )
}

pub(super) fn hold_flags(shared: &Shared) {
    let root = &shared.root;
    let territory = root.get_attribute("data-territory").as_deref() != Some("off");
    let at_rest = root.get_attribute("data-labels").as_deref() == Some("rest");
    let mut canvas = shared.canvas.borrow_mut();
    if canvas.territory_field() != territory {
        canvas.set_territory_field(territory);
        shared.dirty.set(true);
    }
    if canvas.grammar_labels_at_rest() != at_rest {
        canvas.set_grammar_labels_at_rest(at_rest);
        shared.dirty.set(true);
    }
    if !canvas.has_node_font() {
        if let Some(font) = super::page_fonts().into_iter().next() {
            canvas.set_node_font(font.bytes);
            shared.dirty.set(true);
        }
    }
    let min_px = at_rest.then_some(12.0);
    if canvas.caption_min_px() != min_px {
        canvas.set_caption_min_px(min_px);
        shared.dirty.set(true);
    }
    if root.has_attribute("data-probe") {
        let _ = root.set_attribute("data-probe-out", &canvas.caption_report());
    }
}

fn published(page: &TreePage) -> Option<(String, String)> {
    let pane = page.presenter.as_ref()?;
    let selected = pane
        .model
        .selected
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    Some((selected, pane.model.inspected.clone().unwrap_or_default()))
}

pub(super) fn publish(page: &TreePage) {
    let Some((selected, inspected)) = published(page) else {
        return;
    };
    let root = &page.root;
    let layout = page.physics.layout_id.as_str();
    if root.get_attribute("data-layout").as_deref() != Some(layout) {
        let _ = root.set_attribute("data-layout", layout);
    }
    let paused = page.shared.canvas.borrow().physics_paused().to_string();
    if root.get_attribute("data-paused").as_deref() != Some(paused.as_str()) {
        let _ = root.set_attribute("data-paused", &paused);
    }
    if root.get_attribute("data-selected").as_deref() == Some(selected.as_str())
        && root.get_attribute("data-inspected").unwrap_or_default() == inspected
    {
        return;
    }
    let _ = root.set_attribute("data-selected", &selected);
    if inspected.is_empty() {
        let _ = root.remove_attribute("data-inspected");
    } else {
        let _ = root.set_attribute("data-inspected", &inspected);
    }
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    if let Ok(event) = web_sys::Event::new_with_event_init_dict("graphshell-selection", &init) {
        let _ = root.dispatch_event(&event);
    }
}

#[derive(Debug, PartialEq)]
enum Request {
    Select(Vec<String>),
    Inspect(String),
    Clear,
    Fit,
    FitSelection,
    MapFocus(bool),
    Zoom(f32),
    Layout(String),
    Restore,
    Pause(bool),
}

fn parse(text: &str) -> Result<Request, String> {
    let mut words = text.split_whitespace();
    let verb = words.next().unwrap_or_default();
    let ids: Vec<String> = words.map(str::to_owned).collect();
    match (verb, ids.len()) {
        ("select", _) => Ok(Request::Select(ids)),
        ("inspect", 1) => Ok(Request::Inspect(ids[0].clone())),
        ("clear", 0) => Ok(Request::Clear),
        ("fit", 0) => Ok(Request::Fit),
        ("fit-selection", 0) => Ok(Request::FitSelection),
        ("focus-neighbors", 0) => Ok(Request::MapFocus(true)),
        ("leave-focus", 0) => Ok(Request::MapFocus(false)),
        ("zoom-in", 0) => Ok(Request::Zoom(ZOOM_STEP)),
        ("zoom-out", 0) => Ok(Request::Zoom(-ZOOM_STEP)),
        ("layout", 1) => Ok(Request::Layout(ids[0].clone())),
        ("restore", 0) => Ok(Request::Restore),
        ("pause", 0) => Ok(Request::Pause(true)),
        ("play", 0) => Ok(Request::Pause(false)),
        _ => Err(format!("Unsupported host request: {text}")),
    }
}

pub(super) fn take(root: &Element) -> Option<String> {
    let request = root.get_attribute("data-host-request")?;
    let _ = root.remove_attribute("data-host-request");
    Some(request)
}

pub(super) fn apply(page: &mut TreePage, text: &str) {
    let _ = page.root.remove_attribute("data-host-request-error");
    let request = match parse(text) {
        Ok(request) => request,
        Err(error) => {
            let _ = page.root.set_attribute("data-host-request-error", &error);
            return;
        },
    };
    if let Request::Layout(id) = &request {
        if let Err(error) = page.arrange(id) {
            let _ = page.root.set_attribute("data-host-request-error", &error);
        }
        return;
    }
    let command = match request {
        Request::Fit => Some(CanvasCommand::FitVisible),
        Request::FitSelection => Some(CanvasCommand::FitSelection),
        Request::MapFocus(active) => {
            if page.shared.selection_locked() || page.shared.remote_is_shown() {
                return;
            }
            Some(CanvasCommand::SetMapFocus(active))
        }
        Request::Zoom(delta) => Some(CanvasCommand::Zoom { delta }),
        Request::Restore => Some(CanvasCommand::RestoreArrangement),
        Request::Pause(paused) => Some(CanvasCommand::SetPhysicsPaused(paused)),
        _ => None,
    };
    if let Some(command) = command {
        command.apply(&mut *page.shared.canvas.borrow_mut(), page.shared.size.get());
        page.shared.dirty.set(true);
        return;
    }
    let Some(pane) = &mut page.presenter else {
        return;
    };
    let outcome = match request {
        Request::Select(ids) => {
            pane.model.clear();
            ids.iter().try_for_each(|id| pane.model.toggle(id)).and_then(|()| {
                ids.first().map_or(Ok(()), |id| pane.model.inspect(id))
            })
        },
        Request::Inspect(id) => pane.model.inspect(&id),
        Request::Clear => {
            pane.model.clear();
            Ok(())
        },
        _ => Ok(()),
    };
    if let Err(error) = outcome {
        let _ = page.root.set_attribute("data-host-request-error", &error);
    }
    page.restore_host_selection();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_parse_strictly() {
        assert_eq!(
            parse("select mere genet"),
            Ok(Request::Select(vec!["mere".into(), "genet".into()]))
        );
        assert_eq!(parse("select"), Ok(Request::Select(Vec::new())));
        assert_eq!(parse("inspect mere"), Ok(Request::Inspect("mere".into())));
        assert_eq!(parse(" clear "), Ok(Request::Clear));
        assert_eq!(parse("fit"), Ok(Request::Fit));
        assert_eq!(parse("fit-selection"), Ok(Request::FitSelection));
        assert_eq!(parse("zoom-in"), Ok(Request::Zoom(ZOOM_STEP)));
        assert_eq!(parse("zoom-out"), Ok(Request::Zoom(-ZOOM_STEP)));
        assert_eq!(
            parse("layout grid.default"),
            Ok(Request::Layout("grid.default".into()))
        );
        assert_eq!(parse("restore"), Ok(Request::Restore));
        assert_eq!(parse("pause"), Ok(Request::Pause(true)));
        assert_eq!(parse("play"), Ok(Request::Pause(false)));
        assert!(parse("layout").is_err());
        assert!(parse("zoom-in 2").is_err());
        assert!(parse("inspect").is_err());
        assert!(parse("inspect a b").is_err());
        assert!(parse("fit now").is_err());
        assert!(parse("zoom 2").is_err());
    }
}
