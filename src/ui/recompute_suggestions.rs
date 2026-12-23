use super::*;

pub fn recompute_suggestions(
    state: &mut OmnibarState,
    canvas: &Canvas,
    actions: &[(String, crate::action::Action)],
) {
    recompute_suggestions_with_limit(
        state,
        canvas,
        &mut PageSearch::default(),
        actions,
        &[],
        MAX_NODE_MATCHES + 1,
    );
}
