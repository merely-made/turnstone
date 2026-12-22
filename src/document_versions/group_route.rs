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
pub(crate) struct Route {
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
        let epoch = self.history_epoch();
        let Ok(mut route) = self.route.lock() else {
            return;
        };
        let current = (|| {
            Some(Opening {
                session,
                generation: place.generation()?,
                moot: place.binding()?.moot,
                epoch: epoch?,
            })
        })();
        let queued = std::mem::take(&mut route.commands);
        let same = current.is_some() && route.opening == current;
        route.opening = current;
        drop(route);
        if same {
            for cmd in queued {
                port.command(cmd);
            }
        }
    }

    pub(crate) fn group_opening(&self) -> Option<Opening> {
        let active = self.route.lock().ok()?.opening?;
        (self.history_epoch()? == active.epoch).then_some(active)
    }

    /// The unlocked custody generation, absent while locked.
    fn history_epoch(&self) -> Option<u64> {
        Some(self.history_generation()).filter(|epoch| *epoch != 0)
    }

    pub(crate) fn group_submit(
        &self,
        opening: Opening,
        moot: PlaceId,
        action: KeptVersionAction,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Pending, String> {
        let epoch = self.history_epoch();
        let mut route = self.route.lock().map_err(|error| error.to_string())?;
        if opening.moot != moot || route.opening != Some(opening) || epoch != Some(opening.epoch)
        {
            return Err("Open the selected Place under the same unlocked identity first".into());
        }
        let (reply, receiver) = mpsc::channel();
        route.commands.push(PlaceWorkerCommand::KeptVersion {
            session: opening.session,
            generation: opening.generation,
            moot,
            action,
            reply,
            wake: wake.clone(),
        });
        drop(route);
        wake();
        Ok(Pending(receiver))
    }
}
