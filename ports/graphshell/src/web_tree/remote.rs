use super::*;
use cambium::{DisclosureState, SelectState, button, button_with, disclosure, lens, select};
use cartography::canvas::{BoardFit, BoardText};
use graphshell_client::remote::ActionForm;
use graphshell_client::{ActionDraftSemantics, MountedScene};
use graphshell_host::board::RemoteBoard;

use super::super::web_rtc_link::{self, LiveRemote, RemoteHost};

mod cards;
mod input;
#[cfg(feature = "remote-cards-receipt")]
pub(super) mod cards_receipt;

pub(super) const BOARD_FIT: BoardFit = BoardFit {
    left: 24.0,
    right: 24.0,
    top: 24.0,
    bottom: 24.0,
    frame_edges: true,
    zoom: 1.0,
    pan: (0.0, 0.0),
    card_scale: None,
};
const CHOOSE: &str = "Choose…";

pub(super) struct Sections {
    pub(super) remote: DisclosureState,
    cards: cards::Window,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            remote: DisclosureState::new("tools-remote", "Remote session").expanded(false),
            cards: cards::Window::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Session {
    Local,
    Remote,
}

#[derive(PartialEq)]
pub(super) struct BoardPosition {
    attachment: String,
    epoch: u64,
    revision: u64,
}

pub(super) struct TreeRemote {
    pub(super) reservoir: Option<mere_overmap::route_session::MereRouteSession>,
    pub(super) live: Option<LiveRemote>,
    joining: bool,
    status: String,
    form: ActionForm,
    pub(super) events: Vec<String>,
    pub(super) board: RemoteBoard,
    input: input::BoardNavigation,
    pub(super) text: BoardText,
    pub(super) generation: u64,
    attachment: u64,
    cards: cards::Cache,
    #[cfg(feature = "remote-cards-receipt")]
    fixture: Option<graphshell_client::remote::RemoteSession>,
}

impl TreeRemote {
    pub(super) fn new() -> Self {
        Self {
            reservoir: None,
            live: None,
            joining: false,
            status: "no link".to_string(),
            form: ActionForm::new("Ready"),
            events: Vec::new(),
            input: Default::default(),
            board: RemoteBoard::when_needed(crate::web_physics_worker::transport),
            text: {
                let mut text = BoardText::new();
                text.register_font(include_bytes!("../../web/IBMPlexSans-Regular.ttf").to_vec());
                text
            },
            generation: 0,
            attachment: 0,
            cards: cards::Cache::default(),
            #[cfg(feature = "remote-cards-receipt")]
            fixture: None,
        }
    }

    pub(super) fn pump(&mut self) {
        if let Some(live) = &mut self.live {
            if self.reservoir.is_none() && !live.session.in_flight() {
                if let Some(descriptor) = live
                    .session
                    .driver()
                    .core()
                    .map(|core| core.descriptor())
                    .filter(|descriptor| mere_overmap::route::requests(descriptor).is_some())
                {
                    match mere_overmap::route_session::MereRouteSession::from_descriptor(
                        descriptor.clone(),
                        live.session.profile().clone(),
                        "graphshell",
                    ) {
                        Ok(session) => self.reservoir = Some(session),
                        Err(reason) => live.session.fail(reason),
                    }
                }
            }
            if let Some(session) = &mut self.reservoir {
                if let Err(reason) = live.send_items(session.take_outgoing()) {
                    session.fail(reason);
                }
            } else {
                live.flush();
            }
            self.events.extend(live.session.take_events());
        }
        self.generation = self.generation.wrapping_add(1);
    }

    pub(super) fn form(&self) -> &ActionForm {
        self.live
            .as_ref()
            .map_or(&self.form, |live| &live.session.form)
    }

    pub(super) fn form_mut(&mut self) -> &mut ActionForm {
        match &mut self.live {
            Some(live) => &mut live.session.form,
            None => &mut self.form,
        }
    }

    pub(super) fn status(&self) -> &str {
        if let Some(session) = &self.reservoir {
            if let Some(live) = &self.live
                && live.session.in_flight()
            {
                return live.session.status();
            }
            return session.status();
        }
        self.projection_session()
            .map_or(&self.status, |session| session.status())
    }

    pub(super) fn in_flight(&self) -> bool {
        if let Some(session) = &self.reservoir {
            return self.joining
                || self.live.as_ref().map_or_else(
                    || session.in_flight(),
                    |live| session.in_flight_with_transport(&live.session),
                );
        }
        self.joining
            || self
                .live
                .as_ref()
                .is_some_and(|live| live.session.in_flight())
    }

    pub(super) fn mounted(&self) -> Option<&MountedScene> {
        if let Some(session) = &self.reservoir {
            return session.primary();
        }
        self.projection_session()?.mounted()
    }

    fn projection_session(&self) -> Option<&graphshell_client::remote::RemoteSession> {
        #[cfg(feature = "remote-cards-receipt")]
        if let Some(fixture) = &self.fixture {
            return Some(fixture);
        }
        self.live.as_ref().map(|live| &live.session)
    }

    pub(super) fn card_labels(&self) -> Vec<String> {
        if let Some(session) = &self.reservoir {
            return session
                .model()
                .graph
                .nodes
                .iter()
                .map(|node| node.label.clone())
                .collect();
        }
        self.projection_session()
            .map(|session| session.card_labels())
            .unwrap_or_default()
    }

    pub(super) fn card_count(&self) -> usize {
        self.card_rows().len()
    }
    pub(super) fn revision(&self) -> Option<u64> {
        if let Some(session) = &self.reservoir {
            return session.primary().map(|mounted| mounted.scene.revision.0);
        }
        self.projection_session()?.revision()
    }

    pub(super) fn label(&self) -> String {
        if let Some(session) = &self.reservoir {
            return format!("Shared mere · {}", session.model().title);
        }
        let Some(session) = self.projection_session() else {
            return format!("Remote projection · {}", self.status);
        };
        #[cfg(feature = "remote-cards-receipt")]
        if self.fixture.is_some() && cards_receipt::mode() == cards_receipt::Mode::Legacy {
            return session.label();
        }
        match session.mounted() {
            Some(mounted) => format!(
                "Remote projection · {} objects",
                mounted.scene.tables.items.len()
            ),
            None => session.label(),
        }
    }

    fn use_label_updates(&self) -> bool {
        #[cfg(feature = "remote-cards-receipt")]
        if self.fixture.is_some() {
            return cards_receipt::mode() == cards_receipt::Mode::Optimized;
        }
        true
    }

    pub(super) fn actions(&self) -> Vec<chirograph::AdvertisedAction> {
        if self.reservoir.is_some() {
            return Vec::new();
        }
        self.projection_session()
            .map_or_else(Vec::new, |session| self.projected_actions(session))
    }

    pub(super) fn sync_board(
        &mut self,
        stage: Option<cartography::canvas::dynamics_spec::DynamicsSpec>,
        speed: cartography::canvas::Speed,
        size: (u32, u32),
        painted: Option<&BoardPosition>,
    ) -> (Option<BoardPosition>, bool, Option<Vec<(u64, String)>>) {
        if let Some(reservoir) = &self.reservoir {
            let identity = reservoir
                .model()
                .sessions
                .iter()
                .find(|entry| entry.attached)
                .map(|entry| {
                    format!(
                        "resident:{}:{}",
                        entry.id.as_uuid(),
                        reservoir.model().layout
                    )
                });
            self.board
                .sync_reading(reservoir.primary(), self.revision(), identity.as_deref());
            let focus = reservoir.focus_instance();
            if self.input.external_focus.as_ref() != Some(&focus) {
                self.board.set_focus(focus.as_deref());
                self.input.external_focus = Some(focus);
            }
            return (None, false, None);
        }
        let fit = self.board_fit(size);
        let use_updates = self.use_label_updates();
        #[cfg(feature = "remote-cards-receipt")]
        let (fixture, session, stage) = match &self.fixture {
            Some(fixture) => (true, Some(fixture), None),
            None => (false, self.live.as_ref().map(|live| &live.session), stage),
        };
        #[cfg(not(feature = "remote-cards-receipt"))]
        let (session, stage) = (self.live.as_ref().map(|live| &live.session), stage);
        let mounted = session.and_then(|session| session.mounted());
        let position = session.zip(mounted).and_then(|(remote, mounted)| {
            Some(BoardPosition {
                attachment: format!(
                    "live:{}:{}:{}",
                    self.attachment,
                    remote.snapshot_generation(),
                    remote.session()?.0
                ),
                epoch: mounted.scene.epoch.0,
                revision: mounted.scene.revision.0,
            })
        });
        let identity = position
            .as_ref()
            .map(|position| position.attachment.as_str());
        let same_position = position.is_some() && position.as_ref() == painted;
        let mut patched = false;
        let mut title_visible = true;
        let mut labels = None;
        if use_updates
            && let Some(session) = session
            && let Some(mounted) = mounted
            && let Some(update) = session.accepted_label_update()
            && session.session() == Some(&update.session)
        {
            title_visible = self.board.title_change_visible(update, size.0, size.1, fit);
            patched = self.board.apply_label_changes(mounted, identity, update);
            if patched {
                #[cfg(feature = "remote-cards-receipt")]
                cards_receipt::record(|sample| sample.board_label_patches += 1);
                labels = Some(
                    update
                        .changes
                        .iter()
                        .filter_map(|change| {
                            let card = self.board.drawn_card(change.instance)?;
                            Some((u64::from(change.instance.0), card.labelled()))
                        })
                        .collect(),
                );
            }
        }
        let speed_unchanged = speed == self.board.speed();
        let dynamics_unchanged = speed_unchanged
            && stage
                .as_ref()
                .is_none_or(|stage| stage == self.board.board().stage());
        let unchanged =
            use_updates && (same_position || (patched && !title_visible)) && dynamics_unchanged;
        self.board.sync_scoped(
            mounted,
            session.and_then(|session| session.revision()),
            identity,
            stage.as_ref(),
            speed,
        );
        #[cfg(feature = "remote-cards-receipt")]
        if fixture && ((!same_position && !patched) || !speed_unchanged) {
            self.board.board_mut().halt();
        }
        (position, unchanged, labels.filter(|_| dynamics_unchanged))
    }

    pub(super) fn board_fit(&self, _size: (u32, u32)) -> BoardFit {
        #[cfg(feature = "remote-cards-receipt")]
        if self.fixture.is_some() {
            return cards_receipt::board_fit(&self.board, BOARD_FIT.framing_bounds(), _size);
        }
        self.input.camera.unwrap_or(BOARD_FIT)
    }
}

impl RemoteHost for TreeRemote {
    fn received(&mut self, item: &[u8]) {
        if let Some(session) = &mut self.reservoir {
            session.on_item(item);
        } else if let Some(live) = &mut self.live {
            live.session.on_item(item);
        }
    }
    fn stream_closed(&mut self, reason: Option<String>) {
        if let Some(session) = &mut self.reservoir {
            session.fail(
                reason
                    .clone()
                    .unwrap_or_else(|| "The resident route closed.".into()),
            );
        }
        if let Some(live) = &mut self.live {
            match reason {
                Some(reason) => live.session.link_failed(reason),
                None => live.session.channel_closed(),
            }
        }
    }
    fn rejoined(&mut self) {
        self.cancel_board();
        self.input = Default::default();
        self.attachment = self.attachment.wrapping_add(1);
        self.cards = cards::Cache::default();
        if self.reservoir.take().is_some() {
            if let Some(live) = &mut self.live {
                live.session =
                    graphshell_client::RemoteSession::new(web_rtc_link::remote_profile());
                live.session.joined();
            }
        } else if let Some(live) = &mut self.live {
            live.session.rejoined();
        }
    }
    fn live(&mut self) -> Option<&mut LiveRemote> {
        self.live.as_mut()
    }

    fn adopt(&mut self, mut live: LiveRemote) {
        self.reservoir = None;
        self.cancel_board();
        self.input = Default::default();
        self.attachment = self.attachment.wrapping_add(1);
        self.cards = cards::Cache::default();
        live.session.form = std::mem::take(&mut self.form);
        self.live = Some(live);
        self.joining = false;
    }

    fn pre_join(&mut self, status: &str) {
        self.joining = true;
        self.status = status.to_string();
    }

    fn join_failed(&mut self, error: String) {
        self.joining = false;
        self.status = format!("error: {error}");
        self.form.status = format!("Failed · remote: {error}");
        self.events.push(format!("remote-error {error}"));
    }

    fn changed(&mut self) {
        self.pump();
    }
}

pub(crate) fn connect(signal_url: String, invite: Option<String>) -> Result<(), String> {
    let remote = TREE
        .with(|tree| {
            tree.borrow()
                .as_ref()
                .map(|tree| tree.shared.remote.clone())
        })
        .ok_or("the tree has not booted")?;
    web_rtc_link::connect(remote, signal_url, invite);
    Ok(())
}

#[derive(Default)]
pub(super) struct DraftControls {
    intent: Option<String>,
    pub(super) fields: Vec<SelectState>,
}

impl TreePage {
    fn show(&mut self, session: Session) {
        if session == Session::Local && self.session == Session::Remote {
            self.shared.canvas.borrow_mut().reset_frame_time();
        }
        if session != self.session {
            self.shared.remote.borrow_mut().cancel_board();
        }
        self.session = session;
        if session == Session::Remote {
            self.sections.remote.expanded = true;
        }
        self.shared.remote_shown.set(session == Session::Remote);
        self.shared.dirty.set(true);
    }

    fn with_remote(&mut self, f: impl FnOnce(&mut TreeRemote)) {
        let mut remote = self.shared.remote.borrow_mut();
        f(&mut remote);
        remote.pump();
        let draft = remote.form().draft.as_ref().map(|draft| draft.semantics());
        drop(remote);
        self.sync_draft(draft.as_ref());
    }

    fn sync_draft(&mut self, draft: Option<&ActionDraftSemantics>) {
        let intent = draft.map(|draft| draft.label.clone());
        if intent == self.draft.intent {
            return;
        }
        self.draft.intent = intent;
        self.draft.fields = draft.map_or_else(Vec::new, |draft| {
            draft
                .fields
                .iter()
                .map(|field| SelectState::new(0).with_label(field.label.clone()))
                .collect()
        });
    }

    pub(super) fn invoke(&mut self, index: usize) {
        if self.shared.remote.borrow().reservoir.is_some() {
            return;
        }
        self.with_remote(|remote| match &mut remote.live {
            Some(live) => live.session.invoke_action(index),
            None => remote.form.status = "Failed · no remote link".to_string(),
        });
    }

    fn submit(&mut self) {
        if self.shared.remote.borrow().reservoir.is_some() {
            return;
        }
        let chosen: Vec<usize> = self
            .draft
            .fields
            .iter()
            .map(|field| field.selected)
            .collect();
        self.with_remote(|remote| {
            let Some(live) = &mut remote.live else {
                return;
            };
            let form = &mut live.session.form;
            if let Some(draft) = form.draft.as_ref().map(|draft| draft.semantics()) {
                for (field, selected) in draft.fields.iter().zip(chosen) {
                    if let Some(choice) = selected.checked_sub(1).and_then(|i| field.choices.get(i))
                    {
                        form.choose(&field.name, &choice.value);
                    }
                }
            }
            live.session.submit_draft();
        });
    }

    fn cancel(&mut self) {
        self.with_remote(|remote| {
            let form = remote.form_mut();
            form.close();
            form.status = "Ready".to_string();
        });
    }

    fn disconnect(&mut self) {
        self.with_remote(|remote| {
            if let Err(status) = web_rtc_link::disconnect(remote) {
                remote.form_mut().status = status;
            }
        });
    }

    fn reconnect(&mut self) {
        let state = self.shared.remote.clone();
        self.with_remote(|remote| {
            if let Err(status) = web_rtc_link::reconnect(state, remote) {
                remote.form_mut().status = status;
            }
        });
    }

    fn nudge(&mut self) {
        let state = self.shared.remote.clone();
        self.with_remote(|remote| {
            if let Err(status) = web_rtc_link::nudge(state, remote) {
                remote.form_mut().status = status;
            }
        });
    }
}

mod display;
pub(super) use display::{active_line, board_semantics, run_command, section};
