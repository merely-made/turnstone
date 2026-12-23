use super::*;

const LINGER_MS: f64 = 400.0;

const ROOT_ATTRIBUTES: [&str; 6] = [
    "class",
    "data-host-request",
    "data-labels",
    "data-panel",
    "data-reduced-motion",
    "data-territory",
];
const DOCUMENT_ATTRIBUTES: [&str; 3] = ["class", "data-theme", "style"];

#[derive(Default)]
pub(super) struct Rest {
    running: Cell<bool>,
    until: Cell<f64>,
}

impl Rest {
    fn step(&self, now: f64, busy: bool) -> bool {
        if busy || !self.running.get() {
            self.until.set(now + LINGER_MS);
        }
        let more = now < self.until.get();
        self.running.set(more);
        more
    }
}

pub(super) fn wants_frame(page: &TreePage) -> bool {
    if cfg!(any(feature = "product", feature = "remote", feature = "applets")) {
        return true;
    }
    let shared = &page.shared;
    let scenario = TREE.with(|tree| {
        tree.try_borrow()
            .map_or(true, |tree| tree.as_ref().is_some_and(|tree| tree.lane.is_some()))
    });
    let busy = scenario
        || shared.moving.get()
        || shared.dirty.get()
        || shared.timing.borrow().active()
        || page.physics.transition.is_some()
        || shared.canvas.borrow().has_stop_return();
    shared.rest.step(now_ms(), busy)
}

pub(crate) fn wake() {
    TREE.with(|tree| {
        if let Ok(tree) = tree.try_borrow()
            && let Some(tree) = tree.as_ref()
        {
            tree.window.request_redraw();
        }
    });
}

pub(super) struct Watch {
    observer: web_sys::MutationObserver,
    scheme: Option<web_sys::MediaQueryList>,
    callback: Closure<dyn FnMut()>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.observer.disconnect();
        if let Some(scheme) = &self.scheme {
            let _ = scheme.remove_event_listener_with_callback(
                "change",
                self.callback.as_ref().unchecked_ref(),
            );
        }
    }
}

pub(super) fn watch(root: &Element, window: WebWindow) -> Result<Watch, String> {
    let callback = Closure::<dyn FnMut()>::new(move || window.request_redraw());
    let observer = web_sys::MutationObserver::new(callback.as_ref().unchecked_ref())
        .map_err(|_| "could not watch the page")?;
    let observe = |target: &Element, names: &[&str]| {
        let filter = js_sys::Array::new();
        for name in names {
            filter.push(&(*name).into());
        }
        let options = web_sys::MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&filter);
        observer
            .observe_with_options(target, &options)
            .map_err(|_| "could not watch the page's attributes")
    };
    observe(root, &ROOT_ATTRIBUTES)?;
    if let Some(document) = root
        .owner_document()
        .and_then(|document| document.document_element())
    {
        observe(&document, &DOCUMENT_ATTRIBUTES)?;
    }
    let scheme = web_sys::window()
        .and_then(|window| window.match_media("(prefers-color-scheme: dark)").ok())
        .flatten();
    if let Some(scheme) = &scheme {
        let _ = scheme
            .add_event_listener_with_callback("change", callback.as_ref().unchecked_ref());
    }
    Ok(Watch {
        observer,
        scheme,
        callback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_graph_rests_and_a_request_wakes_it() {
        let rest = Rest::default();
        assert!(rest.step(0.0, false), "the first frame lingers");
        assert!(rest.step(399.0, false));
        assert!(!rest.step(400.0, false), "then it rests");
        assert!(rest.step(9000.0, false), "a frame asked for elsewhere wakes it");
        assert!(rest.step(9300.0, true));
        assert!(rest.step(9600.0, false), "motion extends the linger");
        assert!(!rest.step(9700.0, false));
    }
}
