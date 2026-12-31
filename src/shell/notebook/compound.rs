//! The note's owner is asynchronous; graph publication remains on the
//! application thread. Retain only the reviewed suffix while awaiting it.
use super::*;
use crate::app::App;
use authoring_host::{Outcome, Owner, Rejection, dispatch};
use mere::{profile::core, session::SessionGraph};
use pandect::authoring::{assertion, checked_edits};

pub(super) type Link = authoring_host::Request<Target, u64, mere::session::ChangeSet>;

pub(super) struct Target {
    note: NoteChoice,
    page: NoteChoice,
    from: Uuid,
    to: Uuid,
}

fn cites() -> &'static str {
    core::iri(core::ids::REL_CITES)
}

fn graph<'a>(
    app: &'a App,
    note: &NoteChoice,
    page: &NoteChoice,
) -> Result<&'a kernel::graph::Graph, String> {
    if app.session_load_refused()
        || note.graph != page.graph
        || note.member == page.member
        || note.bound_note(app).is_none()
        || page.bound_note(app).is_none()
    {
        return Err("The note and page must be different current members of the same Map.".into());
    }
    app.graph_runtimes
        .canvas(note.graph)
        .map(|c| c.graph())
        .ok_or("Map closed.".into())
}

fn resource(g: &kernel::graph::Graph, node: Uuid) -> Result<(Uuid, String), String> {
    let id = g
        .get_node_key_by_id(node)
        .and_then(|key| g.shown_resource_id(key))
        .ok_or("This member has no resource for a citation.")?;
    let iri = g
        .resource(id)
        .ok_or("Missing citation resource.")?
        .canonical_iri();
    Ok((id, iri.to_owned()))
}

pub(super) fn capture(
    app: &App,
    request: &Request,
    note: &NoteChoice,
    call: &Pending,
) -> Result<Link, String> {
    let page = &request.source.document;
    target(app, note, page, call.request_id())
}

fn target(app: &App, note: &NoteChoice, page: &NoteChoice, id: String) -> Result<Link, String> {
    let g = graph(app, note, page)?;
    let (from, subject) = resource(g, note.member)?;
    let (to, object) = resource(g, page.member)?;
    if from == to {
        return Err("The note and source are the same resource.".into());
    }
    Ok(Link {
        request_id: id,
        owner: "mere".into(),
        schema: "mere.authoring.statements/1".into(),
        author: g.write_author().asserter_iri(),
        expected: g.resources().version(),
        target: Target {
            note: note.clone(),
            page: page.clone(),
            from,
            to,
        },
        operations: assertion(&subject, cites(), &object).map_err(|e| e.to_string())?,
    })
}

pub(super) fn review(link: &Link, clip: &inker::DocumentClip) -> String {
    let name = crate::download::address_filename(&link.target.note.address)
        .unwrap_or_else(|| link.target.note.address.clone());
    let excerpt = clip.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = excerpt.chars().take(80).collect();
    format!(
        "Clip and link · Append “{text}{}” to {name}. Add link: this note cites {}",
        if excerpt.len() > text.len() {
            "…"
        } else {
            ""
        },
        link.target.page.address
    )
}

fn check(app: &App, r: &Link) -> Result<(), Rejection<String>> {
    let t = &r.target;
    let g = graph(app, &t.note, &t.page).map_err(Rejection::Refused)?;
    let (from, subject) = resource(g, t.note.member).map_err(Rejection::Refused)?;
    let (to, object) = resource(g, t.page.member).map_err(Rejection::Refused)?;
    if (from, to) != (t.from, t.to)
        || g.resources().version() != r.expected
        || r.author != g.write_author().asserter_iri()
        || r.request_id.is_empty()
        || r.owner != "mere"
        || r.schema != "mere.authoring.statements/1"
    {
        return Err(Rejection::Stale);
    }
    // Being able to name these two nodes grants exactly one predicate
    // in one direction, not the other assertions in the same graph.
    let allowed =
        assertion(&subject, cites(), &object).map_err(|e| Rejection::Refused(e.to_string()))?;
    if r.operations != allowed {
        return Err(Rejection::Refused("Unreviewed relation".into()));
    }
    checked_edits(
        g.resources(),
        r.expected,
        g.write_author(),
        &allowed,
        &r.operations,
        None,
    )
    .map_err(|e| Rejection::Refused(e.to_string()))?;
    Ok(())
}

fn held(g: &kernel::graph::Graph, r: &Link) -> bool {
    let t = &r.target;
    let Some(from) = g.get_node_key_by_id(t.note.member) else {
        return false;
    };
    let Some(to) = g.get_node_key_by_id(t.page.member) else {
        return false;
    };
    g.retained_relations_between(from, to).any(|(_, relation)| {
        relation
            .payload()
            .held_semantic_statements()
            .any(|s| s.predicate == cites() && s.provenance_iri.as_deref() == Some(&r.author))
    })
}

struct MapOwner<'a>(&'a mut App);

impl Owner<Link> for MapOwner<'_> {
    type Receipt = ();
    type Failure = String;

    fn check(&self, r: &Link) -> Result<(), Rejection<String>> {
        check(self.0, r)
    }

    fn submit(&mut self, r: &Link) -> Outcome<(), String> {
        if let Err(e) = self.check(r) {
            return e.into();
        }
        let t = &r.target;
        let Some(canvas) = self.0.graph_runtimes.canvas_mut(t.note.graph) else {
            return Outcome::Stale;
        };
        if !held(canvas.graph(), r) {
            canvas.assert_relation_between_members(t.note.member, t.page.member, cites());
        }
        if !held(canvas.graph(), r) {
            return Outcome::Refused("Map did not confirm the citation.".into());
        }
        self.0.pane_context.invalidate();
        Outcome::Applied(())
    }
}

enum Step {
    Note,
    Relation,
}

struct First<'a> {
    shell: &'a Shell,
    prompt: &'a Prompt,
    link: &'a Link,
    replies: Option<Receiver<(Ticket, KnotClipStatus)>>,
}

impl Owner<Step> for First<'_> {
    type Receipt = ();
    type Failure = String;

    fn check(&self, step: &Step) -> Result<(), Rejection<String>> {
        match step {
            Step::Note => self
                .shell
                .confirm_notebook_clip(self.prompt, 0)
                .map(drop)
                .map_err(Rejection::Refused),
            Step::Relation => check(&self.shell.app, self.link),
        }
    }

    fn submit(&mut self, step: &Step) -> Outcome<(), String> {
        // A note can only be submitted here, never a graph operation.
        if !matches!(step, Step::Note) || self.replies.is_some() {
            return Outcome::Unattempted;
        }
        let p = self.prompt;
        match self
            .shell
            .confirm_notebook_clip(p, 0)
            .and_then(|handle| handle.insert_command(p.clip.clone(), p.call.ticket().clone()))
        {
            Ok(rx) => {
                self.replies = Some(rx);
                Outcome::Submitted
            },
            Err(reason) => Outcome::Refused(reason),
        }
    }
}

pub(super) fn begin(shell: &mut Shell, mut prompt: Prompt) {
    let link = prompt.link.take().expect("reviewed relation");
    let entry = prompt.request.entry;
    let mut router = First {
        shell,
        prompt: &prompt,
        link: &link,
        replies: None,
    };
    let mut results = dispatch(&mut router, &[Step::Note, Step::Relation]).into_iter();
    let note = results.next().unwrap();
    let relation = results.next().unwrap();
    if let Some(replies) = router.replies {
        shell.notebook.writes.push(Write {
            entry,
            call: prompt.call,
            replies,
            link: Some(link),
        });
    } else {
        let note = match note {
            Outcome::Refused(message) => ShellOutcome::Rejected { message },
            Outcome::Stale => ShellOutcome::Rejected {
                message: "Note changed".into(),
            },
            _ => ShellOutcome::Unattempted,
        };
        let _ = prompt.call.finish(
            prompt.call.ticket().clone(),
            NATIVE,
            End::Refused("Preflight failed".into()),
            (),
        );
        shell.app.finish_notebook_clip(
            entry,
            ShellOutcome::Compound {
                note: Box::new(note),
                link: relation,
            },
        );
    }
}

pub(super) fn finish(app: &mut App, link: &Link, note: ShellOutcome) -> ShellOutcome {
    let outcome = if matches!(note, ShellOutcome::Completed { .. }) {
        dispatch(&mut MapOwner(app), std::slice::from_ref(link)).remove(0)
    } else {
        Outcome::Unattempted
    };
    ShellOutcome::Compound {
        note: Box::new(note),
        link: outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notebook_link_waits_for_its_own_confirmation_and_stops_on_loss() {
        let root = tempfile::tempdir().unwrap();
        let mut app = App::test_stub_at(root.path().to_owned());
        let [a, b] = ["note", "source"].map(|name| {
            app.graph_runtimes
                .visit(&format!("https://research.test/{name}"));
            app.note_choice(app.graph_runtimes.focused_member().unwrap())
                .unwrap()
        });
        let activate = || {
            let offer = crate::app::notebook::LINK.offer(8, NATIVE).unwrap();
            let invocation = offer.invocation().clone();
            offer.activate(&invocation, NATIVE).unwrap()
        };
        for foreign in [false, true] {
            let call = activate();
            let link = target(&app, &a, &b, call.request_id()).unwrap();
            let (send, replies) = std::sync::mpsc::channel();
            let mut write = Write {
                entry: ShellEntryId(5),
                call,
                replies,
                link: Some(link),
            };
            assert_eq!(write.poll_with(Some(&mut app)), None);
            if foreign {
                send.send((activate().ticket().clone(), KnotClipStatus::Saved))
                    .unwrap();
            }
            drop(send);
            assert_eq!(
                write.poll_with(Some(&mut app)),
                Some(ShellOutcome::Compound {
                    note: Box::new(ShellOutcome::Unconfirmed),
                    link: Outcome::Unattempted
                })
            );
            assert!(!held(
                graph(&app, &a, &b).unwrap(),
                write.link.as_ref().unwrap()
            ));
        }
    }

    #[test]
    fn notebook_graph_suffix_checks_direction_authority_and_exact_completion() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::test_stub_at(temp.path().to_owned());
        let [a, b, c] = ["note", "page", "outside"].map(|name| {
            app.graph_runtimes
                .visit(&format!("https://research.test/{name}"));
            app.note_choice(app.graph_runtimes.focused_member().unwrap())
                .unwrap()
        });
        let link = target(&app, &a, &b, "approved".into()).unwrap();
        check(&app, &link).unwrap();
        let aborted = [
            ShellOutcome::AppendPresent {
                revision: "R".into(),
            },
            ShellOutcome::Unconfirmed,
            ShellOutcome::SavedWithoutCitation {
                revision: "R".into(),
            },
            ShellOutcome::SavedWithoutContinuity {
                revision: "R".into(),
            },
            ShellOutcome::Cancelled,
        ];
        for stopped in aborted {
            assert!(matches!(
                finish(&mut app, &link, stopped),
                ShellOutcome::Compound {
                    link: Outcome::Unattempted,
                    ..
                }
            ));
            assert!(!held(graph(&app, &a, &b).unwrap(), &link));
        }
        let mut changed = target(&app, &a, &b, "tamper".into()).unwrap();
        changed.operations = target(&app, &a, &c, "other".into()).unwrap().operations;
        assert!(check(&app, &changed).is_err());
        let mut revoked = target(&app, &a, &b, "old".into()).unwrap();
        revoked.author = "urn:other".into();
        assert_eq!(check(&app, &revoked), Err(Rejection::Stale));
        let note = ShellOutcome::Completed {
            summary: "saved".into(),
        };
        assert!(matches!(
            finish(&mut app, &link, note.clone()),
            ShellOutcome::Compound {
                link: Outcome::Applied(()),
                ..
            }
        ));
        assert!(held(graph(&app, &a, &b).unwrap(), &link));
        assert!(!held(
            graph(&app, &a, &b).unwrap(),
            &target(&app, &b, &a, "inverse".into()).unwrap()
        ));
        assert!(matches!(
            finish(&mut app, &link, note),
            ShellOutcome::Compound {
                link: Outcome::Stale,
                ..
            }
        ));
    }
}
