use super::*;
use crate::custody_binding::BoundSealer;
use crate::graph_coop::worker;
use crate::research::ClipAccess;
use crate::retained_clip::parts::Retained;
use graphshell_host::coop::parts::Selection;
use std::sync::mpsc::TryRecvError;

#[derive(Clone)]
pub(super) struct Claim {
    bound: Arc<BoundSealer>,
    pub(super) epoch: u64,
    root: std::path::PathBuf,
}
impl Claim {
    pub(super) fn access(&self) -> ClipAccess {
        ClipAccess::from_bound(self.root.clone(), self.bound.clone())
    }
    pub(super) fn valid(&self, shell: &Shell) -> bool {
        self.bound.epoch() == Some(self.epoch)
            && shell.app.clip_destination().ok().as_ref() == Some(&self.root)
            && shell.custody_binding.as_ref().is_some_and(|b| {
                Arc::ptr_eq(&self.bound, &b.bound)
                    && shell
                        .app
                        .identity
                        .as_ref()
                        .is_some_and(|identity| Arc::ptr_eq(identity, &b.root))
            })
    }
}

impl Shell {
    pub(super) fn part_claim(&self) -> Result<Claim, String> {
        let binding = self
            .custody_binding
            .as_ref()
            .ok_or(crate::identity::PENDING)?;
        let claim = Claim {
            bound: binding.bound.clone(),
            epoch: binding.bound.epoch().ok_or(crate::identity::PENDING)?,
            root: self.app.clip_destination()?,
        };
        if !claim.valid(self) {
            return Err("Custody changed".into());
        }
        Ok(claim)
    }
    pub(super) fn wait_parts<T: 'static>(
        &mut self,
        claim: Claim,
        pending: Pending<T>,
        run: impl FnOnce(&mut Self, Result<T, String>) + 'static,
    ) {
        let mut run = Some(run);
        self.part_work.tasks.push(Box::new(move |s| {
            let value = match pending.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Err("Clip worker stopped".into()),
                Ok(v) if claim.valid(s) => Ok(v.into_inner()),
                Ok(_) => Err("Profile changed while waiting for private content".into()),
            };
            if let Some(done) = run.take() {
                done(s, value)
            }
            true
        }))
    }
    pub(super) fn guest_requests(&mut self) {
        if let Some(request) = worker::take_source() {
            let result = self.show_contributed_source(&request.origin);
            let _ = request.reply.send(result);
        }
        while let Some(request) = worker::take_offline_index() {
            let result = (|| -> Result<_, String> {
                let claim = self.part_claim()?;
                let task = self.clip_owner.read_parts_index(
                    claim.access(),
                    claim.epoch,
                    self.app.research.storage_limits()?,
                )?;
                Ok((claim, task))
            })();
            match result {
                Ok((claim, task)) => self.wait_parts(claim, task, move |s, value| {
                    // Only scoped references cross the boundary; other
                    // collections and the private clip journal stay here.
                    let scoped = value
                        .and_then(|r| r)
                        .map(|index| index.deposits(request.scope));
                    let _ = request.reply.send(scoped);
                    s.request_redraw()
                }),
                Err(e) => {
                    let _ = request.reply.send(Err(e));
                },
            }
        }
        if let Some(request) = worker::take_retention() {
            let result = (|| -> Result<_, String> {
                let claim = self.part_claim()?;
                let task = self.clip_owner.retain_deposit(
                    claim.access(),
                    claim.epoch,
                    request.origin,
                    request.selection,
                    self.app.research.storage_limits()?,
                )?;
                Ok((claim, task))
            })();
            match result {
                Ok((claim, task)) => self.wait_parts(claim, task, move |s, value| {
                    let _ = request.reply.send(value.and_then(|r| r));
                    s.request_redraw()
                }),
                Err(e) => {
                    let _ = request.reply.send(Err(e));
                },
            }
        }
        if let Some(request) = worker::take_reopen() {
            let result = (|| -> Result<_, String> {
                let claim = self.part_claim()?;
                let task = self.clip_owner.read_deposit(
                    claim.access(),
                    claim.epoch,
                    request.origin,
                    request.id,
                    self.app.research.storage_limits()?,
                )?;
                Ok((claim, task))
            })();
            match result {
                Ok((claim, task)) => self.wait_parts(claim, task, move |s, value| {
                    let _ = request.reply.send(value.and_then(|r| r));
                    s.request_redraw()
                }),
                Err(e) => {
                    let _ = request.reply.send(Err(e));
                },
            }
        }
    }
    pub(super) fn capture_parts(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        captures: Vec<Capture>,
        credit: Option<String>,
        links: Vec<(usize, usize)>,
    ) -> Result<(), String> {
        let claim = self.part_claim()?;
        let runtime = self
            .app
            .graph_runtimes
            .get(graph)
            .ok_or("Destination closed")?
            .instance;
        let originals: Vec<_> = captures.iter().map(|c| c.target.clone()).collect();
        let targets = captures
            .iter()
            .map(|c| sets::return_target(c.target.clone()))
            .collect::<Vec<_>>();
        let pull = Pull::new(Uuid::new_v4(), captures)?.for_graph(graph.as_uuid().to_string());
        let pending = self.clip_owner.retain_parts(
            claim.root.clone(),
            pull,
            claim.access(),
            claim.epoch,
            self.app.research.storage_limits()?,
        )?;
        self.part_status(pane, "Keeping selection privately…");
        self.wait_parts(claim, pending, move |s, r| {
            let result = (|| -> Result<String, String> {
                let items = r?;
                if s.app.graph_for_pane(pane) != Some(graph)
                    || s.app.graph_runtimes.get(graph).map(|g| g.instance) != Some(runtime)
                {
                    return Err(
                        "Destination changed; check pending attachments in the original graph"
                            .into(),
                    );
                }
                let mut clips = vec![];
                let mut errors = vec![];
                for item in items {
                    match item {
                        Ok(clip) => {
                            let source = clip.members.iter().try_fold(None, |source, (i, _)| {
                                let target = targets.get(*i).ok_or("Invalid clip reply")?;
                                let member = s.source_for(pane, target)?;
                                if source.is_some_and(|id| id != member) {
                                    return Err("Source changed during attachment".to_string());
                                }
                                Ok(Some(member))
                            });
                            if let Err(e) = source
                                .and_then(|m| m.ok_or_else(|| "No retained members".to_string()))
                                .and_then(|m| s.attach_part_clip(pane, graph, m, clip.id))
                            {
                                let members = clip
                                    .members
                                    .iter()
                                    .map(|(i, _)| (i + 1).to_string())
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                errors.push(format!(
                                    "Selection {members} kept privately · attachment pending: {e}"
                                ))
                            }
                            clips.push(clip)
                        },
                        Err(error) => errors.push(error),
                    }
                }
                if !errors.is_empty() {
                    return Err(errors.join(" · "));
                }
                if let Some(credit) = credit {
                    s.prepare_parts(pane, graph, runtime, clips, credit, links, originals)?;
                    Ok("Kept privately · preparing preview".into())
                } else {
                    Ok(format!(
                        "Kept {} selection{} in {} clip{} · Source shows references",
                        targets.len(),
                        if targets.len() == 1 { "" } else { "s" },
                        clips.len(),
                        if clips.len() == 1 { "" } else { "s" }
                    ))
                }
            })();
            s.part_status(pane, result.unwrap_or_else(|e| e))
        });
        Ok(())
    }
    fn prepare_parts(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        runtime: Uuid,
        clips: Vec<Retained>,
        credit: String,
        links: Vec<(usize, usize)>,
        mut originals: Vec<Target>,
    ) -> Result<(), String> {
        let claim = self.part_claim()?;
        let mut pending = Vec::new();
        for clip in clips {
            let member = |n| {
                clip.members
                    .iter()
                    .find(|m| m.0 == n)
                    .map(|m| m.1.clone())
                    .ok_or("Cannot link across a missing reviewed member")
            };
            let approval = gather::portable_clip::Approval {
                roots: clip.members.iter().map(|(_, key)| key.clone()).collect(),
                credit: Some(credit.clone()),
                title: "Selection".into(),
                links: links
                    .iter()
                    .map(|&(from, to)| {
                        Ok(gather::portable_clip::InternalLink {
                            from: member(from)?,
                            to: member(to)?,
                        })
                    })
                    .collect::<Result<Vec<_>, String>>()?,
            };
            let task = self.clip_owner.prepare_selection(
                claim.access(),
                claim.epoch,
                clip.id,
                approval,
                self.app.research.storage_limits()?,
            )?;
            pending.push((clip.members, task))
        }
        let mut done = Vec::new();
        self.part_work.tasks.push(Box::new(move |s| {
            if !claim.valid(s)
                || s.app.graph_for_pane(pane) != Some(graph)
                || s.app.graph_runtimes.get(graph).map(|r| r.instance) != Some(runtime)
            {
                s.part_status(pane, "Destination changed; kept privately");
                return true;
            }
            while let Some((_, task)) = pending.last() {
                let value = match task.try_recv() {
                    Ok(response) => response.into_inner(),
                    Err(TryRecvError::Empty) => return false,
                    Err(TryRecvError::Disconnected) => Err("Clip worker stopped".into()),
                };
                let Some((members, _)) = pending.pop() else {
                    break;
                };
                match value {
                    Ok(selection) => done.push((members, selection)),
                    Err(error) => {
                        s.part_status(pane, error);
                        return true;
                    },
                }
            }
            let result = combine(std::mem::take(&mut done), &credit).and_then(|selection| {
                let index = crate::document_parts::associations::ContributorIndex::capture(
                    &selection, std::mem::take(&mut originals),
                )?;
                let runtime = s.app.graph_runtimes.get_mut(graph).ok_or("Map closed")?;
                let edit = index.save(runtime.canvas.graph())?;
                let mut saved = Err("Private return addresses were not recorded".to_owned());
                runtime.canvas.ingest_graph(|g| {
                    saved = edit.apply(g);
                    saved.is_ok()
                });
                saved?;
                s.save_part_graph(graph);
                worker::bring_selection(selection)
            });
            s.part_status(
                pane,
                result
                    .map(|()| "Kept privately · open Co-op to review and confirm".to_string())
                    .unwrap_or_else(|e| e),
            );
            true
        }));
        Ok(())
    }
}

/// Rebase already approved members, restoring pull order without disclosing
/// source edition IDs or any private gaps in the original selection.
pub(crate) fn combine(
    mut batch: Vec<(Vec<(usize, String)>, Selection)>,
    credit: &str,
) -> Result<Selection, String> {
    if batch.len() == 1 {
        // Gather identifies reviewed bytes by content. Distinct pulls of an
        // identical passage still have distinct private return addresses.
        let (members, mut selection) = batch.remove(0);
        if members.len() != selection.reading.parts.len()
            || members.iter().enumerate().any(|(i,(n,_))| *n != i) {
            return Err("Incomplete selection order".into());
        }
        selection.reading.edition.resource = Uuid::new_v4().to_string();
        selection.validate()?;
        return Ok(selection);
    }
    let mut items = std::collections::BTreeMap::new();
    for (members, mut selection) in batch {
        selection.validate()?;
        if members.len() != selection.reading.parts.len() || !selection.reading.edges.is_empty() {
            return Err("Review linked selections in their original sets".into());
        }
        for ((position, _), mut part) in members.into_iter().zip(selection.reading.parts) {
            let mut assets = vec![];
            part.id = format!("part-{position}");
            for key in &mut part.assets {
                let bytes = selection
                    .assets
                    .remove(key)
                    .ok_or("Missing reviewed asset")?;
                let renamed = format!("asset-{position}-{}", assets.len());
                for selector in &mut part.selectors {
                    if let Selector::Time { track, .. } = selector
                        && track == key
                    {
                        track.clone_from(&renamed);
                    }
                }
                *key = renamed;
                assets.push((key.clone(), bytes));
            }
            if items.insert(position, (part, assets)).is_some() {
                return Err("Duplicate member".into());
            }
        }
    }
    let mut out = Selection {
        reading: Reading::new(chirograph::document::Edition::new(
            "selection",
            Uuid::new_v4().to_string(),
            "1",
            "selection-set/1",
        )),
        credit: credit.into(),
        assets: Default::default(),
    };
    for (position, (part, assets)) in items {
        if position != out.reading.parts.len() {
            return Err("Incomplete set".into());
        }
        out.reading.push(None, part);
        out.assets.extend(assets);
    }
    out.validate()?;
    Ok(out)
}
