use super::*;

pub(super) fn button(
    label: impl Into<String>,
    callback: impl Fn(&mut AnswerState, PointerClick) + 'static,
) -> AnswerView {
    Box::new(clickable(
        el::<_, AnswerState, ()>("button", label.into()).attr("class", "answer-button"),
        callback,
    ))
}
