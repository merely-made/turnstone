use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use js_sys::{Array, Uint8Array};
use cartography::canvas::{PhysicsTransport, UnavailableTransport};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Element, MessageEvent, Worker, WorkerOptions, WorkerType};

const DEFAULT_WORKER: bool = cfg!(feature = "physics-worker-default") || !INLINE_AVAILABLE;

const INLINE_AVAILABLE: bool = cfg!(feature = "physics-engine");

fn host() -> Option<Element> {
    web_sys::window()?
        .document()?
        .query_selector("[data-physics-worker]")
        .ok()
        .flatten()
}

fn requested(host: Option<&Element>) -> bool {
    let from_query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("physics"));
    match from_query
        .or_else(|| host.and_then(|host| host.get_attribute("data-physics")))
        .as_deref()
    {
        Some("worker") => true,
        Some("inline") if !INLINE_AVAILABLE => {
            web_sys::console::warn_1(
                &"?physics=inline is not available: this build links no physics engine, so its physics runs in the Worker".into(),
            );
            if let Some(host) = host {
                let _ = host.set_attribute("data-physics-inline-ignored", "no engine in this build");
            }
            true
        },
        Some("inline") => false,
        _ => DEFAULT_WORKER,
    }
}

pub(crate) fn transport() -> Option<Box<dyn PhysicsTransport>> {
    let host = host();
    let say = |backend: &str| {
        if let Some(host) = &host {
            let _ = host.set_attribute("data-physics-backend", backend);
        }
    };
    if !requested(host.as_ref()) {
        say("inline");
        return None;
    }
    let url = host
        .as_ref()
        .and_then(|host| host.get_attribute("data-physics-worker"));
    let refused = |reason: String| {
        web_sys::console::error_1(&format!("physics worker did not start: {reason}").into());
        if INLINE_AVAILABLE {
            say("inline");
            None
        } else {
            mark_unavailable(host.as_ref(), &reason);
            Some(Box::new(UnavailableTransport::default()) as Box<dyn PhysicsTransport>)
        }
    };
    match url.as_deref().map(|url| Link::start(url, host.clone())) {
        Some(Ok(link)) => {
            say("worker");
            Some(Box::new(link))
        },
        Some(Err(error)) => refused(format!("{error:?}")),
        None => refused("no data-physics-worker on the element".to_owned()),
    }
}

fn mark_unavailable(host: Option<&Element>, reason: &str) {
    if let Some(host) = host {
        let _ = host.set_attribute("data-physics-unavailable", reason);
        let _ = host.set_attribute("data-physics-backend", "unavailable");
    }
}

struct Link {
    worker: Worker,
    inbox: Rc<RefCell<VecDeque<Vec<u8>>>>,
    failed: Rc<RefCell<Option<UnavailableTransport>>>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut(JsValue)>,
}

impl Link {
    fn start(url: &str, host: Option<Element>) -> Result<Self, JsValue> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options(url, &options)?;
        let inbox = Rc::new(RefCell::new(VecDeque::new()));
        let failed: Rc<RefCell<Option<UnavailableTransport>>> = Rc::new(RefCell::new(None));
        let fail = {
            let failed = Rc::clone(&failed);
            let host = host.clone();
            move |reason: String| {
                web_sys::console::error_1(&format!("physics worker failed: {reason}").into());
                failed.borrow_mut().get_or_insert_with(UnavailableTransport::default);
                mark_unavailable(host.as_ref(), &reason);
            }
        };
        let sink = Rc::clone(&inbox);
        let answered = std::cell::Cell::new(false);
        let fail_on_message = fail.clone();
        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let data = event.data();
            if let Ok(bytes) = data.clone().dyn_into::<Uint8Array>() {
                sink.borrow_mut().push_back(bytes.to_vec());
            } else if let Some(reason) = data.as_string() {
                fail_on_message(reason);
            }
            if !answered.replace(true) {
                crate::web_tree::wake();
            }
        });
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        let on_error = Closure::<dyn FnMut(JsValue)>::new(move |event: JsValue| {
            let message = js_sys::Reflect::get(&event, &"message".into())
                .ok()
                .and_then(|message| message.as_string())
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| "the physics worker script did not load".to_owned());
            fail(message);
        });
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        Ok(Self {
            worker,
            inbox,
            failed,
            _on_message: on_message,
            _on_error: on_error,
        })
    }
}

impl PhysicsTransport for Link {
    fn send(&mut self, message: Vec<u8>) {
        if self.failed.borrow().is_some() {
            return;
        }
        let bytes = Uint8Array::from(message.as_slice());
        let transfer = Array::of1(&bytes.buffer());
        if let Err(error) = self.worker.post_message_with_transfer(&bytes, &transfer) {
            web_sys::console::error_2(&"physics worker post failed".into(), &error);
        }
    }

    fn receive(&mut self) -> Option<Vec<u8>> {
        if let Some(refusal) = self.failed.borrow_mut().as_mut() {
            return refusal.receive();
        }
        self.inbox.borrow_mut().pop_front()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}
