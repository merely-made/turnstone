//! An offer is a witness, not a copy of the clipboard. Match the exact
//! showing again, including an occurrence of repeated text.
use super::*;
use reading::zoom::Showing;
use turnstone::document_parts::{self as parts, Target, citation::Citation};

#[derive(Clone, PartialEq, Eq)]
enum Origin {
    Select(Showing),
    Passage(Showing),
    Parts,
}
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Source {
    pub member: Uuid,
    pub quotes: Vec<Citation>,
    origin: Origin,
}
fn in_document(
    member: Uuid,
    doc: &parts::Reading,
    targets: Vec<Target>,
    origin: Origin,
) -> Result<Source, String> {
    if targets.is_empty() {
        return Err("Select a passage first".into());
    }
    let quotes = targets
        .into_iter()
        .map(|target| {
            let text = parts::selected_text(doc, &target)?;
            let citation = Citation { target, text };
            citation.validate()?;
            Ok(citation)
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Source {
        member,
        quotes,
        origin,
    })
}
fn selected(p: &TreePage, s: Showing) -> Result<Source, String> {
    let slot = s.slot(p).ok_or("Showing changed")?;
    let held = slot.borrow();
    let session = held.part_session().ok_or("Reader unavailable")?;
    let doc = reading::held_parts(&p.shared, s.document)?;
    let targets = parts::session_targets(&doc, session)?;
    in_document(s.document, &doc, targets, Origin::Select(s))
}
fn on_map(p: &TreePage) -> Result<Source, String> {
    let targets = p
        .shared
        .parts
        .borrow_mut()
        .get(document_parts::PANE)
        .selected()
        .to_vec();
    let mut quotes = vec![];
    let mut member = None;
    for t in targets {
        let (m, bytes) = document_parts::material(&p.shared, &t)?;
        if member.replace(m).is_some_and(|prev| prev != m) {
            return Err("Select material from one page".into());
        }
        let citation = Citation {
            target: t,
            text: String::from_utf8(bytes).map_err(|_| "Select text")?,
        };
        citation.validate()?;
        quotes.push(citation);
    }
    Ok(Source {
        member: member.ok_or("Select a passage in Read or on Map")?,
        quotes,
        origin: Origin::Parts,
    })
}

impl Source {
    pub fn chosen_in(&self, showing: Option<Showing>) -> bool {
        matches!(self.origin, Origin::Passage(s) if Some(s) == showing)
    }
    pub fn capture(p: &TreePage, showing: Option<Showing>) -> Result<Self, String> {
        if let Some(s) = showing {
            reading::require_private_source(&p.shared, s.document)?;
            return selected(p, s);
        }
        on_map(p)
    }
    pub fn check(&self, p: &TreePage) -> Result<(), String> {
        reading::require_private_source(&p.shared, self.member)?;
        let fresh = match self.origin {
            Origin::Parts => on_map(p)?,
            Origin::Select(s) | Origin::Passage(s) => {
                if Showing::get(p, s.access) != Some(s) {
                    return Err("The page or showing changed".into());
                }
                if matches!(self.origin, Origin::Select(_)) {
                    selected(p, s)?
                } else {
                    let target = &self.quotes[0].target;
                    let doc = reading::matching_parts(&p.shared, self.member, target)?;
                    in_document(self.member, &doc, vec![target.clone()], self.origin.clone())?
                }
            },
        };
        if *self != fresh {
            return Err("Selection changed · choose it again".into());
        }
        let canvas = p.shared.canvas.borrow();
        if canvas
            .graph()
            .get_node_by_id(self.member)
            .is_none_or(|(_, n)| n.url() != self.url())
        {
            return Err("Source no longer belongs to this Map".into());
        }
        Ok(())
    }
    pub fn url(&self) -> &str {
        &self.quotes[0].target.edition.resource
    }
}

/// Some retained readers publish parts but do not expose native selection.
/// Ask for a specific identified part instead of guessing from the text.
pub(super) fn choices(p: &TreePage, showing: Option<Showing>) -> Result<Vec<Source>, String> {
    let s = showing.ok_or("Open a page in Read or select a passage on Map")?;
    reading::require_private_source(&p.shared, s.document)?;
    let doc = reading::held_parts(&p.shared, s.document)?;
    let mut list = vec![];
    for part in &doc.parts {
        if part.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            continue;
        }
        let t = Target::part(&doc.edition, &part.id);
        if let Ok(v) = in_document(s.document, &doc, vec![t], Origin::Passage(s)) {
            list.push(v)
        }
    }
    if list.is_empty() {
        return Err("This page has no available text passages".into());
    }
    Ok(list)
}
