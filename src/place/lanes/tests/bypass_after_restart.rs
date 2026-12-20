use super::*;

pub(super) fn bypass_after_restart(
    founder: &ServedFounder,
    worker: &armillary::ActorHandle<PlaceWorkerCommand>,
    member: &Arc<InMemoryProvider>,
    clock: &crate::place::worker::PlaceWorkerSettings,
    forge: Option<&str>,
    nonce: [u8; 32],
) -> (
    crate::place::worker::OpenPlace,
    super::super::LiveLanes,
    String,
) {
    release(worker);
    let released = Instant::now();
    let deadline = released + Duration::from_secs(30);
    let (mut open, _) = loop {
        match open_cached_place(&founder.guest, &founder.binding, &shared(member), clock) {
            Ok(opened) => {
                eprintln!(
                    "restart: stores reopened {} ms after release",
                    released.elapsed().as_millis()
                );
                break opened;
            },
            Err(error) if error.contains("already open") && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            },
            Err(error) => panic!("reopen the member's stores: {error}"),
        }
    };
    let lanes = super::super::join_live(
        &open,
        &founder.binding,
        member,
        std::slice::from_ref(&founder.ticket),
        None,
        None,
    )
    .expect("the member binds its lanes");
    if let Some(address) = forge {
        let address = address.to_string();
        let operation = pollster::block_on(open.graph.edit(move |log| {
            log.insert_node(
                &Author::new("turnstone"),
                Container::new(address.clone()).with_address(address),
            );
        }))
        .unwrap();
        lanes.publish_graph(operation).unwrap();
    }
    let grant = crate::place::rendezvous::load_projection_grant(&founder.guest)
        .expect("the member still holds its grant");
    let refusal = match super::super::dial_holder(&lanes, &founder.ticket, &grant, member, nonce) {
        Ok(_) => panic!("the door admitted a withdrawn grant"),
        Err(error) => error,
    };
    (open, lanes, refusal)
}
