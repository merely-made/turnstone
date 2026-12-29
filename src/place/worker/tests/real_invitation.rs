use super::*;

pub(super) fn real_invitation(
    founder_dir: &Path,
    binding: &PlaceBindingV1,
    founder: &InMemoryProvider,
    joiner_published_prekey: Vec<u8>,
    joiner_id: [u8; 32],
) -> PlaceInviteV1 {
    let founder_id = founder.master_public_key().to_bytes();
    let stores = place_store_dir(founder_dir);
    std::fs::create_dir_all(&stores).unwrap();
    let moot = pollster::block_on(MootFile::open(
        stores.join("gemot"),
        MootId(binding.moot.0),
        founder_id,
        settings().retention,
    ))
    .unwrap();
    pollster::block_on(moot.found(
        founder.master_keypair().to_seed(),
        None,
        None,
        place_rules(founder_id, binding.moot.0),
        1,
    ))
    .unwrap();
    pollster::block_on(moot.membership_store().author_for_identity(
        founder,
        MootMembershipAction::Create {
            initial_members: vec![MootMember {
                member: founder_id,
                access: MootAccessLevel::Manage,
            }],
        },
    ))
    .unwrap();
    pollster::block_on(moot.membership_store().author_for_identity(
        founder,
        MootMembershipAction::Add {
            member: joiner_id,
            access: MootAccessLevel::Write,
        },
    ))
    .unwrap();

    let mut drop_bytes = Vec::new();
    pollster::block_on(moot.export_plain_drop(
        &mut drop_bytes,
        DropExportProfile::default(),
        DropLimits::default(),
    ))
    .unwrap();
    let membership_heads = pollster::block_on(moot.snapshot())
        .unwrap()
        .membership
        .auth_heads;
    let (joiner_prekey, _) = pollster::block_on(
        moot.machine_directory().take_offer(&joiner_published_prekey)
    ).unwrap();
    let writers = pollster::block_on(moot.machine_directory().snapshot()).unwrap();
    drop(moot);

    let joiner_recipient = joiner_prekey.recipient;
    let (mut founder_group, founder_prekey) =
        GroupSession::new(GroupSessionId(binding.moot.0), founder).unwrap();
    writers.register_seat(&mut founder_group, &joiner_prekey).unwrap();
    founder_group.create(&[]).unwrap();
    let dispatch = founder_group.add(joiner_recipient).unwrap();
    let direct = dispatch.direct_for(joiner_recipient).unwrap();

    PlaceInviteV1 {
        version: PLACE_INVITE_VERSION,
        binding: binding.clone(),
        founder: founder_id,
        inviter: founder_id,
        inviter_prekey: inline_artifact(&founder_prekey.to_bytes().unwrap()),
        governance: inline_artifact(&drop_bytes),
        key_welcome: inline_artifact(&dispatch.control.to_bytes().unwrap()),
        key_direct: inline_artifact(&direct.to_bytes().unwrap()),
        expected_epoch: founder_group
            .current_epoch()
            .expect("adding a member installs an epoch"),
        membership_heads,
        not_after_ms: AUTHORITY_AT_MS + 1_000,
        rendezvous: Vec::new(),
        private_welcome: None,
        projection_grant: None,
    }
}
