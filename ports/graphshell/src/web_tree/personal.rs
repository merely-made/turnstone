//! The browser embeds the same editors as the desktop shell. This adapter
//! supplies the actual web settings, command offers and profile owner.
use super::*;
use crate::controls::{deck::Deck, personal::Personal};
use cambium::{Keyed, button};
use product::SavedProduct;
type SettingsState = TreePage;
type SettingsView = Child;

#[path = "../../../../src/settings_pane/bench.rs"]
mod bench;
#[path="../../../../src/settings_pane/workflow_ui.rs"]
mod workflow_ui;
#[path = "../../../../src/settings_pane/block_view.rs"]
mod block_view;
mod blocks;
#[path = "../../../../src/settings_pane/buttons.rs"]
mod buttons;
#[path = "../../../../src/settings_pane/controls_ui.rs"]
mod controls_ui;
pub(super) mod dispatch;
mod drag;
pub(super) mod files;
#[path = "../../../../src/settings_pane/prose.rs"]
mod prose;
mod text;
mod requests;
pub(super) mod toolbar;
pub(super) use bench::Bench;
pub(super) use dispatch::{handles, shortcut};
pub(super) use text::focused_text;

pub(super) const SHEET: &str = include_str!("personal/settings.css");

pub(super) struct Surface {
    pub(super) dial: reading::zoom::Dial,
    pub(super) book: notebook::Book,
    decks: [Deck; 4],
    files: files::Files,
    applying: bool,
    saving_note: Option<String>,
    editing_layout: bool,
    pointer: toolbar::Gesture,
    drag: drag::Drag,
}

pub(super) async fn load(mut product: Option<&mut SavedProduct>) -> (Bench, Surface) {
    let book = notebook::Book::load(product.as_deref()).await;
    let mut commands = std::collections::BTreeMap::new();
    let mut owner = None;
    if let Some(p) = product.as_deref_mut()
        && let Some(project) = p.project.as_ref()
    {
        let app = project.id().to_owned();
        let read = project.available(turnstone::panes::kind::WORKBENCH);
        let settings = turnstone::panes::activity_entries(project)
            .iter()
            .any(|entry| {
                entry.command
                    == turnstone::panes::RailCommand::Pane(turnstone::panes::kind::SETTINGS)
            });
        for entry in turnstone::panes::activity_entries(project) {
            p.register_control(&requests::rail_id(entry.command), entry.name);
        }
        for (id, label) in dispatch::LOCAL {
            if id != "ui:customize" || settings {
                p.register_control(id, label)
            }
        }
        if read {
            for (id, label) in reading::zoom::commands().into_iter().chain(notebook::commands()) {
                p.register_control(id, label);
            }
        }
        for c in p.control_catalog().commands() {
            commands.insert(c.id.clone(), c.label.clone());
        }
        if let (Some(db), Some((_, persona))) = (p.retained_store(), p.retained_scope()) {
            owner = Some((db, format!("turnstone/controls/v1/{app}/{persona}")));
        }
    }
    let handle = Personal::load(owner, commands).await;
    if let Some(p) = product {
        p.sync_view_commands(&handle.commands());
        for s in handle.scripts() {
            p.register_control(&s.id, &s.name);
        }
    }
    let decks = std::array::from_fn(|_| {
        let mut d = Deck::default();
        d.personal = handle.clone();
        d
    });
    (
        Bench::empty(handle),
        Surface {
            book,
            dial: Default::default(),
            decks,
            files: Default::default(),
            applying: false,
            saving_note: None,
            editing_layout: false,
            pointer: Default::default(),
            drag: Default::default(),
        },
    )
}

pub(super) fn cancel(p: &mut TreePage) -> bool {
    toolbar::cancel(p) || drag::cancel(p) || notebook::cancel(p) || reading::zoom::cancel(p)
}

pub(super) fn needs_poll(p: &TreePage) -> bool {
    p.bench.personal.ready() || toolbar::due(p) || notebook::ready(p) || files::ready(p)
}

pub(super) fn poll(p: &mut TreePage) {
    notebook::poll(p);
    files::poll(p);
    if p.bench.personal.ready() {
        let saved = p.bench.personal.complete();
        let applied = std::mem::take(&mut p.personal.applying);
        let note = p.personal.saving_note.take();
        if saved {
            if applied {
                buttons::start(p, "");
            }
            if let Some(id) = note {
                p.bench.prose.remove(&id);
            }
            if let Some(product) = &mut p.product {
                product.sync_view_commands(&p.bench.personal.commands());
                for s in p.bench.personal.scripts() {
                    product.register_control(&s.id, &s.name);
                }
                product.close_menu();
            }
            blocks::refresh(&mut p.bench);
        } else {
            p.bench.message.clear();
        }
        p.shared.dirty.set(true);
    }
    toolbar::poll(p);
}
pub(super) fn measure(ctx: &mut AppCtx<TreePage, Logic, Child>) {
    drag::measure(ctx)
}

pub(super) fn dedicated(page: &TreePage, role: &str) -> Child {
    requests::refresh(page);
    drag::wrap(vec![block_view::dedicated(
        page,
        crate::controls::places::Role::parse(role).unwrap(),
    )])
}
pub(super) fn view(page: &TreePage) -> Child {
    requests::refresh(page);
    let mut parts = vec![block_view::header(page)];
    parts.push(if page.bench.active() || page.bench.buttons.is_some() {
        block_view::body(page)
    } else {
        blocks::overview(page)
    });
    drag::wrap(parts)
}

fn section(name: &'static str, body: Child) -> Child {
    Box::new(
        el("aside", body)
            .attr("class", "tree-tools workspace-controls personal-settings")
            .attr("aria-label", name),
    )
}

type Parts = Vec<crate::controls::deck::Block<'static, TreePage, ()>>;
pub(super) fn inspection(p: &TreePage, children: &mut Vec<Child>) {
    children.extend(instrument::inspector_header(p));
    children.extend(source_binding::view(p));
    if let Some(product) = &p.product {
        children.push(Box::new(status_note(
            "tools-storage",
            format!("Storage: {}", product.storage),
        )));
    }
    children.push(inspection_sections(p));
}
fn inspection_sections(p: &TreePage) -> Child {
    let mut parts: Parts = vec![];
    if let Some(v) = appearance::view(p) {
        parts.push(("Appearance", "theme colors", v));
    }
    #[cfg(feature = "moot-resources")]
    parts.push(("Resources", "moot", moot_resources::section(p)));
    parts.push(("Selection", "inspect properties", inspection::section(p)));
    #[cfg(feature = "remote")]
    if let Some(v) = reservoir::view(p) {
        parts.push(("Reservoir", "remote", v));
    }
    if !stage::active(p) {
        parts.push((
            "Arrange",
            "layout",
            controls_ui::stack(stage::arrangement_controls(p)),
        ));
    }
    if let Some(v) = document_parts::controls(p) {
        parts.push(("Document parts", "selection citations", v));
    }
    parts.extend([
        ("Find", "search graph", product::find_section(p)),
        ("Goals", "tasks", product::goal_section(p)),
        ("History", "pages visits", product::history_section(p)),
        ("Dynamics", "physics", dynamics_inspection::section(p)),
        ("Links", "relationships", link_inspection::section(p)),
        ("Paths", "ordinary links", ordinary_link_paths::section(p)),
        ("Fields", "data", field_inspection::section(p)),
        ("Queries", "query view", query_view::section(p)),
        (
            "Promoted links",
            "relationships",
            promoted_links::section(p),
        ),
        ("Places", "comms", comms_pane::section(p)),
    ]);
    #[cfg(feature = "remote")]
    {
        parts.push(("Remote", "shared connections", remote::section(p)));
        parts.push((
            "Co-op",
            "shared annotations",
            document_parts::coop::section(p),
        ));
    }
    if p.product
        .as_ref()
        .and_then(|app| app.project.as_ref())
        .is_none()
    {
        return controls_ui::stack(parts.into_iter().map(|(_, _, view)| view).collect());
    }
    p.personal.decks[0].view("Inspect", |p| &mut p.personal.decks[0], parts)
}
pub(super) fn arrange(p: &TreePage, parts: Parts) -> Child {
    p.personal.decks[1].view("Arrange", |p| &mut p.personal.decks[1], parts)
}
pub(super) fn memory(p: &TreePage) -> Child {
    let parts: Parts = vec![
        (
            "History",
            "pages visits reading",
            product::history_section(p),
        ),
        ("Find", "search graph", product::find_section(p)),
        ("Goals", "tasks", product::goal_section(p)),
    ];
    section(
        "Memory",
        p.personal.decks[2].view("Memory", |p| &mut p.personal.decks[2], parts),
    )
}
pub(super) fn places(p: &TreePage) -> Child {
    #[allow(unused_mut)]
    let mut parts: Parts = vec![("Places", "connections comms", comms_pane::section(p))];
    #[cfg(feature = "remote")]
    {
        parts.push(("Remote", "shared connections", remote::section(p)));
        parts.push((
            "Co-op",
            "shared annotations",
            document_parts::coop::section(p),
        ));
    }
    section(
        "Places",
        p.personal.decks[3].view("Places", |p| &mut p.personal.decks[3], parts),
    )
}
