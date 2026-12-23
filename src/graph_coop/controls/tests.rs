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
