//! A reviewed selection has new public names. Only its maker's personal
//! graph knows which original selections those names stand for. In particular
//! neither an annotation nor a Point supplies an address for us to open.
use super::{Graph, LedgerEdit, Selector, Target, embedded, ledger, reference};
use graphshell_client::remote::parts::{Anchor, Selection, View, digest};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const FACET: &str = "turnstone.document.contributed-parts.v1";
const ABSENT: &str = "Original not in this personal Map · the reviewed selection is unchanged";

#[derive(Serialize, Deserialize)]
pub struct ContributorIndex {
    fingerprint: chirograph::ContentHash,
    author: String,
    originals: Vec<Target>,
}

impl ContributorIndex {
    /// Only the private capture path calls this, in the very order shown
    /// for review. Never derive correspondences by comparing quoted text.
    pub fn capture(
        data: &Selection,
        originals: impl IntoIterator<Item = Target>,
    ) -> Result<Self, String> {
        let mut originals: Vec<_> = originals.into_iter().map(reference).collect();
        if originals.is_empty() || originals.len() != data.reading.parts.len() {
            return Err("Incomplete private return addresses".into());
        }
        for t in &mut originals {
            let url = &mut t.edition.resource;
            if embedded::embedded(url) {
                *url = embedded::identity(url);
            }
        }
        Ok(Self {
            fingerprint: digest(data)?,
            author: String::new(),
            originals,
        })
    }

    pub fn save(mut self, graph: &Graph) -> Result<LedgerEdit, String> {
        self.author = graph.write_author().asserter_iri().to_string();
        let mut entries: Vec<Self> = ledger::read(graph, FACET)?;
        if let Some(old) = entries
            .iter()
            .find(|e| e.fingerprint == self.fingerprint && e.author == self.author)
        {
            if old.originals != self.originals {
                return Err("Ambiguous private return addresses".into());
            }
        } else {
            entries.push(self);
        }
        LedgerEdit::new(graph, FACET, entries)
    }
}

/// Constructed only by a local explicit source action on an admitted link
/// or annotation. No queue of incoming peer events can drive this action.
pub struct ReturnRequest {
    fingerprint: chirograph::ContentHash,
    position: usize,
    extent: Option<Selector>,
    text: Option<String>,
}

impl ReturnRequest {
    pub fn association(
        view: &View,
        id: Uuid,
        anchor: &Anchor,
        data: &Selection,
    ) -> Result<Self, String> {
        let item = view.item(anchor.key)?;
        if !item.available
            || item.contributor != view.actor
            || !view
                .associations
                .iter()
                .any(|a| a.id == id && a.anchors.contains(anchor))
            || !data.resolves(&anchor.target)
            || digest(&(anchor.key, data))? != item.resource
        {
            return Err("Reopen your original contribution and review the annotation".into());
        }
        let position = data
            .reading
            .parts
            .iter()
            .position(|p| p.id == anchor.target.part)
            .ok_or("Unknown disclosed part")?;
        let extent = match anchor.target.selectors.as_slice() {
            [] => None,
            [one] => Some(one.clone()),
            _ => return Err("Cannot translate a compound range to the original".into()),
        };
        Ok(Self {
            fingerprint: digest(data)?,
            position,
            text: if matches!(extent, Some(Selector::Text { .. })) {
                data.reading.parts[position].text.clone()
            } else {
                None
            },
            extent,
        })
    }

    pub fn original(&self, graph: &Graph) -> Result<Target, String> {
        let entries: Vec<ContributorIndex> = ledger::read(graph, FACET)?;
        let author = graph.write_author().asserter_iri().to_string();
        let mut found = entries
            .iter()
            .filter(|e| e.author == author && e.fingerprint == self.fingerprint);
        let mut original = found
            .next()
            .and_then(|e| e.originals.get(self.position))
            .cloned()
            .ok_or(ABSENT)?;
        if found.next().is_some() {
            return Err("Ambiguous stored selection".into());
        }
        if original
            .edition
            .resource
            .starts_with("urn:turnstone:embedded:")
        {
            original.edition.resource = graph
                .nodes()
                .map(|(_, node)| node.url())
                .find(|url| {
                    embedded::embedded(url) && embedded::identity(url) == original.edition.resource
                })
                .ok_or(ABSENT)?
                .to_owned();
        }
        self.translate(original)
    }

    fn translate(&self, captured: Target) -> Result<Target, String> {
        let mut original = crate::document_parts::media::return_target(captured.clone());
        let extent = self.extent.as_ref();
        let unsupported = "This extent is exact only in the reviewed selection";
        let overflow = "Invalid original extent";
        let selection = match extent {
            Some(Selector::Text {
                unit, start, end, ..
            }) if unit == "scalar" => {
                let text = self.text.as_deref().ok_or(unsupported)?;
                let (unit, offset) = match original.selectors.as_slice() {
                    [] => ("scalar", 0),
                    [Selector::Text { unit, start, .. }] => (unit.as_str(), *start),
                    _ => return Err(unsupported.into()),
                };
                let pos = |n: u64| {
                    let n = usize::try_from(n).ok()?;
                    if n > text.chars().count() {
                        return None;
                    }
                    let prefix = text.chars().take(n);
                    let count = match unit {
                        "utf16" => prefix.map(char::len_utf16).sum(),
                        "utf8" => prefix.map(char::len_utf8).sum(),
                        "scalar" => n,
                        _ => return None,
                    };
                    offset.checked_add(count as u64)
                };
                Selector::Text {
                    unit: unit.into(),
                    start: pos(*start).ok_or(overflow)?,
                    end: pos(*end).ok_or(overflow)?,
                    quote: String::new(),
                    prefix: String::new(),
                    suffix: String::new(),
                }
            },
            Some(Selector::Time {
                start, end, rate, ..
            }) => {
                let [
                    Selector::Time {
                        track,
                        start: offset,
                        end: limit,
                        rate: source_rate,
                    },
                ] = original.selectors.as_slice()
                else {
                    return Err(unsupported.into());
                };
                let time = |n: u64| {
                    let product = u128::from(n) * u128::from(*source_rate);
                    let scale = u128::from(*rate);
                    if scale == 0 || product % scale != 0 {
                        return None;
                    }
                    offset
                        .checked_add(u64::try_from(product / scale).ok()?)
                        .filter(|v| v <= limit)
                };
                Selector::Time {
                    track: track.clone(),
                    start: time(*start).ok_or(unsupported)?,
                    end: time(*end).ok_or(unsupported)?,
                    rate: *source_rate,
                }
            },
            region @ (Some(Selector::Region { .. }) | None) => {
                // Image crops retain an exact translation. A viewport shot
                // can span many elements; do not guess a document rectangle.
                let Some(
                    [
                        Selector::Region {
                            x,
                            y,
                            width,
                            height,
                            ..
                        },
                        Selector::Native { scheme, value },
                    ],
                ) = captured.selectors.get(original.selectors.len()..)
                else {
                    return if region.is_none() {
                        Ok(original)
                    } else {
                        Err(unsupported.into())
                    };
                };
                if scheme != "turnstone.crop/v2"
                    || serde_json::from_str::<serde_json::Value>(value)
                        .ok()
                        .is_none_or(|v| v["space"] != "image-pixels")
                {
                    return if region.is_none() {
                        Ok(original)
                    } else {
                        Err(unsupported.into())
                    };
                }
                let (dx, dy, w, h) = match region {
                    Some(Selector::Region {
                        x,
                        y,
                        width,
                        height,
                        ..
                    }) => (*x, *y, *width, *height),
                    _ => (0, 0, *width, *height),
                };
                Selector::Region {
                    space: "image-pixels".into(),
                    x: x.checked_add(dx).ok_or(overflow)?,
                    y: y.checked_add(dy).ok_or(overflow)?,
                    width: w,
                    height: h,
                }
            },
            _ => return Err(unsupported.into()),
        };
        original.selectors = vec![selection];
        Ok(original)
    }
}

#[cfg(test)]
mod tests;
