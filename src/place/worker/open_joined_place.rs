use super::*;

impl AdmittedPlace {
    pub(crate) fn save_contacts(
        &self,
        directory: &Path,
        invite: &PlaceInviteV1,
    ) -> Result<Vec<String>, String> {
        if self.binding != invite.binding {
            return Err("contact hints belong to another place".into());
        }
        let mut saved = invite.clone();
        saved.rendezvous.clone_from(&self.contacts);
        crate::place::rendezvous::save_admitted_rendezvous(directory, &saved)?;
        Ok(saved.dialable().map(|entry| entry.hint.clone()).collect())
    }
}

pub(super) fn open_joined_place(
    directory: &Path,
    invite: &PlaceInviteV1,
    identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
    settings: &PlaceWorkerSettings,
    watch: (Emitter<Update>, SessionId, u64),
) -> Result<(PlaceBindingV1, OpenPlace, OfflinePlaceSnapshot), String> {
    let admitted = admit_invitation(directory, invite, identity, settings)?;
    let tickets = admitted.save_contacts(directory, invite)?;
    let binding = admitted.binding;
    let (mut opened, snapshot) = open_cached_place(directory, &binding, identity, settings)?;
    if !tickets.is_empty() {
        opened.lanes = Some(crate::place::lanes::join_live(
            &opened,
            &binding,
            identity,
            &tickets,
            settings.projection_setup(&binding, identity)?,
            Some(watch),
        )?);
    }
    Ok((binding, opened, snapshot))
}
