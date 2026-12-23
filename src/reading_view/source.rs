use super::ReadTarget;
use crate::action::{Action, Effect};
use crate::app::App;
use crate::application::SourceView;
use crate::content::{FetchedDocument, PageFetchPhase};
use crate::page_source::{Copy, Stamp};
use crate::panes::{PaneContent, PaneId, PaneKindId, kind};
use uuid::Uuid;

#[derive(Debug)]
pub(crate) struct SourceCopy {
    pub address: String,
    pub state: CopyState,
}

#[derive(Debug)]
pub(crate) enum CopyState {
    Wanted,
    Waiting,
    Held(FetchedDocument),
    Failed(String),
}

#[derive(Debug, PartialEq)]
pub(crate) enum SourceState<'a> {
    Wanted,
    Held {
        document: &'a FetchedDocument,
        copy: Copy,
    },
    Local,
    Note(String),
}

impl SourceState<'_> {
    pub(crate) fn stamp(&self, address: &str, view: SourceView) -> Stamp {
        let mut stamp = Stamp {
            address: address.to_owned(),
            copy: None,
            fetched_at_ms: 0,
            size: 0,
            note: None,
            view,
        };
        match self {
            Self::Wanted => {},
            Self::Local => stamp.copy = Some(Copy::Local),
            Self::Note(note) => stamp.note = Some(note.clone()),
            Self::Held { document, copy } => {
                stamp.copy = Some(*copy);
                stamp.fetched_at_ms = document.acquired_at_ms;
                if *copy != Copy::Arriving {
                    stamp.size = document.bytes.len();
                }
            },
        }
        stamp
    }
}

pub(crate) fn source_refusal(address: &str) -> Option<&'static str> {
    (!crate::browse::is_fetchable(address) && !crate::page_source::is_local(address))
        .then_some("This page is made by Turnstone, so it has no source to show")
}

impl App {
    pub(crate) fn is_source(&self, target: ReadTarget) -> bool {
        target
            .view
            .is_some_and(|view| self.reading.sources.contains(&view))
    }

    pub(crate) fn shown_content(&self, target: ReadTarget) -> Uuid {
        if self.is_source(target) {
            target.id()
        } else {
            target.member
        }
    }

    pub(crate) fn focused_source(&self) -> Option<Uuid> {
        self.focused_read_target()
            .filter(|target| self.is_source(*target))
            .and_then(|target| target.view)
    }

    pub(crate) fn focused_page_session(&self, member: Uuid) -> Uuid {
        let session = self.focused_surface_session(member);
        if self.reading.sources.contains(&session) {
            member
        } else {
            session
        }
    }

    pub(crate) fn reading_title(&self, view: Uuid, title: String) -> String {
        if self.reading.sources.contains(&view) {
            format!("Source: {title}")
        } else {
            title
        }
    }

    pub(crate) fn page_address(&self, member: Uuid) -> Option<&str> {
        let graph = self.graph_runtimes.graph_containing_member(member)?;
        let (_, node) = self
            .graph_runtimes
            .canvas(graph)?
            .graph()
            .get_node_by_id(member)?;
        Some(node.url())
    }

    pub(super) fn keep_source_view(&mut self, view: Uuid) {
        if self.reading.sources.len() >= self.reading.limits.remembered_ids {
            let open: std::collections::HashSet<_> = self
                .forme_runtimes
                .iter()
                .flat_map(|runtime| runtime.workbench.open_members())
                .chain(self.reading.active.values().map(|target| target.id()))
                .collect();
            self.reading.sources.retain(|view| open.contains(view));
        }
        self.reading.sources.insert(view);
    }

    pub(crate) fn view_source(&mut self) -> Vec<Effect> {
        let focused = self.focused_read_target();
        if focused.is_some_and(|target| self.is_source(target)) {
            return vec![Effect::Redraw];
        }
        let Some((member, address)) = self.browser_command_target() else {
            self.refuse_workbench("Select a page to view its source".into());
            return vec![Effect::Redraw];
        };
        if let Some(reason) = source_refusal(&address) {
            self.refuse_workbench(reason.into());
            return vec![Effect::Redraw];
        }
        let mut effects = Vec::new();
        let Some(pane) = self.source_pane(focused.map(|target| target.pane), &mut effects) else {
            self.refuse_workbench("There is no reading pane to show the source in".into());
            effects.push(Effect::Redraw);
            return effects;
        };
        let (open, beside) = self
            .workbench_for_pane(pane)
            .map(|workbench| {
                let shows = |view: &Uuid| workbench.document_for_view(*view) == member;
                let open = workbench
                    .open_members()
                    .into_iter()
                    .find(|view| shows(view) && self.reading.sources.contains(view));
                let page = focused
                    .filter(|target| target.pane == pane)
                    .map(|target| target.id())
                    .or_else(|| workbench.view_for_document(member));
                let beside = page.and_then(|page| {
                    workbench.slot_views().find_map(|slot| {
                        let at = slot.members.iter().position(|view| *view == page)?;
                        Some((page, at + 1))
                    })
                });
                (open, beside)
            })
            .unwrap_or_default();
        let view = open.unwrap_or_else(Uuid::new_v4);
        self.keep_source_view(view);
        let target = ReadTarget {
            pane,
            member,
            view: Some(view),
            detached: false,
        };
        match self.show_reading_view(target, beside) {
            Some(shown) => effects.extend(shown),
            None => {
                if open.is_none() {
                    self.reading.sources.remove(&view);
                }
                effects.push(Effect::Redraw);
            },
        }
        effects
    }

    fn source_pane(&mut self, focused: Option<PaneId>, effects: &mut Vec<Effect>) -> Option<PaneId> {
        let from = focused
            .or_else(|| self.focused_graph_pane())
            .unwrap_or_else(|| self.default_graph_pane());
        let pane = match self.reader_pane_for(from) {
            Some(pane) => pane,
            None => {
                effects.extend(self.update(Action::SummonPane(PaneKindId::new(kind::WORKBENCH))));
                self.active_pane
                    .filter(|pane| self.pane_content(*pane) == Some(&PaneContent::Workbench))?
            },
        };
        self.edit_workbench(pane, |workbench| workbench.ensure_tiled())?;
        Some(pane)
    }

    pub(crate) fn source_state(&self, member: Uuid, address: &str) -> SourceState<'_> {
        let hosted = self.node_uses_web_surface(member);
        let held = self.content.fetched(member, address);
        let separate = self
            .content
            .source_copies
            .get(&member)
            .filter(|copy| copy.address == address && (hosted || held.is_none()));
        if let Some(copy) = separate {
            return match &copy.state {
                CopyState::Wanted => SourceState::Wanted,
                CopyState::Waiting => SourceState::Note("Fetching the page's source.".into()),
                CopyState::Held(document) => SourceState::Held {
                    document,
                    copy: Copy::Separate,
                },
                CopyState::Failed(error) => {
                    SourceState::Note(format!("The source could not be fetched: {error}"))
                },
            };
        }
        if let Some(document) = held {
            let copy = match self.content.fetch_phase(member) {
                _ if hosted => Copy::Separate,
                Some(PageFetchPhase::Streaming { .. }) => Copy::Arriving,
                Some(PageFetchPhase::Stopped { received_bytes })
                    if *received_bytes == document.bytes.len() =>
                {
                    Copy::Stopped
                },
                _ => Copy::Page,
            };
            return SourceState::Held { document, copy };
        }
        if crate::page_source::is_local(address) {
            return SourceState::Local;
        }
        if self.content.active_fetch(member).is_some() {
            return SourceState::Note("The page is still loading.".into());
        }
        match source_refusal(address) {
            Some(reason) => SourceState::Note(format!("{reason}.")),
            None => SourceState::Wanted,
        }
    }

    pub(crate) fn refresh_source(&mut self, member: Uuid, view: Uuid) -> bool {
        let Some(address) = self.page_address(member).map(str::to_owned) else {
            return false;
        };
        if !self.node_uses_web_surface(member) && self.content.fetched(member, &address).is_some() {
            return false;
        }
        if crate::page_source::is_local(&address) {
            if let Some(page) = self.content.live_views.get_mut(&view) {
                page.source = None;
            }
        } else {
            self.content.source_copies.insert(
                member,
                SourceCopy {
                    address,
                    state: CopyState::Wanted,
                },
            );
        }
        true
    }

    pub(crate) fn source_fetched(
        &mut self,
        member: Uuid,
        address: &str,
        result: Result<crate::action::FetchedPage, String>,
    ) -> Vec<Effect> {
        let Some(copy) = self.content.source_copies.get_mut(&member).filter(|copy| {
            copy.address == address && matches!(copy.state, CopyState::Waiting)
        }) else {
            return Vec::new();
        };
        copy.state = match result {
            Ok(page) => CopyState::Held(FetchedDocument {
                effective_url: page
                    .http_response
                    .as_ref()
                    .map(|response| response.final_url().to_owned()),
                bytes: page.bytes,
                content_type: page.content_type,
                body: String::new(),
                http_response: None,
                acquired_at_ms: crate::denizen::now_ms(),
            }),
            Err(error) => CopyState::Failed(error),
        };
        vec![Effect::Redraw]
    }
}

#[cfg(test)]
mod tests;
