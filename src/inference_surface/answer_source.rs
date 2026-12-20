use super::*;

pub fn answer_source(session: uuid::Uuid) -> PaneSource {
    answer_source_value(AnswerSourceV2 {
        session,
        view: uuid::Uuid::new_v4(),
        chosen: Vec::new(),
    })
}
