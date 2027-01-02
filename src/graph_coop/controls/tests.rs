use std::cell::RefCell;
use std::rc::Rc;

use cambium::GenetAppRunner;
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::{LayoutDom, LocalName, Namespace};

use super::{Child, Context, Panel, SessionId, view};

struct Shown {
    panel: Option<Panel>,
    attached: Option<SessionId>,
    busy: bool,
}

fn shown_view(state: &Shown) -> Child<Shown> {
    view(
        state,
        |state| state.panel.as_ref(),
        |state| state.panel.as_mut(),
        |state| Context {
            attached: state.attached,
            focused: None,
            busy: state.busy,
        },
    )
}

fn use_button(dom: &ScriptedDom) -> (NodeId, String) {
    let attribute = |node, name: &str| {
        dom.attribute(node, &Namespace::default(), &LocalName::from(name))
            .map(str::to_owned)
    };
    let mut pending = vec![dom.document()];
    while let Some(node) = pending.pop() {
        if attribute(node, "id").as_deref() == Some("coop-use") {
            return (node, attribute(node, "aria-disabled").unwrap_or_default());
        }
        pending.extend(dom.dom_children(node));
    }
    panic!("the co-op button is missing");
}

#[test]
fn use_this_graph_reads_as_unavailable_while_it_would_do_nothing() {
    let graph = SessionId(uuid::Uuid::new_v4());
    let (mut panel, commands) = Panel::test_guest(graphshell_host::coop::Data {
        graph,
        owner: "owner".into(),
        guest: None,
        access: "editor".into(),
        epoch: scenotime::SceneEpoch(1),
        revision: scenotime::Revision(1),
        nodes: Vec::new(),
        authors: Vec::new(),
        relations: Vec::new(),
        parts: None,
        live: Default::default(),
        record_actions: Vec::new(),
    });
    panel.guest = false;
    panel.update.data = None;
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        shown_view as fn(&Shown) -> Child<Shown>,
        Shown {
            panel: Some(panel),
            attached: None,
            busy: false,
        },
    );
    let unavailable = || use_button(&dom.borrow()).1;

    assert_eq!(unavailable(), "true");
    runner.update(|state| state.attached = Some(graph));
    assert_eq!(unavailable(), "false");
    runner.update(|state| state.busy = true);
    assert_eq!(unavailable(), "true");
    runner.update(|state| state.busy = false);
    assert_eq!(unavailable(), "false");

    let button = use_button(&dom.borrow()).0;
    let _: Vec<()> = runner.dispatch_click(button, cambium::PointerClick::at((1.0, 1.0)));
    assert!(commands.try_recv().is_ok());
    assert_eq!(unavailable(), "true");
}

fn text_parent(dom: &ScriptedDom, needle: &str) -> Option<NodeId> {
    let mut pending = vec![dom.document()];
    while let Some(node) = pending.pop() {
        for child in dom.dom_children(node) {
            if dom.text(child).is_some_and(|text| text.contains(needle)) {
                return Some(node);
            }
            pending.push(child);
        }
    }
    None
}

#[test]
fn invited_panel_previews_the_material_terms_and_host_before_a_contribution() {
    use crate::graph_coop::worker::{self, Command};
    use chirograph::document::{Edition, Part, Reading};
    use graphshell_host::coop::{self, parts::*};
    let mut reading = Reading::new(Edition::new("source", "selection", "1", "text"));
    let mut passage = Part::new("passage", "text/plain", "Passage");
    passage.text = Some("Approved paragraph".into());
    reading.push(None, passage);
    let selected = Selection {
        reading,
        credit: "Approved attribution".into(),
        assets: Default::default(),
    };
    worker::bring_selection(selected.clone()).unwrap();
    let graph = SessionId(uuid::Uuid::new_v4());
    let (panel, commands) = Panel::test_guest(coop::Data {
        graph,
        owner: coop::hex(&[0; 32]),
        guest: Some(coop::hex(&[1; 32])),
        access: "editor".into(),
        epoch: scenotime::SceneEpoch(1),
        revision: scenotime::Revision(1),
        nodes: Vec::new(),
        authors: Vec::new(),
        relations: Vec::new(),
        parts: Some(View {
            version: 1,
            actor: [1; 32],
            owner: [0; 32],
            participants: vec![Member {
                person: [1; 32],
                editor: true,
                permissions: Permissions::OWNER,
                expires: u64::MAX,
            }],
            permissions: Permissions::OWNER,
            items: vec![],
            associations: vec![],
            points: vec![],
        }),
        live: Default::default(),
        record_actions: Vec::new(),
    });
    let dom = Rc::new(RefCell::new(ScriptedDom::new()));
    let mut runner = GenetAppRunner::new(
        dom.clone(),
        shown_view as fn(&Shown) -> Child<Shown>,
        Shown {
            panel: Some(panel),
            attached: None,
            busy: false,
        },
    );
    let find = |needle: &str| {
        text_parent(&dom.borrow(), needle).unwrap_or_else(|| panic!("missing {needle}"))
    };
    let _: Vec<()> = runner.dispatch_click(
        find("Bring selected clip"),
        cambium::PointerClick::at((1.0, 1.0)),
    );
    for expected in [
        "Approved paragraph",
        "Approved attribution",
        "required host",
        "Audience:",
        "served while connected",
        "Allow export",
        "Cancel · keep private",
    ] {
        find(expected);
    }
    let _: Vec<()> = runner.dispatch_click(
        find("Deposit a copy"),
        cambium::PointerClick::at((1.0, 1.0)),
    );
    find("Exports cannot be recalled");
    assert!(commands.try_recv().is_err());
    let _: Vec<()> = runner.dispatch_click(
        find("Confirm contribution"),
        cambium::PointerClick::at((1.0, 1.0)),
    );
    let (_, Command::Parts(c)) = commands.try_recv().unwrap() else {
        panic!("expected one contribution")
    };
    let Action::Publish(p) = c.action else {
        panic!("wrong action")
    };
    assert_eq!(p.selection, selected);
    assert_eq!(p.terms.mode, Mode::Deposit);
    assert!(!p.terms.export);
    assert!(commands.try_recv().is_err());
}
