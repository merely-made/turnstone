use super::*;

pub(super) fn joiner_lanes(
    founder: &ServedFounder,
    joiner: &Arc<InMemoryProvider>,
) -> super::super::LiveLanes {
    crate::place::worker::admit_invitation(&founder.guest, &founder.invite, joiner, &settings())
        .expect("the joiner is admitted");
    let (open, _) =
        open_cached_place(&founder.guest, &founder.binding, &shared(joiner), &settings()).unwrap();
    super::super::join_live(
        &open,
        &founder.binding,
        joiner,
        std::slice::from_ref(&founder.ticket),
        None,
        None,
    )
    .expect("the joiner binds its lanes")
}
