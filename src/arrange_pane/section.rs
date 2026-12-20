use super::*;

pub(super) fn section(title: &str) -> ArrangeView {
    Box::new(
        el::<_, ArrangeState, ArrangeIntent>("div", title.to_string())
            .attr("class", "list-section-title"),
    )
}
