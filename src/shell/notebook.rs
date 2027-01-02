//! The picker only holds labels and a one-use prompt id. Selection bytes,
//! destination admissions and the Incipit call stay in this shell.
mod compound;
use super::Shell;
use crate::{
    app::{
        notebook::{Request, operation},
        research_note_arms::NoteChoice,
    },
    knot_authoring::{KnotClipHandle, KnotClipStatus},
    shell_services::{ShellEntryId, ShellOutcome},
    ui::OmnibarMode,
};
use authoring_host::command::{End, Pending, Ticket};
use std::sync::mpsc::{Receiver, TryRecvError};
use uuid::Uuid;

// The native handler is fixed for this process. The actual endpoint,
// controller registration, permissions and document bases are live checks.
const NATIVE: u64 = 1;

// A provider can return an entire document when nothing was selected.
// Such a clip can be reviewed, but is not authority for a silent write.
fn exact_selection(selector: Option<&str>, text: &str) -> bool {
    let Some(s) = selector.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) else {
        return false;
    };
    if text.trim().is_empty() {
        return false;
    }
    match s["type"].as_str() {
        Some("dom-range") => {
            s["quote"].as_str() == Some(text)
                && s["anchor"] != s["focus"]
                && ["anchor", "focus"].iter().all(|&k| {
                    !s[k]["path"].is_null() && s[k]["offset"].is_u64()
                })
        },
        Some("text-position") => matches!(
            (s["start"].as_u64(), s["end"].as_u64()), (Some(a),Some(b)) if a < b
        ),
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct Commands {
    prompt: Option<Prompt>,
    writes: Vec<Write>,
}

struct Destination {
    note: NoteChoice,
    admission: Uuid,
    handle: KnotClipHandle,
}

fn destination_labels<'a>(addresses: impl Iterator<Item = &'a str>) -> Vec<String> {
    let notes: Vec<_> = addresses
        .map(|address| {
            let name =
                crate::download::address_filename(address).unwrap_or_else(|| address.to_string());
            (name, address)
        })
        .collect();
    let mut names = std::collections::HashMap::new();
    for (name, _) in &notes {
        *names.entry(name).or_insert(0) += 1;
    }
    notes
        .iter()
        .map(|(name, address)| {
            if names[name] > 1 {
                format!("Clip once to {name} ({address})")
            } else {
                format!("Clip once to {name}")
            }
        })
        .collect()
}

struct Prompt {
    link: Option<compound::Link>,
    id: Uuid,
    request: Request,
    admission: Uuid,
    clip: inker::DocumentClip,
    choices: Vec<Destination>,
    call: Pending,
}

struct Write {
    link: Option<compound::Link>,
    entry: ShellEntryId,
    call: Pending,
    replies: Receiver<(Ticket, KnotClipStatus)>,
}

impl Shell {
    fn clip_destination(&self, note: NoteChoice) -> Result<Destination, String> {
        let admission = self
            .content_sessions
            .admission(note.member)
            .ok_or("The destination is no longer open.")?;
        let handle = self.clip_note_handle(Some(&note))?;
        Ok(Destination {
            note,
            admission,
            handle,
        })
    }

    fn prepare_notebook_clip(&self, request: Request) -> Result<Prompt, String> {
        let source = &request.source;
        if !source.current(&self.app) {
            return Err("The source document changed.".into());
        }
        let admission = self
            .content_sessions
            .admission(source.controller)
            .ok_or("The displayed source is no longer open.")?;
        let clip = self.capture_document_clip(source.member(), source.controller)?;
        if clip.artifacts.is_empty() {
            return Err("This document cannot supply citation evidence.".into());
        }
        let choices = if request.choose {
            let mut notes: Vec<_> = self
                .content_sessions
                .iter()
                .filter_map(|(member, _)| self.app.note_choice(*member))
                .filter_map(|note| self.clip_destination(note).ok())
                .collect();
            notes.sort_by_key(|d| (d.note.address.clone(), d.note.member));
            if notes.is_empty() {
                return Err("Open a writable Knot note to receive the clip.".into());
            }
            notes
        } else {
            let note = self
                .app
                .research_note()?
                .ok_or("Choose a research note first.")?;
            vec![self.clip_destination(note)?]
        };
        let offer = (if request.link {
            *crate::app::notebook::LINK
        } else {
            operation(request.choose)
        })
        .offer(self.app.project.revision(), NATIVE)
        .map_err(|error| error.to_string())?;
        let invocation = offer.invocation().clone();
        let call = offer
            .activate(&invocation, NATIVE)
            .map_err(|error| error.to_string())?;
        Ok(Prompt {
            link: None,
            id: Uuid::new_v4(),
            request,
            admission,
            clip,
            choices,
            call,
        })
    }

    pub(super) fn offer_notebook_clip(&mut self, request: Request) {
        let entry = request.entry;
        // Effects are cloneable. A repeated delivery must neither open a
        // second call nor dismiss the live picker for the first one.
        if !request.pending(&self.app)
            || self
                .notebook
                .prompt
                .as_ref()
                .is_some_and(|p| p.request.entry == entry)
            || self
                .notebook
                .writes
                .iter()
                .any(|write| write.entry == entry)
        {
            return;
        }
        if let Some(old) = self.notebook.prompt.take() {
            self.cancel_notebook_clip(old);
        }
        match self.prepare_notebook_clip(request) {
            Err(message) => self
                .app
                .finish_notebook_clip(entry, ShellOutcome::Rejected { message }),
            Ok(mut prompt) if prompt.request.link => {
                match compound::capture(
                    &self.app,
                    &prompt.request,
                    &prompt.choices[0].note,
                    &prompt.call,
                ) {
                    Ok(link) => {
                        let summary = compound::review(&link, &prompt.clip);
                        prompt.link = Some(link);
                        self.app.show_clip_destinations(prompt.id, vec![summary]);
                        self.notebook.prompt = Some(prompt);
                    },
                    Err(reason) => {
                        let _ = prompt.call.finish(
                            prompt.call.ticket().clone(),
                            NATIVE,
                            End::Refused(reason.clone()),
                            (),
                        );
                        self.app.finish_notebook_clip(
                            entry,
                            ShellOutcome::Compound {
                                note: Box::new(ShellOutcome::Unattempted),
                                link: authoring_host::Outcome::Refused(reason),
                            },
                        );
                    },
                }
            },
            Ok(prompt) if prompt.request.choose || prompt.request.review
                || !exact_selection(prompt.clip.selector.as_deref(), &prompt.clip.text) => {
                let mut labels = destination_labels(
                    prompt
                        .choices
                        .iter()
                        .map(|choice| choice.note.address.as_str()),
                );
                // A program or a whole-document fallback may have picked
                // material the user hasn't seen. Show what would be sent.
                let mut chars = prompt.clip.text.trim().chars();
                let excerpt: String = chars.by_ref().take(80)
                    .map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
                let more = if chars.next().is_some() { "…" } else { "" };
                for label in &mut labels {
                    label.push_str(&format!(" · “{excerpt}{more}”"));
                }
                self.app.show_clip_destinations(prompt.id, labels);
                self.notebook.prompt = Some(prompt);
            },
            Ok(prompt) => self.send_notebook_clip(prompt, 0),
        }
        self.request_redraw();
    }

    pub(super) fn choose_clip_destination(&mut self, id: Uuid, index: usize) {
        if self.notebook.prompt.as_ref().is_some_and(|p| p.id == id)
            && let Some(prompt) = self.notebook.prompt.take()
        {
            self.send_notebook_clip(prompt, index);
        }
    }

    fn cancel_notebook_clip(&mut self, mut prompt: Prompt) {
        let ticket = prompt.call.ticket().clone();
        let _ = prompt.call.finish(ticket, NATIVE, End::Cancelled, ());
        self.app
            .finish_notebook_clip(prompt.request.entry, ShellOutcome::Cancelled);
    }

    fn confirm_notebook_clip(
        &self,
        prompt: &Prompt,
        index: usize,
    ) -> Result<KnotClipHandle, String> {
        let source = &prompt.request.source;
        prompt.request.check_source(
            &self.app,
            prompt.admission,
            self.content_sessions.admission(source.controller),
            &prompt.clip,
            || self.capture_document_clip(source.member(), source.controller),
        )?;
        let offered = prompt
            .choices
            .get(index)
            .ok_or("Unknown clip destination.")?;
        let note = offered
            .note
            .bound_note(&self.app)
            .ok_or("The note binding changed.")?;
        if !prompt.request.choose && self.app.research_note()?.as_ref() != Some(&note) {
            return Err("The pinned note changed.".into());
        }
        let current = self.clip_destination(note)?;
        if current.admission != offered.admission || !current.handle.same_admission(&offered.handle)
        {
            return Err("The chosen note or its permission changed. Nothing was clipped.".into());
        }
        Ok(self.signing_clips(current.handle))
    }

    fn send_notebook_clip(&mut self, mut prompt: Prompt, index: usize) {
        if prompt.link.is_some() {
            if index == 0 {
                compound::begin(self, prompt)
            } else {
                self.cancel_notebook_clip(prompt)
            }
            return;
        }
        let ticket = prompt.call.ticket().clone();
        let entry = prompt.request.entry;
        let result = self
            .confirm_notebook_clip(&prompt, index)
            .and_then(|handle| handle.insert_command(prompt.clip, ticket.clone()));
        match result {
            Ok(replies) => self.notebook.writes.push(Write {
                link: None,
                entry,
                call: prompt.call,
                replies,
            }),
            Err(message) => {
                let _ = prompt
                    .call
                    .finish(ticket, NATIVE, End::Refused(message.clone()), ());
                self.app
                    .finish_notebook_clip(entry, ShellOutcome::Rejected { message });
            },
        }
    }

    /// Scenario observation reads held Map statements independently of
    /// ticket completion or transcript text.
    pub(super) fn pinned_citation_count(&self) -> Option<usize> {
        use mere::profile::core;
        let note = self.app.research_note().ok()??;
        let g = self.app.graph_runtimes.canvas(note.graph)?.graph();
        let id = g.shown_resource_id(g.get_node_key_by_id(note.member)?)?;
        let author = g.write_author().asserter_iri();
        Some(
            g.resource_relations()
                .filter(|(_, from, _, _)| *from == id)
                .flat_map(|(_, _, _, payload)| payload.held_semantic_statements())
                .filter(|s| {
                    s.predicate == core::iri(core::ids::REL_CITES)
                        && s.provenance_iri.as_deref() == Some(author.as_str())
                })
                .count(),
        )
    }

    pub(super) fn drain_notebook_commands(&mut self) {
        if self.notebook.prompt.as_ref().is_some_and(|p| {
            !self.app.omnibar.open
                || !matches!(self.app.omnibar.mode,
                OmnibarMode::ClipDestination { prompt, .. } if prompt == p.id)
        }) && let Some(prompt) = self.notebook.prompt.take()
        {
            self.cancel_notebook_clip(prompt);
        }
        let mut changed = false;
        let mut save_graph = false;
        self.notebook.writes.retain_mut(|write| {
            let Some(outcome) = write.poll_with(Some(&mut self.app)) else {
                return true;
            };
            save_graph |= matches!(
                outcome,
                ShellOutcome::Compound {
                    link: authoring_host::Outcome::Applied(_),
                    ..
                }
            );
            self.app.finish_notebook_clip(write.entry, outcome);
            changed = true;
            false
        });
        if save_graph {
            self.run_effects(vec![crate::action::Effect::SaveSession]);
        }
        if changed {
            self.request_redraw();
        }
    }
}

impl Write {
    #[cfg(test)]
    fn poll(&mut self) -> Option<ShellOutcome> {
        self.poll_with(None)
    }

    fn poll_with(&mut self, app: Option<&mut crate::app::App>) -> Option<ShellOutcome> {
        let (ticket, status) = match self.replies.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                (self.call.ticket().clone(), KnotClipStatus::Unconfirmed)
            },
        };
        let message = status.label();
        let (end, outcome) = match status {
            KnotClipStatus::Saved => (End::Done, ShellOutcome::Completed { summary: message }),
            KnotClipStatus::Stale => (End::Stale, ShellOutcome::Rejected { message }),
            KnotClipStatus::Rejected(_) => (
                End::Refused(message.clone()),
                ShellOutcome::Rejected { message },
            ),
            KnotClipStatus::AppendPresent { revision } => (
                End::Incomplete(message),
                ShellOutcome::AppendPresent { revision },
            ),
            KnotClipStatus::SavedWithoutContinuity { revision } => (
                End::Incomplete(message),
                ShellOutcome::SavedWithoutContinuity { revision },
            ),
            KnotClipStatus::SavedWithoutCitation { revision } => (
                End::Incomplete(message),
                ShellOutcome::SavedWithoutCitation { revision },
            ),
            KnotClipStatus::Ready | KnotClipStatus::Sending => return None,
            KnotClipStatus::Unconfirmed => (End::Incomplete(message), ShellOutcome::Unconfirmed),
        };
        let (end, outcome) = if let Some(link) = &self.link {
            let outcome =
                if &ticket == self.call.ticket() && link.request_id == self.call.request_id() {
                    outcome
                } else {
                    ShellOutcome::Unconfirmed
                };
            let result = compound::finish(app?, link, outcome);
            let end = match &result {
                ShellOutcome::Compound {
                    link: authoring_host::Outcome::Applied(()),
                    ..
                } => End::Done,
                _ => End::Incomplete("See note and link results".into()),
            };
            // A foreign ticket cannot publish a graph edit or complete another call.
            if &ticket != self.call.ticket() {
                return Some(result);
            }
            (end, result)
        } else {
            (end, outcome)
        };
        Some(match self.call.finish(ticket, NATIVE, end, outcome) {
            Ok(done) => done.result,
            Err(_) => ShellOutcome::Unconfirmed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn direct_clip_needs_a_selected_range_not_document_fallback() {
        assert!(!exact_selection(None, "whole document"));
        assert!(!exact_selection(Some("{}"), "unknown"));
        assert!(exact_selection(Some(r#"{"type":"text-position","start":1,"end":4}"#), "tea"));
        assert!(!exact_selection(Some(r#"{"type":"text-position","start":4,"end":4}"#), "tea"));
        let dom = r#"{"type":"dom-range","anchor":{"path":[0],"offset":1},"focus":{"path":[0],"offset":4},"quote":"tea"}"#;
        assert!(exact_selection(Some(dom), "tea"));
        assert!(!exact_selection(Some(dom), "coffee"));
    }

    #[test]
    fn notebook_picker_shows_filenames_and_distinguishes_namesakes() {
        let names = destination_labels(
            [
                "file:///home/user/Field%20notes.djot",
                "file:///work/journal.djot",
                "file:///home/journal.djot",
            ]
            .into_iter(),
        );
        assert_eq!(names[0], "Clip once to Field notes.djot");
        assert!(names[1].starts_with("Clip once to journal.djot"));
        assert_ne!(names[1], names[2]);
    }

    fn begin() -> Pending {
        let offer = operation(false).offer(2, NATIVE).unwrap();
        let request = offer.invocation().clone();
        offer.activate(&request, NATIVE).unwrap()
    }

    #[test]
    fn notebook_does_not_complete_on_enqueue_or_accept_someone_elses_reply() {
        let (send, replies) = mpsc::channel();
        let mut write = Write {
            link: None,
            entry: ShellEntryId(7),
            call: begin(),
            replies,
        };
        assert_eq!(write.poll(), None);
        send.send((begin().ticket().clone(), KnotClipStatus::Saved))
            .unwrap();
        assert_eq!(write.poll(), Some(ShellOutcome::Unconfirmed));
    }

    #[test]
    fn notebook_lost_confirmation_and_a_saved_passage_are_not_rejections() {
        for status in [
            None,
            Some(KnotClipStatus::SavedWithoutCitation {
                revision: "R".into(),
            }),
        ] {
            let (send, replies) = mpsc::channel();
            let mut write = Write {
                link: None,
                entry: ShellEntryId(9),
                call: begin(),
                replies,
            };
            let expected = if let Some(status) = status {
                send.send((write.call.ticket().clone(), status)).unwrap();
                ShellOutcome::SavedWithoutCitation {
                    revision: "R".into(),
                }
            } else {
                ShellOutcome::Unconfirmed
            };
            drop(send);
            assert_eq!(write.poll(), Some(expected));
        }
    }
}
