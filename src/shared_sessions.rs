use browsing::beside::{Beside, Bin, with_kept, without_bin};
use browsing::records::{Kept, Session};
use browsing::{Side, incoming, outgoing, settle};
use domain_store::SessionDomain;
use kernel::graph::difference::difference;
use kernel::graph::{Graph, replay_captured_deltas_onto};
use pandect::SessionId;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

mod available;
mod bin;
mod clips;
mod copies;
mod sender;
mod sources;
#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "authoring"))]
pub(crate) use tests::{in_its_own_process, selection_resident};

pub(crate) use available::{Available, Browse, Listing};
pub(crate) use bin::{BinChange, changed as bin_changed, held as held_bin};
pub(crate) use clips::Domain;
pub(crate) use copies::SharedCopies;
pub(crate) use sender::{Command, LOOK_EVERY, Report, Sender};
pub(crate) use sources::Outstanding;

use copies::SharedCopy;

pub(crate) enum Exchange {
    Local,
    Even,
    Arrived { sent: Graph, now: Graph },
    Differs(usize),
    Trashed,
}

#[derive(Clone)]
pub(crate) struct Outgoing {
    pub(crate) local: SessionId,
    pub(crate) graph: Arc<Graph>,
    pub(crate) session: Session,
    pub(crate) bin: Option<Bin>,
    pub(crate) clips: BTreeMap<String, Kept>,
    pub(crate) sources: BTreeMap<String, Kept>,
}

impl Outgoing {
    fn over(&self, accepted: Option<&Graph>) -> Result<Graph, String> {
        let beside = Beside {
            session: self.session.clone(),
            bin: self.bin.clone(),
            clips: self.clips.clone(),
            sources: self.sources.clone(),
        };
        outgoing(&self.graph, accepted, beside)
    }

    fn is_even(&self, sent: &Graph, now: &Graph) -> Result<bool, String> {
        if difference(sent, now).edits.is_empty() {
            return Ok(true);
        }
        let blind = self.bin.is_none();
        Ok(blind
            && difference(&without_bin(sent)?, &without_bin(now)?)
                .edits
                .is_empty())
    }
}

pub(crate) fn exchange(
    domain: &dyn SessionDomain,
    copies: &SharedCopies,
    out: &Outgoing,
    choice: Option<Side>,
) -> Result<Exchange, String> {
    let Some(mut copy) = copies.load(out.local)? else {
        return Ok(Exchange::Local);
    };
    let Some((shared, accepted)) = copy.held.take() else {
        let sent = out.over(None)?;
        browsing::validate(&sent)?;
        copy.held = Some(domain.begin(edits_to(&Graph::new(), &sent)?)?);
        copies.save(out.local, &copy)?;
        return Ok(Exchange::Even);
    };
    let sent = out.over(Some(&accepted))?;
    let listed = domain.sessions()?;
    let known = listed.iter().find(|listed| listed.id == shared);
    if known.is_none_or(|known| known.trashed) {
        return Ok(Exchange::Trashed);
    }
    let asked = Arc::new(Mutex::new(0));
    let (asks, ours) = (asked.clone(), sent.clone());
    let saved = domain.save(
        shared,
        Box::new(move |versions| {
            let (heads, met) = (&versions.heads, &versions.shared);
            let both = settle(Some(&accepted), &ours, heads, met, choice)?;
            *asks.lock().unwrap_or_else(PoisonError::into_inner) = both.asks.len();
            if !both.asks.is_empty() {
                return Err("both devices changed the same thing".into());
            }
            edits_to(&heads[0], &both.graph)
        }),
    );
    let asked = *asked.lock().unwrap_or_else(PoisonError::into_inner);
    if asked > 0 {
        return Ok(Exchange::Differs(asked));
    }
    let now = saved?;
    let sent = with_kept(&sent, &now)?;
    let even = out.is_even(&sent, &now)?;
    copy.held = Some((shared, sent.clone()));
    copies.save(out.local, &copy)?;
    Ok(match even {
        true => Exchange::Even,
        false => Exchange::Arrived { sent, now },
    })
}

pub(crate) struct Found {
    pub(crate) id: SessionId,
    pub(crate) session: Session,
}

pub(crate) struct Folders {
    pub(crate) sessions: PathBuf,
}

impl Folders {
    fn holds(&self, id: SessionId) -> bool {
        self.manifest(&self.sessions, id)
    }

    fn trashed(&self, id: SessionId) -> bool {
        let trash = self
            .sessions
            .join(crate::session::manifest_store::TRASH_DIR);
        self.manifest(&trash, id)
    }

    fn manifest(&self, under: &std::path::Path, id: SessionId) -> bool {
        under
            .join(id.as_uuid().to_string())
            .join(crate::session::manifest_store::MANIFEST_FILE)
            .is_file()
    }
}

pub(crate) fn reconcile(
    domain: &dyn SessionDomain,
    copies: &SharedCopies,
    folders: &Folders,
    here: domain_store::choices::Location,
) -> Result<Vec<Found>, String> {
    discover(domain, copies, folders, here, true)
}

fn discover(
    domain: &dyn SessionDomain,
    copies: &SharedCopies,
    folders: &Folders,
    here: domain_store::choices::Location,
    send_trash: bool,
) -> Result<Vec<Found>, String> {
    let listed = domain.sessions()?;
    let mut kept = std::collections::HashSet::new();
    for local in copies.all()? {
        let location = copies.location(local)?;
        if location.is_some_and(|owner| owner != here)
            || (location.is_none() && !here.is_personal())
        {
            continue;
        }
        let Some(mut copy) = copies.load(local)? else {
            continue;
        };
        let Some((shared, _)) = &copy.held else {
            continue;
        };
        let trashed = folders.trashed(local);
        if !trashed && !folders.holds(local) {
            continue;
        }
        if location.is_none() {
            // An unmarked pre-picker shared copy could only have lived in
            // the personal partition. Do not claim it for an unknown persona.
            if !listed.iter().any(|known| known.id == *shared) {
                continue;
            }
            copies.bind(local, here)?;
        }
        kept.insert(*shared);
        if !send_trash || trashed == copy.trashed {
            continue;
        }
        if let Some(known) = listed.iter().find(|known| known.id == *shared)
            && known.trashed != trashed
        {
            match trashed {
                true => domain.trash(*shared)?,
                false => domain.restore(*shared)?,
            }
        }
        copy.trashed = trashed;
        copies.save(local, &copy)?;
    }
    let mut found = Vec::new();
    for known in listed {
        if known.trashed || kept.contains(&known.id) {
            continue;
        }
        // A remote record id is not authority to replace a local folder.
        if folders.holds(known.id)
            || folders.trashed(known.id)
            || copies
                .location(known.id)?
                .is_some_and(|owner| owner != here)
        {
            continue;
        }
        let Some(versions) = domain.session(known.id)? else {
            continue;
        };
        let Some(graph) = versions.heads.into_iter().next() else {
            continue;
        };
        browsing::validate(&graph)?;
        let Some(session) = browsing::about(&graph)? else {
            continue;
        };
        copies.bind(known.id, here)?;
        copies.adopt(&folders.sessions, known.id, graph)?;
        found.push(Found {
            id: known.id,
            session,
        });
    }
    Ok(found)
}

pub(crate) fn take_in(live: &mut Graph, sent: &Graph, now: &Graph) -> Result<(), String> {
    let edits = incoming(sent, live, now)?;
    replay_captured_deltas_onto(live, edits);
    Ok(())
}

fn edits_to(held: &Graph, wanted: &Graph) -> Result<Vec<kernel::graph::CapturedDelta>, String> {
    let edits = difference(held, wanted).edits;
    let mut reached = held.clone();
    replay_captured_deltas_onto(&mut reached, edits.clone());
    if difference(&reached, wanted).edits.is_empty() {
        Ok(edits)
    } else {
        Err("the saved session could not be described as edits".into())
    }
}
