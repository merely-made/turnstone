// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! A tile never chooses a Place worker or a session generation. Hold
//! submission only until the next shell turn, then check that both the
//! authority and opening are still current. Drop late replies on retirement.
use super::*;
use crate::{
    panes::SessionId,
    place::{
        PlaceId, PlaceState,
        version::{KeptVersionAction, KeptVersionResult},
        worker::PlaceWorkerCommand,
    },
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opening {
    session: SessionId,
    generation: u64,
    moot: PlaceId,
    epoch: u64,
}
#[derive(Default)]
pub(super) struct Route {
    opening: Option<Opening>,
    commands: Vec<PlaceWorkerCommand>,
}
type Reply = Result<KeptVersionResult, String>;
pub(crate) struct Pending(Receiver<Reply>);
impl Pending {
    pub(crate) fn take(&self) -> Option<Reply> {
        match self.0.try_recv() {
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("The Place or identity changed. Review again.".into()))
            },
            Ok(reply) => Some(reply),
        }
    }
}

impl Bridge {
    pub(crate) fn pump_version_group(
        &self,
        session: SessionId,
        place: &PlaceState,
        port: &crate::place_service::PlacePort,
    ) {
        let Ok(mut inner) = self.0.lock() else { return };
        let current = (|| {
            Some(Opening {
                session,
                generation: place.generation()?,
                moot: place.binding()?.moot,
                epoch: inner.keys.as_ref()?.bound.epoch()?,
            })
        })();
        let queued = std::mem::take(&mut inner.route.commands);
        let same = current.is_some() && inner.route.opening == current;
        inner.route.opening = current;
        drop(inner);
        if same {
            for cmd in queued {
                port.command(cmd);
            }
        }
    }

    pub(crate) fn group_opening(&self) -> Option<Opening> {
        let state = self.0.lock().ok()?;
        let active = state.route.opening?;
        (state.keys.as_ref()?.bound.epoch()? == active.epoch).then_some(active)
    }

    pub(crate) fn group_submit(
        &self,
        opening: Opening,
        moot: PlaceId,
        action: KeptVersionAction,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Pending, String> {
        let mut state = self.0.lock().map_err(err)?;
        if opening.moot != moot
            || state.route.opening != Some(opening)
            || state.keys.as_ref().and_then(|k| k.bound.epoch()) != Some(opening.epoch)
        {
            return Err("Open the selected Place under the same unlocked identity first".into());
        }
        let (reply, receiver) = mpsc::channel();
        state.route.commands.push(PlaceWorkerCommand::KeptVersion {
            session: opening.session,
            generation: opening.generation,
            moot,
            action,
            reply,
            wake: wake.clone(),
        });
        drop(state);
        wake();
        Ok(Pending(receiver))
    }
}
