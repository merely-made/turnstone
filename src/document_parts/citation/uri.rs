//! V2's position selectors address the retained quote. The evidence URI
//! separately records the fixed, original reading, inclusion and coordinates.
//! This is private metadata, never a navigation or fetch address.
use super::{Citation, Selector};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as BASE};

const PREFIX: &str = "urn:turnstone:selection:v1:";
const MAX_URI: usize = 8 * 1024;
const TOO_LARGE: &str =
    "Exact citation exceeds Knot's 8 KiB address limit · select a shorter passage";

impl Citation {
    pub(super) fn knot_uri(&self) -> Result<String, String> {
        self.validate()?;
        let t = &self.target;
        if t.edition.owner.is_empty()
            || t.edition.profile.is_empty()
            || t.edition.representation.is_empty()
            || t.inclusion.iter().any(String::is_empty)
            || self.review().contains('\0')
        {
            return Err("Incomplete citation identity".into());
        }
        match t.selectors.as_slice() {
            [] => {},
            [
                Selector::Text {
                    unit, start, end, ..
                },
            ] => {
                let extent = match unit.as_str() {
                    "scalar" => self.text.chars().count(),
                    "utf8" => self.text.len(),
                    "utf16" => self.text.encode_utf16().count(),
                    _ => return Err("Unsupported quotation units".into()),
                };
                if end.checked_sub(*start) != Some(extent as u64) {
                    return Err("Quote does not match its original extent".into());
                }
            },
            _ => return Err("Select one exact textual passage".into()),
        }
        let bytes = serde_json::to_vec(t).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_URI {
            return Err(TOO_LARGE.into());
        }
        let uri = format!(
            "{PREFIX}{}:{}",
            blake3::hash(self.text.as_bytes()).to_hex(),
            BASE.encode(bytes)
        );
        if uri.len() > MAX_URI {
            return Err(TOO_LARGE.into());
        }
        Ok(uri)
    }

    #[cfg(all(feature = "authoring", not(target_arch = "wasm32")))]
    pub(crate) fn from_knot(record: &knot::KnotClipCitation) -> Result<Option<Self>, String> {
        use chirograph::{KnotClipArtifactRoleV1::ObservedRepresentation, KnotClipSelectorV1};
        let invalid = "Knot's retained quote and original part address disagree";
        if !record
            .evidence
            .iter()
            .any(|a| a.canonical_uri.starts_with(PREFIX))
        {
            // Older hash-only identifiers can't be upgraded by text matching.
            return Ok(None);
        }
        let [artifact] = record.evidence.as_slice() else {
            return Err(invalid.into());
        };
        let uri = &artifact.canonical_uri;
        if artifact.role != ObservedRepresentation || uri.len() > MAX_URI {
            return Err(invalid.into());
        }
        let (_, data) = uri
            .strip_prefix(PREFIX)
            .and_then(|rest| rest.split_once(':'))
            .ok_or(invalid)?;
        let bytes = BASE.decode(data).map_err(|_| invalid)?;
        let target = serde_json::from_slice(&bytes).map_err(|_| invalid)?;
        let [
            KnotClipSelectorV1::TextPosition {
                artifact_role: ObservedRepresentation,
                start: 0,
                end,
            },
            KnotClipSelectorV1::TextQuote {
                artifact_role: ObservedRepresentation,
                exact,
                ..
            },
        ] = record.selectors.as_slice()
        else {
            return Err(invalid.into());
        };
        if *end != exact.chars().count() as u64 {
            return Err(invalid.into());
        }
        let exact = Self {
            target,
            text: record.read_passage(0, exact.as_bytes())?,
        };
        if exact.target.edition.resource != record.source_url || exact.knot_uri()? != *uri {
            return Err(invalid.into());
        }
        Ok(Some(exact))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_parts::citation::pairing::Ticket;
    use chirograph::document::{Edition, Target};

    #[test]
    fn exact_address_accepts_unicode_units_and_refuses_an_oversize_instead_of_truncating() {
        let mut q = Citation {
            target: Target::part(&Edition::new("turnstone", "file:///a", "3", "dom"), "leaf"),
            text: "Δ🪶".into(),
        };
        for (unit, count) in [("scalar", 2), ("utf16", 3), ("utf8", 6), ("scalar", 3)] {
            q.target.selectors = vec![Selector::Text {
                unit: unit.into(),
                start: 20,
                end: 20 + count,
                quote: q.text.clone(),
                prefix: "a".into(),
                suffix: "b".into(),
            }];
            assert_eq!(q.knot_uri().is_ok(), !(unit == "scalar" && count == 3));
        }
        q.target.selectors.clear();
        q.target.inclusion = vec!["use".repeat(MAX_URI)];
        assert_eq!(q.knot_uri().unwrap_err(), TOO_LARGE);
        assert_eq!(Ticket::new(12345, 0).seal(&q).unwrap_err(), TOO_LARGE);
        #[cfg(not(target_arch = "wasm32"))]
        assert_eq!(q.into_document_clip().err().unwrap(), TOO_LARGE);
    }
}
