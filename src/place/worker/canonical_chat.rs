use super::*;

pub(super) fn canonical_chat(
    projection: &commons::chat::ChatProjection,
) -> Vec<(String, String, String, u64)> {
    let mut rows: Vec<_> = projection
        .messages
        .iter()
        .map(|authored| {
            (
                crate::place::hex32(&authored.operation),
                crate::place::hex32(&authored.author),
                authored.message.body.clone(),
                authored.message.sent_at_ms,
            )
        })
        .collect();
    rows.sort();
    rows
}
