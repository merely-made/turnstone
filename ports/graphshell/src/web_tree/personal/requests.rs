use super::*;
use crate::controls::{subjects::*, workflows::*};
use turnstone::panes::{PaneContent, RailCommand};
pub(super) fn samples(p: &TreePage) -> Sources {
    let mut sources = Sources::default();
    if let Some(editor) = &p.forme {
        let record = &editor.stage.record;
        for (id, content, _) in record.layout.iter_leaves() {
            let mut source = Source {
                pane: id.0.to_string(),
                name: content.display_label().into(),
                ..Default::default()
            };
            match content {
                PaneContent::Orrery => {
                    source.subject = format!("{}-{}", editor.model().document.graph_id, id.0);
                    source.selection =
                        Some(p.shared.canvas.borrow().selected_members().len() as u32);
                },
                PaneContent::Workbench => {
                    let model = editor.current();
                    let Some(focus) = model.preferences.focused_reading else {
                        continue;
                    };
                    // The outer pane follows Read. Each inner showing also has an
                    // address that survives focus moving between split stacks.
                    // Never use a stack index: resizing and dragging reorder them.
                    for slot in model.layout().slot_views() {
                        let Some(&access) = slot.members.get(slot.active) else {
                            continue;
                        };
                        let mut tile = Source {
                            pane: format!("{access}/{}", id.0),
                            name: "Read view".into(),
                            ..Default::default()
                        };
                        publish(p, &mut tile, access);
                        sources.rows.push(tile);
                    }
                    publish(p, &mut source, focus);
                },
                _ => continue,
            }
            if id == record.current || sources.active.is_empty() {
                sources.active = source.pane.clone()
            }
            sources.rows.push(source)
        }
    }
    sources
}
fn publish(p: &TreePage, source: &mut Source, member: uuid::Uuid) {
    let document = forme::document(p, member);
    source.subject = format!("{document}/{member}");
    if let Some(showing) = reading::zoom::Showing::get(p, member) {
        source.witness = Some((showing.key, showing.instance));
        source.zoom = showing.scale(p).map(|z| (z * 100.).round() as u32);
        if let Some(slot) = showing.slot(p) {
            let title = slot.borrow().source().title.clone();
            if !title.is_empty() {
                source.name = format!("{} · {title}", source.name);
            }
        }
    }
}
pub(super) fn refresh(p: &TreePage) {
    let rows = samples(p);
    p.bench.personal.desk(|d| d.sources = rows);
}
pub(super) fn rail_id(action: RailCommand) -> String {
    match action {
        RailCommand::Pane(role) => format!("activity:{role}"),
        RailCommand::Search => "activity:search".into(),
        RailCommand::Tabs => "activity:tabs".into(),
        RailCommand::Fit => "activity:fit".into(),
    }
}
pub(super) fn rail(p: &TreePage, id: &str) -> Option<RailCommand> {
    let project = p.product.as_ref()?.project.as_ref()?;
    turnstone::panes::activity_entries(project)
        .into_iter()
        .find(|v| rail_id(v.command) == id)
        .map(|v| v.command)
}
pub(super) fn bound<'a>(
    p: &TreePage,
    id: &'a str,
) -> Option<(&'a str, Option<reading::zoom::Showing>)> {
    let l = p.bench.personal.library();
    let live = samples(p);
    let (cmd, source) = l.resolve_bound(id, &live)?;
    if cmd.starts_with("bound:") || cmd.starts_with("circuit:") {
        return None;
    }
    if reading::zoom::handles(cmd) || notebook::handles(cmd) {
        let access = source.subject.split_once('/')?.1.parse().ok()?;
        let target = reading::zoom::Showing::get(p, access)?;
        return (source.subject == target.subject()).then_some((cmd, Some(target)));
    }
    if cmd == "ui:customize" || dispatch::published(cmd) && !cmd.starts_with("workflow:") {
        return Some((cmd, None));
    }
    if cmd == "activity:fit" || super::super::controls::named_command(cmd).is_some() {
        return source.selection.is_some().then_some((cmd, None));
    }
    (p.forme.as_ref()?.stage.record.current.0.to_string() == source.pane).then_some((cmd, None))
}
impl TreePage {
    pub(super) fn workflow_request(&mut self, id: &str) -> Result<(), String> {
        let personal = self.bench.personal.clone();
        let l = personal.library();
        let mut run = if let Some(key) = id
            .strip_prefix("workflow:")
            .or_else(|| id.strip_prefix("circuit:start:"))
        {
            if id.starts_with("circuit:") && personal.desk(|d| d.paused.is_some()) {
                return Err("Resume or cancel the paused run".into());
            }
            if !dispatch::allowed(self, &format!("workflow:{key}")) {
                return Err("Workflow unavailable".into());
            }
            Run::start(&l, key, samples(self))?
        } else {
            personal.desk(|d| d.continuation(id))?
        };
        if id == "circuit:cancel" {
            run.stop("Cancelled".into())
        } else {
            run.admit(|cmd| {
                if !dispatch::allowed(self, cmd) {
                    return None;
                }
                if cmd.starts_with("personal-") {
                    let script = crate::controls::scripts::Script::read(&personal, cmd).ok()?;
                    return serde_json::to_string(&script).ok();
                }
                Some(String::new())
            })
        }
        if !id.starts_with("circuit:start:") {
            while !run.done() {
                run.advance(|cmd| self.resolve_control(cmd));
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
    }
}
