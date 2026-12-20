use super::*;

#[allow(clippy::too_many_arguments)]
pub fn author_invitation(
    directory: &Path,
    binding: &PlaceBindingV1,
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
    joiner_prekey: &[u8],
    not_after_ms: u64,
    rendezvous: Vec<crate::place::invite::RendezvousV1>,
    projection_grant: Option<SignedDelegationCertificate>,
    settings: &PlaceWorkerSettings,
) -> Result<PlaceInviteV1, String> {
    let moot = pollster::block_on(MootFile::open_existing(
        place_store_dir(directory).join("gemot"),
        MootId(binding.moot.0),
        settings.retention.clone(),
    ))
    .map_err(|error| format!("open Gemot store: {error}"))?;
    let mut group = PlaceGroup::open(directory, identity, binding.moot.0)?;
    author_invitation_with(
        &moot,
        &mut group,
        directory,
        binding,
        identity,
        joiner_prekey,
        not_after_ms,
        rendezvous,
        projection_grant,
    )
    .map(|(invite, _)| invite)
}
