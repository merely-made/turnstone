use super::*;

pub(super) fn member_of(
    app: &App,
    subject: Subject,
    scoped_reads: &[(servitor::Cap, Mode)],
) -> Option<uuid::Uuid> {
    let members: Vec<_> = app
        .denizens
        .residents
        .iter()
        .filter(|(_, resident)| resident.subject == subject)
        .map(|(member, _)| *member)
        .collect();
    let readable = app
        .denizens
        .authority
        .covers(subject, &crate::denizen::read_cap(), Mode::Read)
        && scoped_reads
            .iter()
            .all(|(cap, mode)| app.denizens.authority.covers(subject, cap, *mode));
    if members.len() != 1 || !readable {
        tracing::warn!(
            subject = %subject.to_hex(),
            count = members.len(),
            "behavior subject routing or live read authority refused"
        );
        return None;
    }
    members.into_iter().next()
}
