use super::*;
use crate::web_tree::{reading, scope_navigation};
use graphshell::forme_workspace::named::{restore, save_catalog};
use turnstone::panes::{
    WorkspaceRecord,
    named::{self, Command, Editor, Outcome, history},
};

#[derive(Default)]
pub(super) struct State {
    editor: Editor,
    writing_catalog: bool,
    previous_frame: Option<WorkspaceRecord>,
}

pub(in crate::web_tree) fn controls(page: &TreePage) -> Option<Child> {
    let pane = page.forme.as_ref()?;
    let key = pane.stage.key.as_ref()?;
    let saved = pane.session.committed().preferences.named_layouts.get(key);
    let props = pane
        .named
        .editor
        .controls(saved, page.product.as_ref()?.project.as_ref()?);
    let owner = Rc::downgrade(&pane.completed);
    Some(named::view(props, move |page: &mut TreePage, command| {
        if let Some(pane) = &page.forme
            && owner.ptr_eq(&Rc::downgrade(&pane.completed))
        {
            if let Err(message) = dispatch(page, Request::Edit(command))
                && let Some(pane) = &mut page.forme
            {
                pane.named.editor.notice(message);
            }
            page.shared.dirty.set(true);
        }
    }))
}

enum Request {
    Edit(Command),
    Traverse(bool, usize),
}

pub(in crate::web_tree) fn traverse(page: &mut TreePage, forward: bool, distance: usize) {
    if let Err(message) = dispatch(page, Request::Traverse(forward, distance))
        && let Some(pane) = &mut page.forme
    {
        pane.named.editor.notice(message.clone());
        pane.status = message;
    }
    page.shared.dirty.set(true);
}

fn dispatch(page: &mut TreePage, request: Request) -> Result<(), String> {
    let navigation = scope_navigation::copy_scope(page);
    let pane = page.forme.as_mut().ok_or("Workbench is unavailable")?;
    let product = page.product.as_ref().ok_or("No active project")?;
    let app = product.project.as_ref().ok_or("No active project")?;
    let key = app.workspace_key();
    if pane.stage.key.as_ref() != Some(&key)
        || product.actual_session() != Some(pane.model().document.graph_id)
    {
        return Err("The active workspace changed".into());
    }
    if pane.backend.is_read_only() {
        return Err("Named arrangements cannot be changed in a read-only session".into());
    }
    if !pane.available() || pane.stage.pending() || product.selection_locked() {
        return Err("Wait for the current workspace save to finish".into());
    }
    if pane.session.editing() || pane.previewing() || pane.drag.is_some() || pane.moving.is_some() {
        return Err("Apply or discard the reading layout draft first".into());
    }
    if pane.stage.detached.is_some()
        && matches!(
            &request,
            Request::Edit(Command::Open(_)) | Request::Traverse(..)
        )
    {
        return Err("Return the detached pane before reopening an arrangement".into());
    }
    let present = page
        .shared
        .canvas
        .borrow()
        .graph()
        .nodes()
        .map(|(_, node)| node.id)
        .collect();
    let workspace = pane.session.committed();
    let saved = workspace.preferences.named_layouts.get(&key);
    let context = named::Workspace {
        app,
        graph: pane.stage.owner,
        frame: &pane.stage.record,
        reading: &workspace.layout(),
        present: &present,
        live_documents: None,
    };
    let preferred = workspace.preferences.focused_reading;
    let command = match request {
        Request::Traverse(forward, distance) => {
            let (navigation, value) = history::menu::destination(
                navigation, &workspace.preferences.arrangement_crossings, forward, distance,
            )?;
            let (layout, focus) = context.traverse(value, forward)?;
            return open(page, &key, layout, focus, Transition::Step(Box::new(navigation)));
        },
        Request::Edit(command) => command,
    };
    match pane
        .named
        .editor
        .command(command.clone(), saved, context.clone())?
    {
        Outcome::Changed => {},
        Outcome::Save(catalog) => {
            let update = save_catalog(&pane.session, &key, catalog);
            pane.named.writing_catalog = true;
            pane.save(update);
            if !pane.saving {
                pane.finish_named_write(&Err(pane.status.clone()));
            }
        },
        Outcome::Open(layout) => {
            let Command::Open(name) = command else {
                return Err("Missing arrangement name".into());
            };
            let value = context.crossing(name, &layout, preferred)?;
            open(page, &key, *layout, preferred, Transition::Open(value))?;
        },
    }
    Ok(())
}

enum Transition {
    Open(serde_json::Value),
    Step(Box<graphshell::scope_policy::ScopeNavigation<tabard::ReadingAnchor>>),
}

fn open(
    page: &mut TreePage,
    key: &str,
    layout: named::Restored,
    preferred: Option<Uuid>,
    mut transition: Transition,
) -> Result<(), String> {
    let named::Restored { frame, reading, .. } = layout;
    let saved = serde_json::to_value(&frame).map_err(|e| e.to_string())?;
    let (anchors, trail) = reading::capture_progress(page);
    let origin = scope_navigation::capture(page).ok_or("No active workspace")?;
    let scope = match &mut transition {
        Transition::Step(saved) => std::mem::take(&mut **saved),
        Transition::Open(_) => {
            let mut scope = scope_navigation::copy_scope(page);
            scope.capture(origin.clone());
            scope
        },
    };
    let pane = page.forme.as_mut().ok_or("Workbench is unavailable")?;
    let update = pane.session.personal_edit(|workspace| {
        workspace.preferences.reading_anchors = anchors;
        workspace.preferences.reading_trail = trail;
        workspace.preferences.scope_navigation = scope;
        restore(
            workspace,
            key,
            saved,
            frame.reading_active(),
            &reading,
            preferred,
        )?;
        if let Transition::Open(value) = transition {
            let prefs = &mut workspace.preferences;
            let destination = prefs
                .scope_navigation
                .current()
                .cloned()
                .ok_or("Missing arrangement destination")?;
            let (navigation, index) = history::append(
                std::mem::take(&mut prefs.scope_navigation),
                origin,
                destination,
            )?;
            prefs.scope_navigation = navigation;
            prefs.arrangement_crossings.insert(index, value);
        }
        Ok(())
    })?;
    pane.named.previous_frame = Some(std::mem::replace(&mut pane.stage.record, frame));
    pane.save(update);
    scope_navigation::adopt_reading_scope(page);
    changed(page);
    Ok(())
}

impl Pane {
    pub(super) fn finish_named_write(&mut self, result: &Result<(), String>) -> bool {
        if std::mem::take(&mut self.named.writing_catalog) {
            self.retry = None;
            self.status.clear();
            self.named.editor.finish_save(result.clone());
            return true;
        }
        if result.is_ok() {
            self.named.previous_frame = None;
        }
        false
    }
}

pub(super) fn discard_personal(page: &mut TreePage) {
    let Some(pane) = page.forme.as_mut().filter(|pane| !pane.saving) else {
        return;
    };
    if let Err(error) = pane.session.discard() {
        pane.status = error;
    } else {
        pane.retry = None;
        pane.status = "Unsaved change discarded".into();
        if let Some(frame) = pane.named.previous_frame.take() {
            pane.stage.record = frame;
            pane.stage.dirty = false;
            scope_navigation::adopt_reading_scope(page);
        }
    }
    changed(page);
}
