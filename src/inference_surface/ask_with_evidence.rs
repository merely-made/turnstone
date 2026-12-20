use super::*;

pub(super) fn ask_with_evidence(state: &mut AnswerState, _: PointerClick) {
    ask_format(state, true);
}
