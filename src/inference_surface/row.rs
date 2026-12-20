use super::*;

pub(super) fn row(text: impl Into<String>) -> AnswerView {
    Box::new(el::<_, AnswerState, ()>("div", text.into()))
}
