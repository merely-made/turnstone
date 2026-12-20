use super::*;

pub(super) fn apply_button(
    label: &'static str,
    intent: impl Fn(&mut ArrangeState) -> Option<ArrangeIntent> + 'static,
) -> ArrangeView {
    Box::new(
        button(label, move |state: &mut ArrangeState, _: PointerClick| {
            intent(state)
        })
        .attr("class", "setting-apply"),
    )
}
