//! Route paste, selection and IME to the field's actual retained owner.
use super::*;
use cambium_rootstock::{FocusedTextSlot, Runner};

pub(in crate::web_tree) fn focused_text(
    runner: &Runner<TreePage, Logic, Child>,
) -> Option<FocusedTextSlot<TreePage>> {
    let node = runner.focus()?;
    let handle = runner.dom();
    let dom = handle.borrow();
    let attr = |name: &'static str| {
        std::iter::successors(Some(node), |n| dom.parent(*n)).find_map(|n| {
            dom.attribute(n, &Namespace::default(), &LocalName::from(name))
                .map(str::to_owned)
        })
    };
    let label = attr("aria-label")?;
    macro_rules! slot {
        ($get:expr,$edit:expr) => {
            Some(FocusedTextSlot {
                node,
                get: Box::new($get),
                get_mut: Box::new($edit),
            })
        };
    }
    match label.as_str() {
        "Note title" => slot!(|p| &p.personal.book.name, |p| &mut p.personal.book.name),
        "Note text" => slot!(|p| &p.personal.book.body, |p| &mut p.personal.book.body),
        "Workflow TOML" => slot!(|p| &p.bench.circuit.toml, |p| &mut p.bench.circuit.toml),
        "Workflow name" => slot!(|p| &p.bench.circuit.name, |p| &mut p.bench.circuit.name),
        "Operation or value" => slot!(|p| &p.bench.circuit.search, |p| &mut p.bench.circuit.search),
        "Search settings" => slot!(|p| &p.bench.search, |p| &mut p.bench.search),
        "Name a query or pane" => slot!(|p| &p.bench.name, |p| &mut p.bench.name),
        "Find in this pane" | "Query name" => {
            let owner = attr("data-deck")?;
            let i = ["Inspect", "Arrange", "Memory", "Places"]
                .iter()
                .position(|name| *name == owner)?;
            if label == "Query name" {
                slot!(move |p| &p.personal.decks[i].name, move |p| &mut p
                    .personal
                    .decks[i]
                    .name)
            } else {
                slot!(move |p| &p.personal.decks[i].search, move |p| &mut p
                    .personal
                    .decks[i]
                    .search)
            }
        },
        "Heading" | "Section note" => {
            let id = attr("data-placement")?;
            runner.state().bench.prose.get(&id)?;
            let k = id.clone();
            if label == "Heading" {
                slot!(move |p| p.bench.prose[&k].title.input(), move |p| p
                    .bench
                    .prose
                    .get_mut(&id)
                    .unwrap()
                    .title
                    .input_mut())
            } else {
                slot!(move |p| p.bench.prose[&k].text.input(), move |p| p
                    .bench
                    .prose
                    .get_mut(&id)
                    .unwrap()
                    .text
                    .input_mut())
            }
        },
        _ => {
            let field = attr("data-field")?;
            let i = buttons::LABELS.iter().position(|name| *name == field)?;
            runner.state().bench.buttons.as_ref()?;
            slot!(
                move |p| &p.bench.buttons.as_ref().unwrap().fields[i],
                move |p| &mut p.bench.buttons.as_mut().unwrap().fields[i]
            )
        },
    }
}
