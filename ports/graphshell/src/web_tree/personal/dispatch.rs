//! All placements resolve the current offer. Script output is data until
//! the whole batch passes the same per-command checks as a direct action.
use super::*;
use crate::controls::{chords::KeyChord, scripts::Script};
use cambium::{catalogue::ids, scope_navigation::ScopeCommand};
use cambium_rootstock::{Key, NamedKey};
use turnstone::panes::{RailCommand, kind, named::history::menu::Direction};

pub(super) const LOCAL: [(&str, &str); 5] = [
    (ids::NAV_BACK, "Back"),
    (ids::NAV_FORWARD, "Forward"),
    ("nav:back-history", "Back history"),
    ("nav:forward-history", "Forward history"),
    ("ui:customize", "Customize buttons"),
];

pub(in crate::web_tree) fn handles(id: &str) -> bool {
    reading::zoom::handles(id)
        || notebook::handles(id)
        || id.starts_with("activity:")
        || published(id)
        || id.starts_with("personal-")
        || LOCAL.iter().any(|(key, _)| *key == id)
}
pub(in crate::web_tree) fn published(id: &str) -> bool {
    [
        "pane-open:turnstone.",
        "pane-beside:turnstone.",
        "pane-window:turnstone.",
        "workflow:",
    ]
    .iter()
    .any(|p| id.starts_with(p))
}
pub(super) fn allowed(p: &TreePage, id: &str) -> bool {
    if p.bench.personal.library().check_operation(id).is_err() { return false; }
    if id.starts_with("bound:") {
        return requests::bound(p, id).is_some_and(|(cmd, target)| offered(p, cmd, target));
    }
    offered(p, id, None)
}
fn offered(p: &TreePage, id: &str, target: Option<reading::zoom::Showing>) -> bool {
    p.bench.personal.library().check_operation(id).is_ok()
        && !p.shared.remote_is_shown()
        && SavedProduct::control_offered(p, id)
        && (!reading::zoom::handles(id)
            || target
                .or_else(|| reading::zoom::Showing::current(p))
                .is_some())
        && (!notebook::handles(id) || notebook::allowed(p, id))
}

// Intercept before field editing, including when focus is on the rail,
// rather than depending on whether the graph leaf gets a key event.
pub(in crate::web_tree) fn shortcut(
    runner: &mut cambium_rootstock::Runner<TreePage, Logic, Child>,
    event: &cambium_rootstock::KeyPress,
) -> bool {
    let p = runner.state();
    if !instrument::enabled(p) || blocks_active(p) {
        return false;
    }
    let m = event.modifiers;
    if matches!(event.key, Key::Named(NamedKey::ContextMenu))
        || m.shift && matches!(event.key, Key::Named(NamedKey::F10))
    {
        let secondary = {
            let handle = runner.dom();
            let dom = handle.borrow();
            runner
                .focus()
                .and_then(|node| {
                    dom.attribute(
                        node,
                        &Namespace::default(),
                        &LocalName::from("data-secondary"),
                    )
                })
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
        };
        if let Some(id) = secondary {
            if !event.repeat {
                runner.update(|p| {
                    p.invoke_control(&id);
                });
            }
            return true;
        }
    }
    if !cfg!(feature = "page-controls")
        && (m.ctrl || m.meta)
        && !m.alt
        && !m.shift
        && matches!(&event.key,Key::Character(k) if k.eq_ignore_ascii_case("k"))
    {
        if !event.repeat {
            runner.update(commands::open_keyboard);
        }
        return true;
    }
    if !m.ctrl && !m.meta && !m.alt && !matches!(event.key, Key::Named(_)) {
        return false;
    }
    let mut key = match &event.key {
        Key::Character(c) => c.to_lowercase(),
        Key::Named(k) => format!("{k:?}")
            .to_lowercase()
            .trim_start_matches("arrow")
            .to_string(),
        _ => return false,
    };
    for (on, prefix) in [
        (m.ctrl || m.meta, "ctrl+"),
        (m.alt, "alt+"),
        (m.shift, "shift+"),
    ] {
        if on {
            key.insert_str(0, prefix);
        }
    }
    if let Some(key) = KeyChord::parse(&key) {
        requests::refresh(p);
        let library = p.bench.personal.presented();
        if let Some(found) = library
            .definitions
            .values()
            .flat_map(|g| &g.members)
            .map(|m| &m.binding)
            .chain([&library.compass.back, &library.compass.forward])
            .find(|b| KeyChord::parse(&b.shortcut) == Some(key))
        {
            if !event.repeat {
                runner.update(|p| {
                    p.invoke_control(&found.command);
                });
            }
            return true;
        }
    }
    // An explicitly assigned shortcut takes precedence over the defaults.
    if (m.ctrl || m.meta)
        && !m.alt
        && let Key::Character(c) = &event.key
    {
        let id = match c.as_str() {
            "+" | "=" => "page:zoom-in",
            "-" | "_" => "page:zoom-out",
            "0" => "page:zoom-reset",
            _ => return false,
        };
        if allowed(p, id) {
            runner.update(|p| {
                p.invoke_control(id);
            });
            return true;
        }
    }
    false
}

impl TreePage {
    pub(in crate::web_tree) fn invoke_control(&mut self, id: &str) -> bool {
        let result = self.resolve_control_from(id, true);
        self.shared.dirty.set(true);
        if let Err(reason) = result {
            self.bench.message = reason.clone();
            if let Some(p) = &mut self.product {
                p.status = reason;
            }
            return false;
        }
        true
    }
    pub(super) fn resolve_control(&mut self, id: &str) -> Result<(), String> {
        self.resolve_control_from(id, false)
    }
    fn resolve_control_from(&mut self, id: &str, direct: bool) -> Result<(), String> {
        self.bench.personal.library().check_operation(id)?;
        if id.starts_with("circuit:") || id.starts_with("workflow:") {
            return self.workflow_request(id);
        }
        if id.starts_with("bound:") {
            let (cmd, target) = requests::bound(self, id).ok_or("Target changed or unavailable")?;
            return if let Some(showing) = target {
                self.dispatch_to(cmd, Some(showing), direct)
            } else {
                self.resolve_control_from(cmd, direct)
            };
        }
        if !allowed(self, id) {
            return Err(format!("Unavailable command: {id}"));
        }
        if !id.starts_with("personal-") {
            return self.dispatch_to(id, None, direct);
        }
        let script = Script::read(&self.bench.personal, id)?;
        // CommandContext v1, without linking the filesystem pack host into Wasm.
        use script_engine_api::ScriptValue as V;
        let mut focus =
            std::collections::BTreeMap::from([("kind".into(), V::Str("workspace".into()))]);
        if let Some(id) = scope_navigation::owner(self) {
            focus.insert("target".into(), V::Str(id.to_string()));
        }
        let selected = self
            .shared
            .canvas
            .borrow()
            .selected_members()
            .iter()
            .map(|id| V::Str(id.to_string()))
            .collect();
        let context = V::Map(std::collections::BTreeMap::from([
            ("version".into(), V::Int(1)),
            ("selection".into(), V::List(selected)),
            ("focus".into(), V::Map(focus)),
            ("arguments".into(), V::Map(Default::default())),
            ("extensions".into(), V::Map(Default::default())),
        ]));
        use turnstone::controls::page_zoom;
        let mut catalog = self.product.as_ref().ok_or("Workspace closed")?.control_catalog().clone();
        if allowed(self, "page:zoom-reset") {
            Script::offer_zoom(&mut catalog);
        }
        let calls = script_didge::collect_invocations_with_context(
            &script.program(),
            &catalog,
            "turnstone.command.v1",
            script_didge::Budget::Steps(script_didge::DEFAULT_MAX_OPS),
            Default::default(),
            &context,
        )?;
        for call in &calls {
            let zoom = page_zoom::argument(&call.id, &call.arguments)?.is_some();
            if call.id.starts_with("personal-")
                || call.id.starts_with("workflow:")
                || !script.grants.split_whitespace().any(|g| g == call.id)
                || !allowed(self, if zoom { "page:zoom-reset" } else { &call.id })
            {
                return Err(format!("Command not granted or unavailable: {}", call.id));
            }
        }
        for (i, call) in calls.iter().enumerate() {
            let result = if let Some(stop) = page_zoom::argument(&call.id, &call.arguments)? {
                reading::zoom::Showing::current(self).filter(|_| allowed(self, "page:zoom-reset"))
                    .ok_or_else(|| "Page zoom no longer offered".to_string())
                    .and_then(|target| reading::zoom::set(self, target, page_zoom::PAGE_ZOOM_LADDER[stop]))
            } else {
                self.dispatch_to(&call.id, None, false)
            };
            if let Err(reason) = result {
                return Err(format!("Stopped after {i} commands: {reason}"));
            }
        }
        Ok(())
    }

    fn dispatch_to(
        &mut self,
        id: &str,
        target: Option<reading::zoom::Showing>,
        direct: bool,
    ) -> Result<(), String> {
        if !offered(self, id, target) {
            return Err(format!("Unavailable command: {id}"));
        }
        if reading::zoom::handles(id) {
            return reading::zoom::run(
                self,
                id,
                target.or_else(|| reading::zoom::Showing::current(self)),
            );
        }
        if notebook::handles(id) {
            return notebook::run_at(self, id, target, direct);
        }
        if let Some(action) = requests::rail(self, id) {
            stage::command(self, action);
            return Ok(());
        }
        if let Some((role, placement)) = self.bench.personal.library().view_command(id) {
            stage::place_view(self, role, placement);
            return Ok(());
        }
        match id {
            "ui:customize" => {
                stage::command(self, RailCommand::Pane(kind::SETTINGS));
                buttons::start(self, "");
            },
            ids::NAV_BACK | ids::NAV_FORWARD => {
                let d = if id == ids::NAV_BACK {
                    Direction::Back
                } else {
                    Direction::Forward
                };
                scope_navigation::command(self, ScopeCommand::Navigate(d.scope()));
            },
            "nav:back-history" | "nav:forward-history" => scope_navigation::history_menu::open(
                self,
                if id == "nav:back-history" {
                    Direction::Back
                } else {
                    Direction::Forward
                },
            ),
            _ => {
                if !self.command(id) {
                    return Err(format!("Command refused: {id}"));
                }
                if let Some(p) = &mut self.product
                    && super::super::controls::named_command(id).is_none()
                    && !matches!(id, "forme:peek" | "forme:enter" | connection::SHOW_SELECTED)
                {
                    p.persist_operation();
                }
            },
        }
        Ok(())
    }
}
