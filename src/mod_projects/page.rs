use document_host::mod_loader::InstallRecord;
use document_host::{PageScript, PageSurface, PageTurn};
use genet_documents::engines::LiveryDocumentSession;
use genet_scripted_dom::ScriptedDom;
use inker::session_engine::{DocumentSession, HostMutation, HostMutationReport};
use netrender::Scene;

use super::{ModProjectHost, doc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageBinding {
    pub node: uuid::Uuid,
    pub admission: Option<uuid::Uuid>,
    pub session: (u64, u64),
}

pub(super) struct PageAttach {
    pub script: PageScript,
    pub binding: PageBinding,
    pub pending: Option<(String, PageTurn)>,
}

pub struct LivePage<'a> {
    pub session: &'a mut dyn DocumentSession<Scene>,
    pub restyled: usize,
}

impl PageSurface for LivePage<'_> {
    fn dom(&self) -> &ScriptedDom {
        self.session
            .as_any_ref()
            .downcast_ref::<LiveryDocumentSession>()
            .map_or_else(
                || unreachable!("a page binding is made only on a Livery session"),
                |session| session.document().dom(),
            )
    }

    fn apply(&mut self, mutations: &[HostMutation]) -> Result<HostMutationReport, String> {
        let report = self
            .session
            .apply_host_mutations(mutations)
            .map_err(|e| format!("{e:?}"))?;
        self.restyled += report.restyled_elements;
        Ok(report)
    }
}

#[must_use]
pub fn livery_dom(session: &dyn DocumentSession<Scene>) -> Option<&ScriptedDom> {
    session
        .as_any_ref()
        .downcast_ref::<LiveryDocumentSession>()
        .map(|session| session.document().dom())
}

impl ModProjectHost {
    pub fn page_binding(&self, id: &str) -> Option<PageBinding> {
        super::lock(&self.state)
            .projects
            .get(id)
            .and_then(super::Project::bound_to)
    }

    pub fn page_bindings(&self) -> Vec<(String, PageBinding)> {
        super::lock(&self.state)
            .projects
            .iter()
            .filter_map(|(id, p)| p.bound_to().map(|binding| (id.clone(), binding)))
            .collect()
    }

    pub fn attach_page(
        &self,
        id: &str,
        binding: PageBinding,
        page: &ScriptedDom,
    ) -> Result<(), String> {
        self.with(id, |p, state| {
            if p.attached() {
                return Err(format!("{id} is already attached; reload or detach it"));
            }
            self.check_in(id, p, state)?;
            let record: InstallRecord = self
                .runtime
                .record(id)
                .ok_or_else(|| format!("{id} is not admitted"))?;
            let net = self.net_access(p);
            let attached = PageScript::attach_pinned(
                &p.component,
                &record,
                page,
                &p.grant(),
                self.quota(),
                net.fetcher,
                net.sites,
            );
            match attached {
                Ok(script) => {
                    p.keep_logs(script.guest_logs());
                    p.page = Some(PageAttach { script, binding, pending: None });
                    p.gate = net.gate;
                    p.detached = None;
                    p.failure = None;
                    Ok(())
                },
                Err(why) => {
                    let why = format!("attach to page: {why}");
                    p.last_trap = Some(why.clone());
                    p.failure = Some(why.clone());
                    Self::note_in(state, format!("{id}: {why}"));
                    Err(format!("{id}: {why}"))
                },
            }
        })
    }

    pub fn detach_page(&self, id: &str, why: &str) {
        let _ = self.with(id, |p, _| {
            if p.bound_to().is_some() {
                p.release();
                p.detached = Some(format!("detached: {why}"));
            }
            Ok(())
        });
    }

    pub(super) fn page_outline(attach: &PageAttach) -> Vec<String> {
        let mut lines = doc::outline(attach.script.dom());
        lines.truncate(24);
        lines
    }
}
