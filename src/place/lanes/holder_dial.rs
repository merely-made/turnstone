use super::*;

pub(crate) fn holder_dial(
    lanes: &LiveLanes,
    holder_ticket: &str,
    grant: &[u8],
    identity: &dyn PlaceIdentity,
    nonce: [u8; 32],
) -> Result<HolderDial, String> {
    let moot = lanes.moot;
    let grant = crate::place::projection_host::decode_grant(grant)?;
    let parent = &grant.certificate;
    if grant.check().is_err()
        || parent.parent != DelegationParent::Root(crate::place::worker::root_grant_id(moot))
        || parent.remaining_delegation_depth != 1
        || parent.scope != projection_scope(moot)
    {
        return Err("projection grant is invalid for this place".into());
    }
    if parent.subject != identity.persona_public_key().to_bytes() {
        return Err("projection grant names another subject".to_string());
    }

    let carrier = identity.carrier(&transport_label(moot))?;
    let visitor = identity::InMemoryProvider::from_seed(carrier.to_seed());
    let subject = visitor.master_public_key().to_bytes();

    use gemot::moot::delegation::MootDelegationEvent;
    let signer = PlaceSigner::new(identity, moot)?;
    let event = MootDelegationEvent::issue_as(
        &signer,
        DelegationCertificate::new(
            DelegationParent::Certificate(parent.id()),
            stickleback::WriterKey::public_key(&signer),
            subject,
            projection_scope(moot),
            parent.not_before_ms,
            parent.not_before_ms,
            parent.expires_at_ms,
            0,
            *blake3::hash(&[&parent.nonce[..], &subject[..]].concat()).as_bytes(),
        ),
    )
    .map_err(|error| format!("issue the place-transport leaf: {error}"))?;

    let MootDelegationEvent::Issued(leaf) = event else {
        return Err("the place writer did not grant a transport leaf".into());
    };
    let proof = VisitProof::new(lanes.directory.clone(), moot, parent, &leaf.certificate);
    let runtime = lanes._runtime.as_ref().expect("lane runtime is present");
    let transport = Arc::clone(&lanes._transport);
    let local_peer = transport.local_peer_id();
    if local_peer.to_bytes() != subject {
        return Err("the place carrier does not belong to this machine".into());
    }
    let hello = open_session(
        &visitor,
        NetworkId(moot),
        projection_profile(),
        TrafficClass::Interactive,
        nonce,
        &projection_binding(local_peer),
        vec![grant, leaf],
    )
    .map_err(|error| format!("sign the projection hello: {error}"))?;

    Ok(HolderDial {
        transport,
        handle: runtime.handle().clone(),
        hello,
        ticket: holder_ticket.to_string(),
        proof,
        holder: None,
    })
}
