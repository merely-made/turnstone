//! SERVICE permissions live only in the open saved-query editor. They are
//! excluded from shared definitions and discarded on source or revision change.
use super::*;
use graphshell_host::service_query::Permissions;
use kernel::graph::Graph;
use mere::acquire::remote::{Request, Response};
use mere::dataset::{IndexedDataset, IndexedRead, View};
use mere::query::{Endpoint, Federated, FederatedStep};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

struct Wait {
    owner: Uuid,
    revision: u64,
    spec: QueryViewSpec,
    abort: web_sys::AbortController,
    result: Rc<RefCell<Option<Result<Federated, String>>>>,
}
impl Drop for Wait {
    fn drop(&mut self) {
        self.abort.abort();
    }
}

#[derive(Default)]
pub(super) struct Remote {
    permissions: Permissions,
    waiting: Option<Wait>,
    result: Option<QueryProjection>,
    status: String,
}

impl Remote {
    pub(super) fn active(&self) -> bool {
        self.waiting.is_some()
            || self.result.is_some()
            || self.permissions.entries().next().is_some()
    }
    pub(super) fn ready(&self) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|w| w.result.borrow().is_some())
    }
    fn clear(&mut self) {
        self.waiting = None;
        self.result = None;
        self.status.clear();
    }
    pub(super) fn projection(
        &self,
        owner: Uuid,
        graph: &Graph,
        spec: &QueryViewSpec,
    ) -> Result<QueryProjection, String> {
        self.result
            .as_ref()
            .filter(|p| p.owner == owner && p.is_current(graph) && &p.spec == spec)
            .cloned()
            .ok_or_else(|| "Open this saved query to review server permissions and run it.".into())
    }

    pub(super) fn poll(&mut self, graph: &Graph) {
        if !self.ready() {
            return;
        }
        let wait = self.waiting.take().unwrap();
        if graph.revision() != wait.revision {
            return;
        }
        let result = wait.result.borrow_mut().take().unwrap().and_then(|answer| {
            let projection = model::project_answer(
                graph,
                wait.owner,
                &wait.spec,
                answer.answer().map_err(String::from)?,
            )?;
            let failed = answer
                .calls()
                .iter()
                .filter_map(|c| {
                    c.failed
                        .as_ref()
                        .map(|why| format!("{}: {why}", c.endpoint))
                })
                .collect::<Vec<_>>();
            self.status = format!("Selected: {}.", projection.members.len());
            if !failed.is_empty() {
                self.status.push(' ');
                self.status.push_str(&failed.join("; "));
            }
            self.result = Some(projection);
            Ok(())
        });
        if let Err(reason) = result {
            self.status = reason;
        }
    }

    fn run(&mut self, owner: Uuid, graph: &Graph, spec: QueryViewSpec) -> Result<(), String> {
        self.clear();
        let data = IndexedRead::asserted(IndexedDataset::for_graph(graph), View::Live);
        let step =
            self.permissions
                .start(data, spec.query_text(), std::time::Duration::from_secs(30))?;
        let abort = web_sys::AbortController::new()
            .map_err(|_| "Cannot cancel requests in this browser")?;
        let result = Rc::new(RefCell::new(None));
        self.waiting = Some(Wait {
            owner,
            revision: graph.revision(),
            spec,
            abort: abort.clone(),
            result: result.clone(),
        });
        let grants = self.permissions.clone();
        self.status = "Waiting for the granted servers…".into();
        wasm_bindgen_futures::spawn_local(async move {
            *result.borrow_mut() = Some(send(grants, step, abort).await);
        });
        Ok(())
    }
}

fn change(
    page: &mut TreePage,
    owner: Uuid,
    action: impl FnOnce(&mut Permissions) -> Result<(), String>,
) {
    if page.query_views.source.is_none()
        || page.query_views.editor.lifecycle().owner() != Some(owner)
        || page.query_views.source != source(page)
    {
        return;
    }
    let remote = &mut page.query_views.remote;
    remote.clear();
    if let Err(reason) = action(&mut remote.permissions) {
        remote.status = reason;
    }
}

pub(super) fn controls(page: &TreePage, children: &mut Vec<Child>) {
    let pane = &page.query_views;
    let Some(owner) = pane.editor.lifecycle().owner() else {
        return;
    };
    let Some(graph) = page.product.as_ref().and_then(|p| p.source_graph().ok()) else {
        return;
    };
    let Ok(spec) = model::read_spec(graph, owner) else {
        return;
    };
    let Ok(services) = spec.services() else {
        return;
    };
    if services.is_empty() {
        return;
    }
    children.push(Box::new(el("h4", "Servers for the saved query")));
    children.push(Box::new(el(
        "p",
        "Only the saved query runs. Each server gets its part of the query. Sharing values is separate. Permissions expire when you switch queries or the graph changes.",
    )));
    let mut servers =
        std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
    for service in services {
        let vars: Vec<_> = service
            .values
            .into_iter()
            .map(|v| v.as_str().to_owned())
            .collect();
        match service.endpoint {
            Endpoint::Named(iri) => servers
                .entry(iri.as_str().to_owned())
                .or_default()
                .extend(vars),
            Endpoint::Variable(variable) => {
                children.push(Box::new(button(
                    format!("Allow a URL for {variable}"),
                    move |page: &mut TreePage, _| {
                        if let Some(url) = web_sys::window()
                            .and_then(|w| w.prompt_with_message("Exact SPARQL endpoint URL").ok())
                            .flatten()
                        {
                            change(page, owner, |p| p.allow(&url));
                        }
                    },
                )));
                for (url, _) in pane.remote.permissions.entries() {
                    servers.entry(url.clone()).or_default().extend(vars.clone());
                }
            },
        }
    }
    for (url, values) in servers {
        let allowed = pane
            .remote
            .permissions
            .entries()
            .find(|(address, _)| *address == &url)
            .map(|(_, set)| set);
        let target = url.clone();
        let granted = allowed.is_some();
        let verb = if granted {
            "Revoke"
        } else {
            "Allow query text to"
        };
        children.push(Box::new(button(
            format!("{verb} {url}"),
            move |page: &mut TreePage, _| {
                change(page, owner, |p| {
                    if granted {
                        p.revoke(&target, None);
                        Ok(())
                    } else {
                        p.allow(&target)
                    }
                });
            },
        )));
        if let Some(allowed) = allowed {
            for value in values {
                let target = url.clone();
                let shared = allowed.contains(&value);
                let verb = if shared { "Stop sending" } else { "Also send" };
                children.push(Box::new(button(
                    format!("{verb} ?{value} to {url}"),
                    move |page: &mut TreePage, _| {
                        change(page, owner, |p| {
                            if shared {
                                p.revoke(&target, Some(&value));
                                Ok(())
                            } else {
                                p.share(&target, &value)
                            }
                        });
                    },
                )));
            }
        }
    }
    children.push(Box::new(button(
        "Run saved query with these grants",
        move |page: &mut TreePage, _| {
            if page.query_views.source != source(page)
                || page.query_views.editor.lifecycle().owner() != Some(owner)
            {
                return;
            }
            let Some(graph) = page
                .product
                .as_ref()
                .filter(|p| !p.selection_locked())
                .and_then(|p| p.source_graph().ok())
            else {
                return;
            };
            if model::read_spec(graph, owner).as_ref() != Ok(&spec) {
                return;
            }
            let remote = &mut page.query_views.remote;
            if let Err(reason) = remote.run(owner, graph, spec.clone()) {
                remote.status = reason;
            }
        },
    )));
    if !pane.remote.status.is_empty() {
        children.push(Box::new(
            el("p", pane.remote.status.clone()).attr("role", "status"),
        ));
    }
    if let Some(result) = &pane.remote.result {
        children.push(render((
            Ok(result.clone()),
            pane.editor.lifecycle().scope().map(Scope::pair),
        )));
    }
}

async fn send(
    grants: Permissions,
    mut step: FederatedStep,
    abort: web_sys::AbortController,
) -> Result<Federated, String> {
    let window = web_sys::window().ok_or("No browser window")?;
    let timer = abort.clone();
    let stop = Closure::<dyn FnMut()>::new(move || timer.abort());
    let id = window
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            stop.as_ref().unchecked_ref(),
            30_000,
        )
        .map_err(|_| "Cannot set SERVICE deadline")?;
    let signal = abort.signal();
    let answer = async {
        loop {
            let pending = match step {
                FederatedStep::Ready(done) => return Ok(done),
                FederatedStep::Needs(pending) => pending,
            };
            let mut left = pending
                .bytes_left()
                .ok_or("A bounded response is required")?;
            let mut responses = Vec::new();
            for request in pending.requests() {
                if signal.aborted() {
                    return Err("SERVICE cancelled or timed out".into());
                }
                grants.check(request)?;
                if left == 0 {
                    return Err("SERVICE response budget exhausted".into());
                }
                responses.push(post(request, &signal, &mut left).await);
            }
            step = pending.resume(responses).map_err(|e| e.to_string())?;
        }
    }
    .await;
    window.clear_timeout_with_handle(id);
    answer
}

async fn post(
    request: &Request,
    signal: &web_sys::AbortSignal,
    left: &mut usize,
) -> Result<Response, String> {
    let failed =
        |_: JsValue| "SERVICE failed or the server does not allow this browser origin".to_owned();
    let options = web_sys::RequestInit::new();
    options.set_method("POST");
    options.set_mode(web_sys::RequestMode::Cors);
    options.set_credentials(web_sys::RequestCredentials::Omit);
    options.set_cache(web_sys::RequestCache::NoStore);
    options.set_redirect(web_sys::RequestRedirect::Error);
    options.set_referrer_policy(web_sys::ReferrerPolicy::NoReferrer);
    options.set_signal(Some(signal));
    let headers = web_sys::Headers::new().map_err(failed)?;
    if let Some(content) = request.content_type {
        headers.set("Content-Type", content).map_err(failed)?;
    }
    if let Some(accept) = &request.accept {
        headers.set("Accept", accept).map_err(failed)?;
    }
    options.set_headers(&headers);
    options.set_body(&js_sys::Uint8Array::from(request.body.as_slice()));
    let window = web_sys::window().ok_or("No browser window")?;
    let response = JsFuture::from(window.fetch_with_str_and_init(&request.url, &options))
        .await
        .map_err(failed)?
        .dyn_into::<web_sys::Response>()
        .map_err(failed)?;
    let mut answer = Response {
        status: response.status(),
        content_type: response.headers().get("Content-Type").map_err(failed)?,
        ..Default::default()
    };
    let reader = response
        .body()
        .ok_or("Missing response body")?
        .get_reader()
        .dyn_into::<web_sys::ReadableStreamDefaultReader>()
        .map_err(|_| "Cannot read SERVICE reply")?;
    loop {
        let piece = JsFuture::from(reader.read()).await.map_err(failed)?;
        let field = |name: &str| js_sys::Reflect::get(&piece, &name.into()).map_err(failed);
        if field("done")?.is_truthy() {
            break;
        }
        let bytes = js_sys::Uint8Array::new(&field("value")?);
        let Some(remaining) = left.checked_sub(bytes.length() as usize) else {
            let _ = reader.cancel();
            *left = 0;
            return Err("SERVICE response exceeds the remaining byte budget".into());
        };
        *left = remaining;
        answer.body.extend(bytes.to_vec());
    }
    Ok(answer)
}
