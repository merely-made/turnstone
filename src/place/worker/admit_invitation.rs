use super::*;

pub fn admit_invitation(
    directory: &Path,
    invite: &PlaceInviteV1,
    identity: &dyn IdentityProvider,
    settings: &PlaceWorkerSettings,
) -> Result<AdmittedPlace, String> {
    let store_existed = place_store_dir(directory).exists();
    match admit_inner(directory, invite, identity, settings) {
        Ok(admitted) => Ok(admitted),
        Err(error) => {
            if !store_existed {
                let _ = std::fs::remove_dir_all(place_store_dir(directory));
            }
            Err(error)
        },
    }
}
