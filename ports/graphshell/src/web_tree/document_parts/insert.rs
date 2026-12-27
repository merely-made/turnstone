//! Only an explicit Insert sends any material to a note. A private graph
//! insert never uses the Co-op transport, even when a room is mounted.
use super::*;
use turnstone::document_parts::citation::{Citation, Note, pairing::Ticket};
use wasm_bindgen::{JsCast, JsValue};
fn ask(message: &str, default: &str) -> Result<String, String> {
    crate::window()?
        .prompt_with_message_and_default(message, default)
        .map_err(|_| "Input unavailable")?
        .ok_or_else(|| "Cancelled · nothing inserted".into())
}
fn status(shared: &Shared, message: impl Into<String>) {
    shared.parts.borrow_mut().get(PANE).status = message.into();
    shared.dirty.set(true);
}
fn owner(page: &TreePage) -> Result<(Uuid, String), String> {
    page.product
        .as_ref()
        .and_then(|p| p.retained_scope())
        .ok_or_else(|| "Return to the personal graph".into())
}
pub(super) fn choose(page: &mut TreePage, t: Target) -> Result<(), String> {
    let shared = &page.shared;
    let (_, body) = material(shared, &t)?;
    let quote = Citation {
        target: t,
        text: String::from_utf8(body).map_err(|_| "Not text")?,
    };
    quote.validate()?;
    let scope = owner(page)?;
    let notes = {
        let canvas = shared.canvas.borrow();
        let graph = canvas.graph();
        graph
            .nodes()
            .filter_map(|(_, n)| Note::get(graph, n.id, &scope))
            .collect::<Vec<_>>()
    };
    let mut choices="Insert a fixed quotation. Enter 0 for a new private note, K for a locally paired Knot editor, or a note number:".to_string();
    for (n, note) in notes.iter().enumerate() {
        choices.push_str(&format!("\n{} · {}", n + 1, note.title));
    }
    choices.push_str(&format!("\n\n{}", quote.review()));
    let choice = ask(&choices, "0")?;
    if choice.trim().eq_ignore_ascii_case("k") {
        let code = ask(
            "In native Turnstone, open your Knot note and use Parts → Select → Pair. Paste its one-use invitation here to submit the displayed citation for local review.",
            "",
        )?;
        let ticket = Ticket::parse(&code, (js_sys::Date::now() / 1000.) as u64)?;
        // Recheck both the source and permission at the last boundary.
        let (_, bytes) = material(shared, &quote.target)?;
        if bytes != quote.text.as_bytes() {
            return Err("Quote changed · select it again".into());
        }
        let body = ticket.seal(&quote)?;
        return send(shared.clone(), ticket, body);
    }
    let n = choice
        .trim()
        .parse::<usize>()
        .map_err(|_| "Choose a listed note")?;
    let note = if n == 0 {
        let name = ask("Private note title", "Research note")?;
        Note::new(&scope, &name)?
    } else {
        notes.get(n - 1).cloned().ok_or("Choose a listed note")?
    };
    let prose = ask(
        &format!(
            "Insert into “{}” · edit your note. The quotation will be kept separately and cannot change with the note.",
            note.title
        ),
        &note.prose,
    )?;
    let (_, bytes) = material(shared, &quote.target)?;
    if bytes != quote.text.as_bytes() {
        return Err("Quote changed · select it again".into());
    }
    page.product
        .as_mut()
        .ok_or("No personal graph")?
        .save_note(&note, Some(quote), Some(prose))?;
    status(
        shared,
        format!(
            "Saving citation in {} · expand the note to Edit or return to Source",
            note.title
        ),
    );
    Ok(())
}
pub(super) fn edit(page: &mut TreePage, id: Uuid, t: Target) -> Result<(), String> {
    let shared = &page.shared;
    reading::require_private_source(shared, id)?;
    reading::matching_parts(shared, id, &t)?;
    let note =
        Note::get(shared.canvas.borrow().graph(), id, &owner(page)?).ok_or("Open your own note")?;
    let prose = ask(
        &format!(
            "Edit {} · {} fixed citations",
            note.title,
            note.citations.len()
        ),
        &note.prose,
    )?;
    page.product
        .as_mut()
        .ok_or("No personal graph")?
        .save_note(&note, None, Some(prose))?;
    status(
        shared,
        "Saving private note · Refresh to view the new edition",
    );
    Ok(())
}
pub(super) fn source(page: &TreePage, id: Uuid) -> Result<bool, String> {
    let shared = &page.shared;
    let Some(note) = Note::get(shared.canvas.borrow().graph(), id, &owner(page)?) else {
        return Ok(false);
    };
    let number = if note.citations.len() > 1 {
        ask("Return to which numbered citation?", "1")?
            .parse::<usize>()
            .map_err(|_| "Enter a citation number")?
    } else {
        1
    };
    let t = &note
        .citations
        .get(number.checked_sub(1).ok_or("Number from 1")?)
        .ok_or("Unknown citation")?
        .target;
    let source = shared
        .canvas
        .borrow()
        .graph()
        .get_node_by_url(&t.edition.resource)
        .map(|(_, n)| n.id)
        .ok_or("Source unavailable · fixed quotation remains in the note")?;
    let doc = reading::matching_parts(shared, source, t)?;
    let mut views = shared.parts.borrow_mut();
    let v = views.get(PANE);
    v.install(source, doc)?;
    v.reveal(source, t)?;
    Ok(true)
}
fn send(shared: Rc<Shared>, ticket: Ticket, body: String) -> Result<(), String> {
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&JsValue::from_str(&body));
    init.set_cache(web_sys::RequestCache::NoStore);
    init.set_credentials(web_sys::RequestCredentials::Omit);
    init.set_redirect(web_sys::RequestRedirect::Error);
    init.set_referrer("");
    let request = web_sys::Request::new_with_str_and_init(&ticket.url(), &init)
        .map_err(|_| "Local pairing unavailable")?;
    let pending = crate::window()?.fetch_with_request(&request);
    status(&shared, "Connecting to your local editor…");
    let scope = shared.reading.borrow().scope.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let review = wasm_bindgen_futures::JsFuture::from(pending)
            .await
            .ok()
            .and_then(|v| v.dyn_into::<web_sys::Response>().ok())
            .is_some_and(|v| v.status() == 202);
        if shared.reading.borrow().scope == scope && !shared.remote_is_shown() {
            status(
                &shared,
                if review {
                    "Review the quotation in Turnstone · not yet inserted"
                } else {
                    "Cannot confirm delivery · check Turnstone before pairing again"
                },
            );
        }
    });
    Ok(())
}
