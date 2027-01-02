//! Bind to a live occurrence, not to whichever pane most recently got focus.
use super::{places, subjects::*, workflows::*};
use crate::{
    action::Effect,
    action::{Action, PageZoomAsk, PageZoomTarget},
    app::App,
    panes::{PaneContent, PaneId},
};

impl App {
    pub(crate) fn control_sources(&self) -> Sources {
        let mut list = Sources::default();
        for (pane, content, graph) in self
            .frisket
            .iter_leaves()
            .chain(self.lenses.iter().flatten().flat_map(|l| l.iter_leaves()))
        {
            let id = format!("{}/{}", pane.0, self.session_id.as_uuid());
            let mut source = Source {
                pane: id.clone(),
                name: content.display_label().into(),
                ..Default::default()
            };
            match content {
                PaneContent::Orrery => {
                    source.subject = format!("{}-{}", graph.0, pane.0);
                    source.selection = Some(
                        self.graph_views
                            .selected_members(pane)
                            .unwrap_or_default()
                            .len() as u32,
                    );
                },
                PaneContent::Workbench => {
                    let Some(tile) = self.active_tile(pane) else {
                        continue;
                    };
                    if let Some(workbench) = self.workbench_for_pane(pane) {
                        for slot in workbench.slot_views() {
                            let Some(&view) = slot.members.get(slot.active) else {
                                continue;
                            };
                            let mut showing = Source {
                                pane: format!("{id}/{view}"),
                                name: format!("Read view · {}", &view.to_string()[..8]),
                                ..Default::default()
                            };
                            self.publish_read(&mut showing, pane, view);
                            list.rows.push(showing);
                        }
                    }
                    self.publish_read(&mut source, pane, tile);
                },
                _ => continue,
            }
            if Some(pane) == self.active_pane || list.active.is_empty() {
                list.active = id;
            }
            list.rows.push(source);
        }
        list
    }
    fn publish_read(&self, source: &mut Source, pane: PaneId, view: uuid::Uuid) {
        let target = self.read_target(pane, view);
        let member = self.live_document(target);
        source.subject = format!("{member}/{}", target.id());
        source.zoom = Some((self.page_scale(target.id()) * 100.).round() as u32);
    }

    fn read_source(&self, pane: PaneId, src: &Source) -> Option<crate::reading_view::ReadTarget> {
        src.zoom?;
        let view = src.subject.split_once('/')?.1.parse().ok()?;
        Some(self.read_target(pane, view))
    }

    pub(crate) fn projected_controls(&self) -> std::sync::Arc<super::Library> {
        let sources = self.control_sources();
        self.personal.desk(|d| d.sources = sources);
        self.personal.presented()
    }
    pub(crate) fn targeted(&self, id: &str) -> Option<Action> {
        let library = self.personal.library();
        let sources = self.control_sources();
        let (cmd, src) = library.resolve_bound(id, &sources)?;
        let pane = PaneId(src.pane.split_once('/')?.0.parse().ok()?);
        if let Some(ask) = zoom(cmd) {
            let target = self.read_source(pane, src)?;
            return Some(Action::PageZoomSet {
                target: PageZoomTarget {
                    member: self.live_document(target),
                    session: target.id(),
                },
                ask,
            });
        }
        if cmd.starts_with("bound:") || cmd.starts_with("circuit:") {
            return None;
        }
        let action = self.surface_action(cmd)?;
        #[cfg(feature = "authoring")]
        if matches!(&action, Action::ClipToNotebook { .. } | Action::ClipAndLink) {
            let target = self.read_source(pane, src)?;
            crate::app::notebook::Source::from_showing(self, target)?;
            return Some(Action::InvokeNamed(id.into()));
        }
        if matches!(
            action,
            Action::CustomizeControls(_)
                | Action::Activity(..)
                | Action::SaveSession
                | Action::SummonPane(_)
        ) {
            return Some(action);
        }
        if matches!(action, Action::FitView) && src.selection.is_some() {
            return Some(Action::InvokeNamed(id.into()));
        }
        if src.pane == sources.active && self.active_pane == Some(pane) {
            Some(action)
        } else {
            None
        }
    }
    pub(crate) fn dispatch_binding(&mut self, id: &str) -> Option<Vec<Effect>> {
        let action = self.targeted(id)?;
        if matches!(&action, Action::InvokeNamed(cmd) if cmd==id) {
            let lib = self.personal.library();
            let samples = self.control_sources();
            let (cmd, src) = lib.resolve_bound(id, &samples)?;
            let pane = PaneId(src.pane.split_once('/')?.0.parse().ok()?);
            #[cfg(feature = "authoring")]
            if src.zoom.is_some() {
                let target = self.read_source(pane, src)?;
                let source = crate::app::notebook::Source::from_showing(self, target)?;
                let (choose, link) = match self.surface_action(cmd)? {
                    Action::ClipAndLink => (false, true),
                    Action::ClipToNotebook { choose } => (choose, false),
                    _ => return None,
                };
                return Some(self.begin_notebook_from(choose, link, Some(source)));
            }
            if cmd != cambium::catalogue::ids::VIEW_FIT {
                return None;
            }
            self.with_graph_pane(pane, |c| c.fit_visible());
            self.graph_views.request_fit(pane);
            Some(vec![Effect::Redraw])
        } else {
            Some(self.update(action))
        }
    }
    pub(crate) fn workflow_request(&mut self, id: &str) -> Vec<Effect> {
        let mut out = vec![Effect::Redraw];
        let personal = self.personal.clone();
        let lib = personal.library();
        let result = (|| -> Result<(), String> {
            if !places::admitted(&self.project) {
                return Err("Workflow unavailable".into());
            }
            let mut run = if let Some(key) = id
                .strip_prefix("workflow:")
                .or_else(|| id.strip_prefix("circuit:start:"))
            {
                if id.starts_with("circuit:") && personal.desk(|d| d.paused.is_some()) {
                    return Err("Resume or cancel the paused run".into());
                }
                Run::start(&lib, key, self.control_sources())?
            } else {
                personal.desk(|d| d.continuation(id))?
            };
            if id == "circuit:cancel" {
                run.stop("Cancelled".into())
            } else {
                run.admit(|cmd| {
                    if let Action::RunPackCommand { id } = self.surface_action(cmd)? {
                        let pack = self.personal.packs()?.rows().into_iter().find(|r| {
                            id.split_once(':').is_some_and(|(owner, _)| owner == r.id)
                                || r.commands
                                    .iter()
                                    .any(|name| name.ends_with(&format!("({id})")))
                        })?;
                        if pack.paused {
                            return None;
                        }
                        return Some(format!("{} {}", pack.digest, pack.grants));
                    }
                    Some(String::new())
                })
            }
            if !id.starts_with("circuit:start:") {
                while !run.done() {
                    run.advance(|cmd| {
                        let action = self
                            .surface_action(cmd)
                            .ok_or_else(|| format!("Unavailable operation {cmd}"))?;
                        self.workflow_dispatch(action, &mut out)
                    });
                    if id == "circuit:step" {
                        break;
                    }
                }
            }
            let status = run.trace.status.clone();
            personal.desk(|d| {
                if run.done() {
                    d.record(run)
                } else {
                    d.paused = Some(run)
                }
            });
            if status.starts_with("Stopped") || status.starts_with("Operation") {
                return Err(status);
            }
            Ok(())
        })();
        if let Err(why) = result {
            self.record_event(crate::observe::AppEvent::PackRefused(why));
        }
        out
    }
}
pub(super) fn zoom(id: &str) -> Option<PageZoomAsk> {
    Some(match id {
        "page:zoom-in" => PageZoomAsk::In,
        "page:zoom-out" => PageZoomAsk::Out,
        "page:zoom-reset" => PageZoomAsk::Reset,
        _ => return None,
    })
}
