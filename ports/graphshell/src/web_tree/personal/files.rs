//! Explicit user file actions. Never store a handle, run imported code,
//! import permissions or silently mirror notebook transactions to a file.
use super::*;
use crate::controls::scripts::Script;
use js_sys::{Function, Promise, Reflect};
use std::collections::BTreeMap;
use wasm_bindgen_futures::JsFuture;

#[derive(Default)]
pub(super) struct Files {
    pending: Option<Request>,
    names: BTreeMap<(notebook::owner::Scope, String), String>,
}
struct Request {
    scope: notebook::owner::Scope,
    id: String,
    note: bool,
    reply: Rc<RefCell<Option<Result<Answer, String>>>>,
}
#[derive(serde::Deserialize)]
struct Answer {
    name: String,
    source: Option<String>,
    #[serde(default)]
    writable: bool,
    #[serde(default)]
    download: bool,
}

pub(super) fn ready(p: &TreePage) -> bool {
    p.personal
        .files
        .pending
        .as_ref()
        .is_some_and(|r| r.reply.borrow().is_some())
}
fn scope(p: &TreePage) -> Result<notebook::owner::Scope, String> {
    p.product
        .as_ref()
        .filter(|s| !s.selection_locked() && !p.shared.remote_is_shown())
        .and_then(|s| s.retained_scope())
        .ok_or_else(|| "Reopen your local workspace".into())
}
pub(in crate::web_tree) fn label(p: &TreePage, id: String) -> Option<String> {
    let name = p.personal.files.names.get(&(scope(p).ok()?, id))?;
    Some(format!("Save back to {name}"))
}
fn start(
    p: &mut TreePage,
    note: bool,
    id: String,
    action: &str,
    name: &str,
    source: &str,
) -> Result<(), String> {
    if p.personal.files.pending.is_some() {
        return Err("Finish the current file operation".into());
    }
    let scope = scope(p)?;
    let payload = serde_json::json!({
        "kind": if note {"note"} else {"lua"}, "id": (&scope, &id),
        "action": action, "name": name, "source": source
    });
    let run = Reflect::get(&p.root, &"turnstoneFiles".into())
        .ok()
        .and_then(|v| v.dyn_into::<Function>().ok())
        .ok_or("File actions unavailable in this window")?;
    // Start synchronously while the press still carries user activation.
    let promise = run
        .call1(&p.root, &payload.to_string().into())
        .and_then(|v| v.dyn_into::<Promise>())
        .map_err(|_| "File action unavailable")?;
    let reply = Rc::new(RefCell::new(None));
    p.personal.files.pending = Some(Request {
        scope,
        id,
        note,
        reply: reply.clone(),
    });
    wasm_bindgen_futures::spawn_local(async move {
        let result = JsFuture::from(promise)
            .await
            .map_err(|e| {
                Reflect::get(&e, &"message".into())
                    .ok()
                    .and_then(|v| v.as_string())
                    .unwrap_or_else(|| "Could not access file".into())
            })
            .and_then(|v| {
                serde_json::from_str(&v.as_string().ok_or("Missing file result")?)
                    .map_err(|e| e.to_string())
            });
        *reply.borrow_mut() = Some(result);
    });
    Ok(())
}
pub(in crate::web_tree) fn note(
    p: &mut TreePage,
    save: Option<(&notebook::owner::Snapshot, bool)>,
) -> Result<(), String> {
    match save {
        None => start(p, true, uuid::Uuid::new_v4().to_string(), "open", "", ""),
        Some((n, back)) => start(
            p,
            true,
            n.id.to_string(),
            if back { "save" } else { "export" },
            &n.title,
            &n.source,
        ),
    }
}

pub(super) fn script(p: &mut TreePage, save: Option<(&Script, bool)>) {
    let result = match save {
        None => start(p, false, Script::new().id, "open", "", ""),
        Some((s, back)) => Script::read(&p.bench.personal, &s.id).and_then(|current| {
            if current != *s {
                return Err("Command changed. Reopen it.".into());
            }
            start(
                p,
                false,
                s.id.clone(),
                if back { "save" } else { "export" },
                &s.name,
                &s.source,
            )
        }),
    };
    p.bench.message = result.err().unwrap_or_default();
}

fn finish(p: &mut TreePage, r: Request) -> Result<String, String> {
    if scope(p)? != r.scope {
        return Err("Workspace changed. Check the file before retrying.".into());
    }
    let answer = r.reply.borrow_mut().take().ok_or("No file result")??;
    let message = if let Some(source) = answer.source {
        let title = answer
            .name
            .rsplit_once('.')
            .map_or(answer.name.as_str(), |v| v.0);
        if r.note {
            notebook::import(
                p,
                r.id.parse().map_err(|_| "Invalid note key")?,
                title,
                &source,
            )?;
        } else {
            buttons::import(p, &r.id, title, &source)?;
        }
        format!(
            "{} opened as a draft. Save locally to keep it.",
            answer.name
        )
    } else if answer.download {
        format!("Requested download of {}", answer.name)
    } else {
        format!("Saved and checked {}", answer.name)
    };
    if answer.writable {
        p.personal.files.names.insert((r.scope, r.id), answer.name);
    }
    Ok(message)
}

pub(super) fn poll(p: &mut TreePage) {
    if ready(p)
        && let Some(req) = p.personal.files.pending.take()
    {
        let note = req.note;
        let status = finish(p, req).unwrap_or_else(|why| why);
        if note {
            p.personal.book.status = status;
        } else {
            p.bench.message = status;
        }
        p.shared.dirty.set(true);
    }
}
