//! A local Knot notebook is separate from a private Map quotation and from
//! the one-use connection to a desktop editor.
use super::*;
use cambium::TextInput;
use uuid::Uuid;
pub(in crate::web_tree) mod owner;
mod joint;
mod panel;
mod source;
use owner::{Owner, Receipt, Review, Snapshot};
pub(super) use panel::view;
use source::Source;

pub(super) fn commands()->[(&'static str,&'static str);4]{
    ["knot:open","knot:clip-to-notebook","knot:choose-clip-destination","knot:clip-and-link"].map(|id|{
        let d=turnstone::controls::operations::definition(id).expect("built-in notebook command");
        let short=turnstone::controls::operations::notebook(id).and_then(|op|op.short_label.as_deref());
        (id,short.unwrap_or(d.label.as_str()))
    })
}
pub(super) fn handles(id: &str) -> bool {
    commands().iter().any(|c| c.0 == id)
}

type Reply = Rc<RefCell<Option<Result<(Owner, Receipt), String>>>>;
pub(super) type LinkReply = Rc<RefCell<Option<Result<(), String>>>>;
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Browse,
    Edit,
    Pick,
    Choose,
    Confirm,
}
struct Prompt {
    source: Source,
    review: Review,
    graph: Option<u64>,
}
pub(super) struct Book {
    owner: Option<Owner>,
    open: bool,
    status: String,
    mode: Mode,
    note: Option<Snapshot>,
    pub(super) name: TextInput,
    pub(super) body: TextInput,
    command: String,
    choices: Vec<Source>,
    offset: usize,
    selected: Option<Source>,
    prompt: Option<Prompt>,
    pending: Option<(Reply, Option<(Source, u64)>)>,
    linking: Option<LinkReply>,
    joint: joint::Joint,
}
impl Book {
    pub(super) async fn load(product: Option<&product::SavedProduct>) -> Self {
        let storage = product.and_then(|p| Some((p.retained_store()?, p.retained_scope()?)));
        let result = match storage {
            Some((db, scope)) => Owner::load(db, scope).await,
            None => Err("Open your personal graph to use the notebook".into()),
        };
        let status = result.as_ref().err().cloned().unwrap_or_default();
        let owner = result.ok();
        let note = owner.as_ref().and_then(|o| o.snapshot(o.pinned()?).ok());
        Self {
            owner,
            note,
            status,
            open: false,
            mode: Mode::Browse,
            name: TextInput::new(""),
            body: TextInput::new(""),
            command: String::new(),
            choices: vec![],
            offset: 0,
            selected: None,
            prompt: None,
            pending: None,
            linking: None,
            joint: joint::Joint::default(),
        }
    }
    fn busy(&self) -> bool {
        self.pending.is_some() || self.linking.is_some() || self.joint.busy()
    }
    fn clear_review(&mut self) {
        self.joint.leave_editor();
        self.mode = Mode::Browse;
        self.choices.clear();
        self.offset = 0;
        self.selected = None;
        self.prompt = None;
        self.command.clear();
    }
    fn start(&mut self, review: Review, link: Option<(Source, u64)>) -> Result<(), String> {
        if self.busy() {
            return Err("Already saving".into());
        }
        let mut owner = self.owner.clone().ok_or("Notebook unavailable")?;
        let channel = Reply::default();
        self.pending = Some((channel.clone(), link));
        self.clear_review();
        self.status = "Saving in Knot…".into();
        wasm_bindgen_futures::spawn_local(async move {
            let answer = owner.commit(review).await.map(|receipt| (owner, receipt));
            *channel.borrow_mut() = Some(answer);
        });
        Ok(())
    }
}

fn same_owner(p: &TreePage) -> bool {
    !p.shared.remote_is_shown()
        && p.product
            .as_ref()
            .and_then(|product| product.retained_scope())
            .is_some_and(|scope| {
                p.personal
                    .book
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.scope == scope)
            })
}
fn writable(p: &TreePage) -> Result<&Owner, String> {
    let product = p.product.as_ref().ok_or("Open the personal workspace")?;
    product.view_only()?;
    if !same_owner(p)
        || product.selection_locked()
        || product.retained_store().is_none_or(|db| db.is_read_only())
    {
        return Err("Notebook owner unavailable, busy or read-only".into());
    }
    p.personal
        .book
        .owner
        .as_ref()
        .filter(|o| o.writable())
        .ok_or_else(|| "No writable notebook".into())
}
pub(super) fn allowed(p: &TreePage, id: &str) -> bool {
    (id == "knot:open" || writable(p).is_ok()) && !p.personal.book.busy()
}
pub(super) fn cancel(p: &mut TreePage) -> bool {
    let b = &mut p.personal.book;
    if !b.open {
        return false;
    }
    if !b.busy() {
        if b.mode == Mode::Browse {
            b.open = false
        } else {
            b.clear_review();
            b.status = "Cancelled · nothing written".into()
        }
    }
    p.shared.dirty.set(true);
    true
}
pub(super) fn run(p: &mut TreePage, id: &str) -> Result<(), String> {
    let b = &mut p.personal.book;
    if b.busy() || b.open && b.mode != Mode::Browse {
        return Err("Finish or cancel the current note action".into());
    }
    b.open = true;
    b.clear_review();
    if id == "knot:open" {
        return Ok(());
    }
    b.command = id.into();
    b.status.clear();
    let result = match Source::capture(p) {
        Ok(source) => select(p, source),
        Err(why) => match source::choices(p) {
            Ok(rows) => {
                p.personal.book.mode = Mode::Pick;
                p.personal.book.choices = rows;
                Ok(())
            },
            Err(_) => Err(why),
        },
    };
    if let Err(why) = &result {
        p.personal.book.status = why.clone();
    }
    result
}

fn select(p: &mut TreePage, source: Source) -> Result<(), String> {
    source.check(p)?;
    let book = &mut p.personal.book;
    book.choices.clear();
    book.selected = Some(source);
    book.mode = Mode::Choose;
    book.name = TextInput::new("");
    if book.command != "knot:choose-clip-destination"
        && let Some(id) = book.owner.as_ref().and_then(|o| o.pinned())
    {
        choose(p, id)?;
    }
    Ok(())
}
fn choose(p: &mut TreePage, id: Uuid) -> Result<(), String> {
    let owner = writable(p)?;
    let base = if id.is_nil() {
        Snapshot::new(p.personal.book.name.text())?
    } else {
        owner.snapshot(id)?
    };
    let book = &p.personal.book;
    let source = book.selected.clone().ok_or("Choose a passage")?;
    source.check(p)?;
    let graph = if book.command == "knot:clip-and-link" {
        Some(p.product.as_ref().ok_or("Map closed")?.citation_base(
            &owner.scope,
            source.member,
            source.url(),
            &base,
        )?)
    } else {
        None
    };
    let review = owner.append(
        &base,
        &source.quotes,
        book.command == "knot:clip-to-notebook",
    )?;
    let b = &mut p.personal.book;
    b.prompt = Some(Prompt {
        review,
        source,
        graph,
    });
    b.mode = Mode::Confirm;
    Ok(())
}
fn confirm(p: &mut TreePage) -> Result<(), String> {
    let prompt = p.personal.book.prompt.take().ok_or("Already handled")?;
    p.personal.book.clear_review();
    let owner = writable(p)?;
    prompt.source.check(p)?;
    if let Some(expected) = prompt.graph {
        let live = p.product.as_ref().ok_or("Map closed")?.citation_base(
            &owner.scope,
            prompt.source.member,
            prompt.source.url(),
            prompt.review.preview(),
        )?;
        if live != expected {
            return Err("Map changed · review again".into());
        }
    }
    p.personal
        .book
        .start(prompt.review, prompt.graph.map(|g| (prompt.source, g)))
}

pub(super) fn ready(p: &TreePage) -> bool {
    let b = &p.personal.book;
    b.pending
        .as_ref()
        .is_some_and(|(r, _)| r.borrow().is_some())
        || b.linking.as_ref().is_some_and(|r| r.borrow().is_some())
        || b.joint.ready()
}
pub(super) fn poll(p: &mut TreePage) {
    if !ready(p) {
        return;
    }
    p.shared.dirty.set(true);
    if p.personal.book.joint.ready() {
        joint::poll(p);
        return;
    }
    if let Some(reply) = p.personal.book.linking.take() {
        let b = &mut p.personal.book;
        b.status.push_str(match reply.borrow_mut().take() {
            Some(Ok(())) => " · Map citation saved",
            Some(Err(_)) => " · Map save failed. Retry the Map save only.",
            None => " · Map result unconfirmed",
        });
        return;
    }
    let Some((reply, link)) = p.personal.book.pending.take() else {
        return;
    };
    let result = reply.borrow_mut().take().expect("notebook response");
    let b = &mut p.personal.book;
    let (owner, receipt) = match result {
        Ok(r) => r,
        Err(mut why) => {
            if link.is_some() {
                why.push_str(" · Map not attempted")
            }
            b.status = why;
            return;
        },
    };
    let note = owner.snapshot(receipt.note).expect("verified receipt");
    b.status = format!(
        "Saved {} · revision {} · {} citations",
        note.title, receipt.installed, receipt.citations
    );
    b.note = Some(note.clone());
    let scope = owner.scope.clone();
    b.owner = Some(owner);
    if let Some((source, expected)) = link {
        let done = LinkReply::default();
        let result = writable(p).map(|_| ()).and_then(|()| {
            p.product.as_mut().ok_or("Map closed")?.link_note(
                &scope,
                source.member,
                source.url(),
                &note,
                expected,
                done.clone(),
            )
        });
        match result {
            Ok(()) => p.personal.book.linking = Some(done),
            Err(why) => p
                .personal
                .book
                .status
                .push_str(&format!(" · Map not linked: {why}. Do not clip again.")),
        }
    }
}

/// A linked Map entry is a reference, never a copy of the note.
pub(super) fn open_reference(p: &mut TreePage, member: Uuid) {
    if !same_owner(p) || run(p, "knot:open").is_err() {
        return;
    }
    let b = &mut p.personal.book;
    b.note = b.owner.as_ref().and_then(|o| o.snapshot(member).ok());
    b.status = if b.note.is_none() {
        "This browser has no local copy of the linked note.".into()
    } else {
        String::new()
    };
    p.shared.dirty.set(true);
}
