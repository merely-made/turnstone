//! A Map edit enters the existing editor at an exact range. Only the
//! editor can save a version. References and captures remain on the old one.
use super::*;
use chirograph::document::{Reading, Selector, Target};

fn line_bounds(p: &chirograph::document::Part) -> Option<std::ops::Range<usize>> {
    p.selectors.iter().find_map(|s| {
        let Selector::Native { scheme, value } = s else {
            return None;
        };
        if scheme != "source-utf8/1" {
            return None;
        }
        let (a, b) = value.split_once(':')?;
        Some(a.parse().ok()?..b.parse().ok()?)
    })
}

fn local_selection(doc: &Reading, range: std::ops::Range<usize>) -> Result<Vec<Target>, String> {
    let mut targets = vec![];
    for p in &doc.parts {
        let Some(line) = line_bounds(p) else { continue };
        let a = range.start.max(line.start);
        let b = range.end.min(line.end);
        if a >= b {
            continue;
        }
        let first = a - line.start;
        let last = b - line.start;
        let text = p
            .text
            .as_deref()
            .and_then(|s| s.get(first..last))
            .ok_or("Source changed")?;
        let mut t = Target::part(&doc.edition, &p.id);
        t.selectors.push(Selector::Text {
            unit: "utf8".into(),
            start: first as u64,
            end: last as u64,
            quote: text.into(),
            prefix: String::new(),
            suffix: String::new(),
        });
        targets.push(t);
    }
    if targets.is_empty() {
        return Err("Select a saved passage in the note".into());
    }
    Ok(targets)
}

fn source_reading(address: &str, text: &str) -> Result<Reading, String> {
    let mut reading = document_readers::Source {
        owner: "turnstone.knot",
        address,
        media_type: "text/x-knot",
        bytes: text.as_bytes(),
        body: text,
    }
    .read()?;
    reading.edition.representation = "observed".into();
    for p in &mut reading.parts {
        if line_bounds(p).is_some() {
            p.actions.insert("edit".into());
        }
    }
    Ok(document_readers::with_document(reading))
}

/// A review belongs to this open editor, not every subscriber to the same file.
pub(crate) struct KnotPair {
    registration: u64,
    handle: KnotClipHandle,
}

impl KnotPair {
    pub(crate) fn target(&self) -> &str {
        self.handle.target()
    }

    pub(crate) fn same_admission(&self, current: &Self) -> bool {
        self.registration == current.registration && self.handle.same_admission(&current.handle)
    }

    pub(crate) fn review(
        self,
        current: Option<&Self>,
        accepted: bool,
        deadline: Instant,
        quote: crate::document_parts::citation::Citation,
    ) -> Result<KnotClipHandle, String> {
        if !accepted {
            return Err("Insertion declined".into());
        }
        if Instant::now() >= deadline || !current.is_some_and(|other| self.same_admission(other)) {
            return Err("Pairing expired or note changed".into());
        }
        self.handle.insert(quote.into_document_clip()?)?;
        Ok(self.handle)
    }
}

impl KnotDocumentSession {
    pub(crate) fn pair_admission(&self, address: &str) -> Result<KnotPair, String> {
        self.check_part_source(address)?;
        Ok(KnotPair {
            registration: self.registration,
            handle: self.research_clip_handle()?,
        })
    }

    pub(crate) fn check_part_source(&self, address: &str) -> Result<(), String> {
        let state = self.runner.state();
        if self.visiting
            || self.address != address
            || state.status != AuthoringStatus::Current
            || state.editor.input().composition().is_some()
            || state.editor.is_dirty()
        {
            return Err("Open the owned note and save changes before selecting a revision".into());
        }
        Ok(())
    }

    pub(crate) fn part_reading(&self, address: &str) -> Result<Reading, String> {
        self.check_part_source(address)?;
        source_reading(address, self.runner.state().editor.source())
    }

    pub(crate) fn part_selection(&self, doc: &Reading) -> Result<Vec<Target>, String> {
        let s = self
            .retained_selection()
            .ok_or("Select a saved passage in the note")?;
        let current = self.part_reading(&doc.edition.resource)?;
        if current.edition != doc.edition {
            return Err("The note changed. Refresh parts.".into());
        }
        local_selection(doc, s.start..s.end)
    }

    pub(crate) fn edit_part(&mut self, t: &Target) -> Result<(), String> {
        self.drain_events();
        let doc = self.part_reading(&t.edition.resource)?;
        if !doc.contains(t) {
            return Err("The note changed. Refresh parts before editing.".into());
        }
        let part = doc
            .parts
            .iter()
            .find(|p| p.id == t.part)
            .ok_or("Missing part")?;
        let line = line_bounds(part).ok_or("Select a source line to edit")?;
        let body = part.text.as_deref().ok_or("Not a text selection")?;
        let range = match t.selectors.as_slice() {
            [] => line,
            [selector] => {
                let slice = selector.excerpt(body).ok_or("Source changed")?;
                let start = line.start + (slice.as_ptr() as usize - body.as_ptr() as usize);
                start..start + slice.len()
            },
            _ => return Err("Select one passage".into()),
        };
        if self.source_control().is_none() {
            return Err("Open the note's source editor".into());
        }
        self.select_citation_range(range);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knot_document_parts_use_the_saved_offsets_not_first_matching_words() {
        let doc = source_reading("file:///notes/one.knot", "one\none\nα!").unwrap();
        let ts = local_selection(&doc, 4..10).unwrap();
        assert_eq!(ts.len(), 2);
        assert_eq!(ts[0].part, "line:1");
        assert_eq!(ts[1].selectors[0].excerpt("α!"), Some("α"));
        assert!(ts.iter().all(|t| doc.contains(t)));
        let edited = source_reading("file:///notes/one.knot", "one\ntwo\nα!").unwrap();
        assert!(!edited.contains(&ts[0]));
        assert!(local_selection(&doc, 4..9).is_err());
    }
}
