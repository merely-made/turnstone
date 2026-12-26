use super::*;
use crate::action::Action;

pub(super) fn view(page: &NotShown) -> WbView {
    let text = |text: &str| el::<_, WorkbenchState, ()>("div", text.to_owned());
    let facts: Vec<_> = page.facts.iter().map(|fact| text(fact)).collect();
    let ways: Vec<_> = page.ways.iter().map(|(way, to)| press(way, to)).collect();
    let heading = text(page.heading)
        .attr("class", "wb-not-shown-heading")
        .attr("role", "alert");
    let facts = el::<_, WorkbenchState, ()>("div", facts).attr("class", "wb-not-shown-facts");
    let ways = el::<_, WorkbenchState, ()>("div", ways).attr("class", "wb-not-shown-ways");
    let class = match page.dangerous {
        true => "wb-not-shown wb-not-shown-danger",
        false => "wb-not-shown",
    };
    Box::new(
        el::<_, WorkbenchState, ()>("div", (heading, facts, ways, page.note.map(text)))
            .attr("class", class)
            .attr("role", "group")
            .attr("aria-label", page.name),
    )
}

fn press(way: &str, to: &Action) -> WbView {
    let to = to.clone();
    Box::new(
        button(way, move |state: &mut WorkbenchState, _: PointerClick| {
            state.read_actions.push(to.clone());
        })
        .attr("class", "setting-apply"),
    )
}
