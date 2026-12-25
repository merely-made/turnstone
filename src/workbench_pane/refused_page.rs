use super::*;
use crate::action::Action;

const HEADING: &str = "Turnstone did not open this page. It is on a list of dangerous sites.";
const ANYWAY: &str =
    "Opened anyway, pages of this host are not stopped again until Turnstone closes.";

pub(super) fn view(refused: &Refused) -> WbView {
    let refusal = &refused.refusal;
    let list = refusal.list.as_deref().unwrap_or("Not named");
    let facts = [
        format!("Address: {}", refusal.address),
        format!("List: {list}"),
        format!("Rule: {}", refusal.rule),
    ];
    let facts: Vec<_> = facts
        .into_iter()
        .map(|fact| el::<_, WorkbenchState, ()>("div", fact))
        .collect();
    let node = refused.node;
    let back = refused.back;
    let back = back.then(|| press("Go back", Action::LeaveRefused(node)));
    let open = press("Open it anyway", Action::OpenRefused(node));
    let heading = el::<_, WorkbenchState, ()>("div", HEADING)
        .attr("class", "wb-refused-heading")
        .attr("role", "alert");
    let controls = el::<_, WorkbenchState, ()>("div", (back, open));
    let controls = controls.attr("class", "wb-refused-controls");
    let anyway = el::<_, WorkbenchState, ()>("div", ANYWAY);
    Box::new(
        el::<_, WorkbenchState, ()>("div", (heading, facts, controls, anyway))
            .attr("class", "wb-refused")
            .attr("role", "group")
            .attr("aria-label", "Page not opened"),
    )
}

fn press(label: &str, action: Action) -> WbView {
    Box::new(
        button(label, move |state: &mut WorkbenchState, _: PointerClick| {
            state.read_actions.push(action.clone());
        })
        .attr("class", "setting-apply"),
    )
}
