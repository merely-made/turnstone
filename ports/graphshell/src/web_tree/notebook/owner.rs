//! Browser-local Knot owner. The journal and the user's note text never
//! become ordinary Map properties or the payload of a sync operation.
use cambium::{CaretAffinity, CaretPosition, CaretSelection, TextCommand};
use knot_document::{KnotDocumentIntentV1, KnotDocumentSession};
use muniment::{Backend, IndexedDbBackend, Reads, WriteOp};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{cell::Cell, rc::Rc};
use turnstone::document_parts::citation::Citation;
use uuid::Uuid;

type Result<T> = std::result::Result<T, String>;
pub type Scope = (Uuid, String);

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Passage {
    pub source: Citation,
    pub evidence_uri: String,
    /// Offsets in the saved Markdown at this revision, not a live cursor.
    pub revision: u64,
    pub range: std::ops::Range<usize>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub id: Uuid,
    pub title: String,
    pub revision: u64,
    pub source: String,
    pub passages: Vec<Passage>,
}
impl Snapshot {
    pub fn address(&self) -> String {
        format!("knot://local/{}.md", self.id)
    }
    pub fn new(title: &str) -> Result<Self> {
        if title.trim().is_empty() {
            return Err("Name the note".into());
        }
        Ok(Self {
            id: Uuid::new_v4(),
            title: title.trim().to_owned(),
            revision: 0,
            source: String::new(),
            passages: vec![],
        })
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub call: Uuid,
    pub note: Uuid,
    pub base: u64,
    pub installed: u64,
    pub sha256: String,
    pub citations: usize,
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Library {
    notes: Vec<Snapshot>,
    pin: Option<Uuid>,
    last: Option<Receipt>,
}
pub struct Review {
    scope: Scope,
    before: Option<Vec<u8>>,
    next: Library,
    pub receipt: Receipt,
}
impl Review {
    pub fn preview(&self) -> &Snapshot {
        self.next
            .notes
            .iter()
            .find(|n| n.id == self.receipt.note)
            .expect("reviewed note")
    }
}
#[derive(Clone)]
pub struct Owner {
    pub scope: Scope,
    db: IndexedDbBackend,
    key: String,
    bytes: Option<Vec<u8>>,
    current: Library,
}
fn edit(original: &Snapshot, range: std::ops::Range<usize>, value: String) -> Result<String> {
    let mut session = KnotDocumentSession::scratch(original.address(), original.source.clone());
    let caret = |byte| CaretPosition {
        byte,
        affinity: CaretAffinity::Downstream,
    };
    let selection = CaretSelection {
        anchor: caret(range.start),
        focus: caret(range.end),
    };
    session
        .apply(KnotDocumentIntentV1::Edit(TextCommand::SetSelection(
            selection,
        )))
        .map_err(|e| format!("Knot refused selection: {e:?}"))?;
    let base = session.source_snapshot();
    let proposal = session.propose_selection_edit(&base, selection, value)?;
    session.apply_source_proposal(&proposal, selection)?;
    Ok(session.source_snapshot().source().to_owned())
}
impl Owner {
    pub async fn load(db: IndexedDbBackend, scope: Scope) -> Result<Self> {
        let key = format!("turnstone/knot/v1/{}/{}", scope.0, scope.1);
        let bytes = db.get(&key).await.map_err(|e| e.to_string())?;
        let current: Library = match &bytes {
            None => Library::default(),
            Some(raw) => {
                serde_json::from_slice(raw).map_err(|e| format!("Notebook unreadable: {e}"))?
            },
        };
        let mut seen = std::collections::BTreeSet::new();
        for n in &current.notes {
            if n.id.is_nil() || n.revision == 0 || !seen.insert(n.id) {
                return Err("Invalid Knot note identity".into());
            }
        }
        if current.pin.is_some_and(|id| !seen.contains(&id)) {
            return Err("Pinned Knot note missing".into());
        }
        Ok(Self {
            scope,
            db,
            key,
            bytes,
            current,
        })
    }
    pub fn writable(&self) -> bool {
        !self.db.is_read_only()
    }
    pub fn notes(&self) -> &[Snapshot] {
        &self.current.notes
    }
    pub fn pinned(&self) -> Option<Uuid> {
        self.current.pin
    }
    pub fn snapshot(&self, id: Uuid) -> Result<Snapshot> {
        self.notes()
            .iter()
            .find(|n| n.id == id)
            .cloned()
            .ok_or_else(|| "Note unavailable".into())
    }
    pub fn replace(&self, base: &Snapshot, body: String, pin: bool) -> Result<Review> {
        let mut note = base.clone();
        if base.source != body {
            note.source = edit(base, 0..base.source.len(), body)?
        }
        self.review(base, note, pin)
    }
    pub fn append(&self, base: &Snapshot, quotes: &[Citation], pin: bool) -> Result<Review> {
        if quotes.is_empty() {
            return Err("A passage is required".into());
        }
        let mut next = base.clone();
        let rev = base.revision.checked_add(1).ok_or("Revision exhausted")?;
        let mut suffix = String::new();
        for quote in quotes {
            let (body, evidence_uri) = quote.notebook_append()?;
            // Match KnotClipAppend's Markdown boundary, including CRLF.
            let previous = if suffix.is_empty() {
                base.source.as_str()
            } else {
                &suffix
            };
            if !previous.is_empty()
                && !previous.ends_with("\n\n")
                && !previous.ends_with("\r\n\r\n")
            {
                if !previous.ends_with('\n') {
                    suffix.push('\n')
                }
                suffix.push('\n');
            }
            let start = base.source.len() + suffix.len();
            suffix.push_str(body.trim());
            let end = base.source.len() + suffix.len();
            suffix.push('\n');
            next.passages.push(Passage {
                source: quote.clone(),
                evidence_uri,
                revision: rev,
                range: start..end,
            });
        }
        let end = base.source.len();
        next.source = edit(base, end..end, suffix)?;
        self.review(base, next, pin)
    }
    fn review(&self, base: &Snapshot, mut note: Snapshot, pin: bool) -> Result<Review> {
        if !self.writable() {
            return Err("Read-only notebook".into());
        }
        let mut next = self.current.clone();
        if base.revision == 0 {
            if next.notes.iter().any(|n| n.id == base.id)
                || !base.source.is_empty()
                || !base.passages.is_empty()
            {
                return Err("Not a new note".into());
            }
        } else if self.snapshot(base.id)? != *base {
            return Err("Note changed · reopen it".into());
        }
        note.revision = base.revision.checked_add(1).ok_or("Revision exhausted")?;
        let receipt = Receipt {
            call: Uuid::new_v4(),
            note: note.id,
            base: base.revision,
            installed: note.revision,
            sha256: Sha256::digest(note.source.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            citations: note.passages.len(),
        };
        if pin {
            next.pin = Some(note.id);
        }
        if let Some(slot) = next.notes.iter_mut().find(|n| n.id == note.id) {
            *slot = note;
        } else {
            next.notes.push(note);
        }
        next.last = Some(receipt.clone());
        Ok(Review {
            scope: self.scope.clone(),
            before: self.bytes.clone(),
            next,
            receipt,
        })
    }
    /// Compare and write inside *one* IndexedDB transaction. A durable
    /// acknowledgement must identify this call and its exact postimage.
    pub async fn commit(&mut self, review: Review) -> Result<Receipt> {
        if !self.writable()
            || review.scope != self.scope
            || review.before != self.bytes
            || review.next.last.as_ref() != Some(&review.receipt)
        {
            return Err("Notebook or authorization changed · nothing written".into());
        }
        let key = self.key.clone();
        let bytes = serde_json::to_vec(&review.next).map_err(|e| e.to_string())?;
        let value = bytes.clone();
        let before = review.before;
        let matched = Rc::new(Cell::new(false));
        let accepted = matched.clone();
        self.db
            .transact_reading(
                Reads {
                    keys: vec![key.clone()],
                    ..Default::default()
                },
                Box::new(move |db| {
                    if !matches!(db.get(&key),Ok(raw) if raw==before) {
                        return vec![];
                    }
                    accepted.set(true);
                    vec![WriteOp::Put { key, value }]
                }),
            )
            .await
            .map_err(|_| {
                "Notebook write unconfirmed. Reload and check the note before trying again."
                    .to_owned()
            })?;
        if !matched.get() {
            return Err("Notebook changed · nothing written. Reload before editing.".into());
        }
        let installed = self.db.get(&self.key).await;
        if !matches!(installed,Ok(Some(ref actual)) if actual==&bytes) {
            return Err("Notebook write unconfirmed. Check the note before trying again.".into());
        }
        self.bytes = Some(bytes);
        self.current = review.next;
        Ok(review.receipt)
    }
}
