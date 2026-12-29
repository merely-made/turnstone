use super::*;

pub(super) fn machine_check(place: &MootFile) -> stickleback::PlaceWriterCheck {
    let moot = place.moot_id().0;
    let directory = place.machine_directory().clone();
    stickleback::PlaceWriterCheck::new(move |group, persona, author, _hash| {
        use gemot::moot::directory::Unlisted;
        use stickleback::PlaceWriterStatus::*;
        if group != moot {
            return Refused;
        }
        let Ok(writers) = pollster::block_on(directory.snapshot()) else {
            return AwaitingDocuments;
        };
        match writers.author(persona, author) {
            Ok(_) => Accepted,
            Err(Unlisted::Pending) => AwaitingDocuments,
            Err(_) => Refused,
        }
    })
}

impl PlaceGroup {
    pub(super) fn open(
        directory: &Path,
        identity: &Arc<dyn crate::place::lanes::PlaceIdentity>,
        place: &MootFile,
    ) -> Result<Self, String> {
        let moot = place.moot_id().0;
        let session = load_group_session(directory, identity, moot)?;
        if session.group() != GroupSessionId(moot) {
            return Err("sealed group session addresses another Moot".to_string());
        }
        if session.personae_root() != identity.persona_public_key().to_bytes() {
            return Err("sealed group session belongs to another Personae root".to_string());
        }
        let keys = GroupKeys::from_bytes(&keyring_state(&session)?)
            .map_err(|error| format!("decode group data epochs: {error}"))?;
        let backend = RedbBackend::open(place_store_dir(directory).join(GROUP_KEY_STORE))
            .map_err(|error| format!("open group-key lane: {error}"))?;
        let writer = crate::place::lanes::present(place, identity)?;
        let check = machine_check(place);
        let lane = GroupKeyLane::for_listed(backend, GroupSessionId(moot), writer, check)
            .map_err(|error| format!("bind group-key writer: {error}"))?;
        Ok(Self {
            session,
            keys,
            lane,
            pending: 0,
            refused: 0,
        })
    }

    pub(super) fn copy(&self) -> Result<GroupSession, String> {
        self.session
            .to_bytes()
            .and_then(|bytes| GroupSession::from_bytes(&bytes))
            .map_err(|error| format!("copy group session: {error}"))
    }

    pub(super) fn refresh(&self) -> Result<(), String> {
        self.keys
            .replace_from_bytes(&keyring_state(&self.session)?)
            .map_err(|error| format!("refresh group keys: {error}"))
    }

    pub(super) fn commit(
        &mut self,
        directory: &Path,
        identity: &dyn IdentityProvider,
        next: GroupSession,
        dispatches: &[GroupSessionDispatch],
    ) -> Result<Vec<stickleback::Operation<GroupKeyExt>>, String> {
        save_group_session(directory, identity, &next)?;
        self.session = next;
        self.refresh()?;
        dispatches
            .iter()
            .map(|dispatch| {
                pollster::block_on(self.lane.author_dispatch(dispatch))
                    .map_err(|error| format!("author group-key frame: {error}"))
            })
            .collect()
    }

    pub(crate) fn drain(
        &mut self,
        directory: &Path,
        identity: &dyn IdentityProvider,
    ) -> Result<(), String> {
        let drain = pollster::block_on(self.lane.drain_ready(&mut self.session, |session| {
            save_group_session(directory, identity, session)
        }))
        .map_err(|error| format!("drain group-key lane: {error}"))?;
        for frame in &drain.refused {
            tracing::warn!(reason = %frame.reason, "group-key frame refused");
        }
        self.pending = drain.pending.len();
        self.refused += drain.refused.len();
        self.refresh()
    }
}
