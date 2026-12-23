use super::*;
use incipit::navigation::{
    NO_RELATIONSHIPS, RELATIONSHIPS_NOUN, RELATIONSHIPS_PAGE_SIZE, relationship_detail,
};

pub(super) fn linked_pages_view(
    pages: &[LinkedPage],
    start: usize,
    question: Option<crate::connection_answer::Command>,
) -> InspectorView {
    let mut children: Vec<InspectorView> = vec![Box::new(
        el("div", format!("Linked pages ({})", pages.len()))
            .attr("class", "detail-section-title")
            .attr("role", "heading"),
    )];
    children.extend(cambium::shell_paged_list(
        RELATIONSHIPS_NOUN,
        NO_RELATIONSHIPS,
        pages,
        start,
        RELATIONSHIPS_PAGE_SIZE,
        |page| {
            let card = page.card.clone();
            cambium::shell_navigation_item(
                page.row.title.clone(),
                relationship_detail(&page.row),
                Default::default(),
                move |_: &mut InspectorState, _| card.clone().map(InspectorIntent::PeekLinkedPage),
            )
        },
        |state: &mut InspectorState, start| {
            state.linked_pages_start = start;
            None::<InspectorIntent>
        },
    ));
    children.extend(question.map(|question| -> InspectorView {
        cambium::shell_control(
            crate::connection_answer::ASK,
            crate::connection_answer::ASK,
            Default::default(),
            move |_: &mut InspectorState, _| InspectorIntent::ShowConnection(question),
        )
    }));
    Box::new(
        el("section", children)
            .attr("class", "detail inspector-linked-pages")
            .attr("style", "display:flex;flex-direction:column;align-items:stretch;")
            .attr("aria-label", "Linked pages"),
    )
}
