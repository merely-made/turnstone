use super::content_pool::ContentKey;
use super::effects::{document_facts, replay_retained_page_scale};
use super::{Shell, ShellClock, scripted_webgl, web_link};
use crate::session::site_settings::NewWindows;
use crate::surface::FocusTarget;
use document_session_api::{WindowAnswer, WindowId, WindowRequest, session_engine::OpenedWindow};
use netrender::Scene;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Policy {
    setting: Cell<NewWindows>,
    focused: Cell<bool>,
    link: RefCell<Option<String>>,
}

impl Policy {
    fn answer(&self, request: &WindowRequest) -> WindowAnswer {
        if !self.focused.get() || self.setting.get() == NewWindows::Block {
            return WindowAnswer::Refuse;
        }
        let web = web_link(&request.address);
        if self.setting.get() == NewWindows::Open
            && request.has_activation
            && request.asker.user_activation
            && (web || request.address == "about:blank")
        {
            WindowAnswer::Open
        } else {
            if web && self.link.borrow().is_none() {
                self.link.replace(Some(request.address.clone()));
            }
            WindowAnswer::Refuse
        }
    }
}

fn place(
    app: &mut crate::app::App,
    source: Uuid,
    request: &WindowRequest,
    id: WindowId,
) -> Option<(Uuid, crate::action::Effect)> {
    let graph = app.pane_or_unique_member_graph(source)?;
    let pane = app.graph_pane_for_navigation(graph)?;
    let url = &request.address;
    let node = app.with_graph_pane(pane, |canvas| canvas.follow_link(source, url, true))??;
    app.page_opened(
        node,
        url,
        request.has_opener.then_some((source, true)),
        request.asker.clone(),
    );
    app.page_windows.attach(node, id);
    app.browser.entry(node).content_on = true;
    app.history.visit(url.clone());
    Some((
        node,
        app.graph_snapshot_save_effect(graph)
            .unwrap_or(crate::action::Effect::Redraw),
    ))
}

fn return_target(app: &crate::app::App, child: Uuid, owner: Uuid) -> Option<Uuid> {
    let graph = app.pane_or_unique_member_graph(child)?;
    let pane = app.graph_pane_for_navigation(graph)?;
    if app.graph_pane_focused_member(pane) != Some(child)
        || app.pane_or_unique_member_graph(owner) != Some(graph)
    {
        return None;
    }
    match app.focus {
        FocusTarget::Content { node, .. } if node == child || node == owner => Some(owner),
        FocusTarget::Graph(active) if active == pane => Some(owner),
        _ => None,
    }
}

impl Shell {
    pub(super) fn sync_window_policies(&mut self) {
        let focus = match self.app.focus {
            FocusTarget::Content { node, appearance } => self
                .content_sessions
                .pool
                .placement(&appearance)
                .filter(|p| {
                    p.visible
                        && p.focused
                        && p.content.member() == node
                        && self.content_sessions.pool.focused_content(p.window) == Some(&p.content)
                })
                .map(|p| p.content),
            _ => None,
        };
        let documents = &mut self.content_sessions;
        let policies = &mut documents.window_policies;
        for (key, content) in documents.pool.iter_mut() {
            let Some(controller) = content.document_mut() else {
                continue;
            };
            if !scripted_webgl::is_scripted_engine(controller.engine_id()) {
                continue;
            }
            let id = key.session();
            let identity = controller.session_identity();
            if policies.get(&id).is_none_or(|(old, _)| *old != identity) {
                let state = Rc::new(Policy::default());
                let policy = state.clone();
                controller
                    .session_mut()
                    .set_window_policy(Box::new(move |request| policy.answer(request)));
                policies.insert(id, (identity, state));
            }
            let state = &policies[&id].1;
            state.setting.set(self.app.new_windows(id));
            state.focused.set(focus == Some(*key));
        }
    }

    pub(super) fn receive_windows(&mut self) {
        let mut links = Vec::new();
        let mut opened = Vec::new();
        let mut closed = Vec::new();
        let documents = &mut self.content_sessions;
        for (key, content) in documents.pool.iter_mut() {
            let id = key.session();
            let Some((expected, policy)) = documents.window_policies.get(&id) else {
                continue;
            };
            if content.session_identity() != Some(*expected) {
                continue;
            }
            if let Some(url) = policy.link.take() {
                links.push((id, url));
            }
            let Some(controller) = content.document_mut() else {
                continue;
            };
            let session = controller.session_mut();
            if session.take_window_close_request() {
                closed.push(id);
                continue;
            }
            while let Some(child) = session.take_opened_window() {
                opened.push((*key, *expected, child));
            }
        }
        for id in closed {
            let restore = self
                .content_sessions
                .window_returns
                .get(&id)
                .copied()
                .and_then(|(key, expected)| {
                    let parent = self.content_sessions.pool.content(&key)?;
                    if parent.session_identity() != Some(expected) {
                        return None;
                    }
                    return_target(&self.app, id, key.member())
                });
            self.close_node_content(id);
            self.app.content.note_closed(id);
            self.app.browser.entry(id).content_on = false;
            if let Some(source) = restore {
                self.act(crate::action::Action::RevealGraphMember(source));
            }
            self.request_redraw();
        }
        for (id, url) in links {
            self.offer_hosted_link(id, None, Some(url));
        }
        for (source, expected, child) in opened {
            let Some(parent) = self.content_sessions.pool.content(&source) else {
                continue;
            };
            if parent.session_identity() != Some(expected) {
                continue;
            }
            let route = parent.route().clone();
            self.place_window(source, expected, route, child);
        }
    }

    fn place_window(
        &mut self,
        source: ContentKey,
        expected: pelt_core::PeltSessionIdentity,
        route: pelt_core::PeltRoute,
        child: OpenedWindow<Scene>,
    ) {
        let Some((node, save)) = place(&mut self.app, source.member(), &child.request, child.id)
        else {
            return;
        };
        let engine = route.decision.engine_id.clone();
        let request = inker::SessionSpawnRequest::new(&child.request.address);
        let mut controller = pelt_core::PeltController::from_session_shared(
            self.content_engines.clone(),
            self.pelt_surface_engines.clone(),
            pelt_core::PeltControllerConfig::from_request(&engine, request)
                .with_host_history()
                .with_host_loading(),
            ShellClock(self.epoch),
            child.session,
        );
        let facts = document_facts(engine, controller.session());
        replay_retained_page_scale(&mut self.app, node, controller.session_mut());
        self.content_sessions.insert(
            node,
            pelt_core::PeltContent::from_controller(controller, route),
        );
        self.content_sessions
            .window_returns
            .insert(node, (source, expected));
        self.app.content.note_live(node, Some(facts));
        self.run_effects(vec![save, crate::action::Effect::SaveSession]);
        self.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> WindowRequest {
        let mut asker = fetch::Asker::person();
        asker.user_activation = true;
        WindowRequest {
            address: "https://child.test/login".into(),
            name: "login".into(),
            asker,
            has_activation: true,
            is_popup: false,
            place: Default::default(),
            has_opener: true,
        }
    }

    #[test]
    fn a_site_cannot_supply_the_missing_gesture() {
        let policy = Policy::default();
        let mut r = request();
        policy.focused.set(true);
        assert_eq!(policy.answer(&r), WindowAnswer::Refuse);
        assert_eq!(policy.link.take(), Some(r.address.clone()));
        policy.setting.set(NewWindows::Block);
        assert_eq!(policy.answer(&r), WindowAnswer::Refuse);
        assert!(policy.link.take().is_none());
        policy.setting.set(NewWindows::Open);
        assert_eq!(policy.answer(&r), WindowAnswer::Open);
        r.has_activation = false;
        assert_eq!(policy.answer(&r), WindowAnswer::Refuse);
        assert_eq!(policy.link.take(), Some(r.address.clone()));
        r.has_activation = true;
        r.asker.user_activation = false;
        assert_eq!(policy.answer(&r), WindowAnswer::Refuse);
        policy.link.take();
        policy.focused.set(false);
        assert_eq!(policy.answer(&request()), WindowAnswer::Refuse);
        assert!(policy.link.take().is_none());
    }

    #[test]
    fn live_windows_keep_distinct_tiles_and_their_storage() {
        let mut app = crate::app::App::test_stub();
        app.update(crate::action::Action::OpenAddress(
            "https://parent.example.org/start".into(),
        ));
        let source = app.graph_runtimes.focused_member().unwrap();
        let id = WindowId::next();
        let (one, _) = place(&mut app, source, &request(), id).unwrap();
        let (two, _) = place(&mut app, source, &request(), WindowId::next()).unwrap();
        let pane = app
            .graph_pane_for_navigation(app.pane_or_unique_member_graph(source).unwrap())
            .unwrap();
        app.focus = FocusTarget::Graph(pane);
        assert_eq!(return_target(&app, two, source), Some(source));
        assert_eq!(return_target(&app, one, source), None);
        app.focus = FocusTarget::Chrome;
        assert_eq!(return_target(&app, two, source), None);
        assert_ne!(one, two);
        assert_ne!(one, source);
        assert_eq!(app.page_windows.of(one), id);
        assert_ne!(app.page_windows.of(two), id);
        assert!(place(&mut app, Uuid::new_v4(), &request(), WindowId::next()).is_none());
    }
}
