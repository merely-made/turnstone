//! One editable window and an explicitly selected read-only window. The
//! browser host negotiates disclosure and review. Only this notebook owner
//! can replace the selection, as one ordinary undoable edit. Save and pin
//! still go through the normal notebook review and IndexedDB transaction.
use super::*;
use cambium::TextCommand;
use js_sys::{Function, Promise, Reflect};
use std::ops::Range;
use wasm_bindgen_futures::JsFuture;

const MAX: usize = 512 * 1024;

struct Context {
    scope: owner::Scope,
    saved: Option<Snapshot>,
    title: String,
    source: String,
    span: Range<usize>,
}

struct Pending {
    context: Context,
    note: Option<Snapshot>,
    name: TextInput,
    original: TextInput,
    channel: Rc<RefCell<Option<Message>>>,
    finished: Rc<RefCell<Option<String>>>,
    stage: usize,
    reviewed: Option<String>,
    applied: bool,
}

struct Message {
    stage: String,
    replacement: String,
    reply: Function,
    fresh: Owner,
}

#[derive(Default)]
pub(super) struct Joint {
    context: Option<Context>,
    pending: Option<Pending>,
}

impl Joint {
    pub(super) fn ready(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|p| p.channel.borrow().is_some() || p.finished.borrow().is_some())
    }
    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn held(&self) -> bool {
        self.context.is_some()
    }
    pub(super) fn forget(&mut self) {
        self.context = None;
    }
    pub(super) fn leave_editor(&mut self) {
        if self
            .context
            .as_ref()
            .is_some_and(|c| c.saved.as_ref().is_none_or(|s| s.source != c.source))
        {
            self.forget();
        }
    }
}

fn window(input: &TextInput) -> Result<Range<usize>, String> {
    let (start, end) = input.selection_bytes();
    if input.composition().is_some() || start >= end || end - start > MAX {
        return Err("Select up to 512 KiB of note text first.".into());
    }
    Ok(start..end)
}

fn label(input: &TextInput) -> String {
    if input.text().trim().is_empty() {
        "Untitled note".into()
    } else {
        input.text().chars().take(100).collect()
    }
}

pub(super) fn hold(p: &mut TreePage) -> Result<(), String> {
    let scope = writable(p)?.scope.clone();
    let b = &mut p.personal.book;
    let span = window(&b.body)?;
    b.joint.context = Some(Context {
        scope,
        saved: b.note.clone(),
        title: label(&b.name),
        source: b.body.text().into(),
        span,
    });
    b.status = "Context held for one run. Select another passage to edit. Unchanged saved notes can supply context across notes.".into();
    Ok(())
}

impl Context {
    fn valid(&self, owner: &Owner, b: &Book) -> bool {
        if self.scope != owner.scope || b.mode != Mode::Edit || !b.open {
            return false;
        }
        if let Some(base) = &self.saved
            && owner.snapshot(base.id).ok().as_ref() != Some(base)
        {
            return false;
        }
        if self.saved == b.note {
            self.source == b.body.text() && self.title == label(&b.name)
        } else {
            self.saved.as_ref().is_some_and(|n| n.source == self.source)
        }
    }
}

pub(super) fn begin(p: &mut TreePage) -> Result<(), String> {
    let owner = writable(p)?;
    let b = &p.personal.book;
    let edit = window(&b.body)?;
    let held = b.joint.context.as_ref().ok_or("Select the context first")?;
    if !held.valid(owner, b) {
        return Err("The selected context changed. Select it again.".into());
    }
    if b.note == held.saved && edit.start < held.span.end && held.span.start < edit.end {
        return Err("Choose a passage outside the read-only context.".into());
    }
    let payload = json!({
        "contextName": held.title, "draftName": label(&b.name),
        "context": &held.source[held.span.clone()], "selection": b.body.selected_text(),
    });
    let start = Reflect::get(&p.root, &"turnstoneJoint".into())
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
        .ok_or("Notebook tools are not installed")?;
    let channel = Rc::new(RefCell::new(None));
    let incoming = channel.clone();
    let scope = owner.scope.clone();
    let db = p
        .product
        .as_ref()
        .and_then(|p| p.retained_store())
        .ok_or("Notebook store closed")?;
    let callback = Closure::<dyn FnMut(String, String, Function)>::new(
        move |stage, replacement, reply: Function| {
            let (db, scope, incoming) = (db.clone(), scope.clone(), incoming.clone());
            // A different tab may have committed either note while consent
            // or review was open. Re-read the scoped owner before each gate,
            // then compare the live editor again on its own event loop.
            wasm_bindgen_futures::spawn_local(async move {
                if let Ok(fresh) = Owner::load(db, scope).await
                    && fresh.writable()
                    && incoming.borrow().is_none()
                {
                    *incoming.borrow_mut() = Some(Message {
                        stage,
                        replacement,
                        reply,
                        fresh,
                    });
                } else {
                    let _ = reply.call1(&JsValue::NULL, &JsValue::FALSE);
                }
            });
        },
    );
    let promise = start
        .call2(&p.root, &payload.to_string().into(), callback.as_ref())
        .and_then(|v| v.dyn_into::<Promise>())
        .map_err(|_| "The joint reviewer could not start")?;
    let finished = Rc::new(RefCell::new(None));
    let reported = finished.clone();
    let b = &mut p.personal.book;
    b.joint.pending = Some(Pending {
        context: b.joint.context.take().ok_or("Context expired")?,
        note: b.note.clone(),
        name: b.name.clone(),
        original: b.body.clone(),
        channel,
        finished,
        applied: false,
        stage: 0,
        reviewed: None,
    });
    wasm_bindgen_futures::spawn_local(async move {
        let message = JsFuture::from(promise)
            .await
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "Reviewer disconnected. Check the draft before retrying.".into());
        *reported.borrow_mut() = Some(message);
        drop(callback);
    });
    Ok(())
}

fn compare(
    p: &TreePage,
    pending: &Pending,
    message: &Message,
) -> Result<Option<TextInput>, String> {
    const STAGES: [&str; 9] = [
        "before-consent",
        "before-consent",
        "before-disclosure",
        "before-disclosure",
        "before-review",
        "before-review",
        "preflight",
        "before-submit",
        "submit",
    ];
    let current = writable(p)?;
    let owner = &message.fresh;
    let b = &p.personal.book;
    if STAGES.get(pending.stage) != Some(&message.stage.as_str())
        || pending.applied
        || !pending.context.valid(owner, b)
        || !pending.context.valid(current, b)
        || pending.original != b.body
        || pending.note != b.note
        || pending.name != b.name
        || b.note.as_ref().is_some_and(|base| {
            owner.snapshot(base.id).ok().as_ref() != Some(base)
                || current.snapshot(base.id).ok().as_ref() != Some(base)
        })
    {
        return Err("The note or selection changed".into());
    }
    match message.stage.as_str() {
        "before-consent" | "before-disclosure" | "before-review" => return Ok(None),
        "preflight" if message.replacement.len() <= MAX => {},
        "before-submit" | "submit" if pending.reviewed.as_ref() == Some(&message.replacement) => {},
        _ => return Err("Unsupported notebook edit".into()),
    }
    let mut body = b.body.clone();
    let mut expected = b.body.text().to_owned();
    expected.replace_range(window(&body)?, &message.replacement);
    body.apply(TextCommand::Paste(message.replacement.clone()));
    if body.text() != expected {
        return Err("The draft cannot represent this exact edit".into());
    }
    if let Some(base) = &b.note {
        // Ask the real owner to validate, but do not commit. The editor may
        // continue to change before its user issues the ordinary Save.
        if owner
            .replace(base, expected.clone(), false)?
            .preview()
            .source
            != expected
        {
            return Err("Knot could not represent the reviewed edit".into());
        }
    }
    Ok((message.stage == "submit").then_some(body))
}

pub(super) fn poll(p: &mut TreePage) {
    let Some(mut pending) = p.personal.book.joint.pending.take() else {
        return;
    };
    if let Some(message) = pending.finished.borrow_mut().take() {
        p.personal.book.status = if pending.applied {
            "Applied to the draft. Undo is available; Save is still explicit.".into()
        } else {
            message
        };
        return;
    }
    let message = pending.channel.borrow_mut().take();
    if let Some(message) = message {
        let result = compare(p, &pending, &message);
        let ok = result.is_ok();
        if ok {
            pending.stage += 1;
            if message.stage == "preflight" {
                pending.reviewed = Some(message.replacement);
            }
        }
        if let Ok(Some(body)) = result {
            p.personal.book.body = body;
            pending.applied = true;
        }
        let _ = message.reply.call1(&JsValue::NULL, &JsValue::from_bool(ok));
    }
    p.personal.book.joint.pending = Some(pending);
}
