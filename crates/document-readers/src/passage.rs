//! Bind a native reading selection to the version open on Map. Never persist a
//! surface's selection, use its clipboard, or resolve an unverified near match.
use super::*;
use inker::{DocumentFindDirection, DocumentFindQuery, DocumentSession};
use serde::Deserialize;

#[derive(Deserialize)]
struct Endpoint {
    path: Vec<usize>,
    offset: usize,
}
#[derive(Deserialize)]
struct Range {
    version: u32,
    #[serde(rename = "type")]
    _kind: String,
    anchor: Endpoint,
    focus: Endpoint,
    quote: String,
}

fn endpoint(r: &Reading, e: &Endpoint) -> Result<(usize, usize), String> {
    let index = Index::new(r)?;
    let mut current = r
        .parts
        .iter()
        .find(|p| p.kind == "dom.document")
        .ok_or("No DOM in this reading")?;
    for n in &e.path {
        current = index.edges_from(&current.id).iter()
            .filter(|edge|edge.kind=="contains")
            .filter_map(|edge|index.part(&edge.to))
            .find(|p|p.selectors.iter().any(|s| matches!(s,
                Selector::Native{scheme,value} if scheme=="dom-child/1" && value.parse::<usize>().ok()==Some(*n)
            ))).ok_or("The document path changed. Try Observed.")?;
    }
    if current.kind != "dom.text" {
        return Err("Selection is outside readable text".into());
    }
    let pos = r
        .parts
        .iter()
        .position(|p| p.id == current.id)
        .ok_or("Missing part")?;
    Ok((pos, e.offset))
}

fn subrange(r: &Reading, p: &Part, first: usize, last: usize) -> Result<Target, String> {
    let value = p
        .text
        .as_deref()
        .and_then(|s| s.get(first..last))
        .filter(|s| !s.is_empty())
        .ok_or("Range no longer matches a character boundary")?;
    let mut t = Target::part(&r.edition, &p.id);
    t.selectors.push(Selector::Text {
        unit: "utf8".into(),
        start: first as u64,
        end: last as u64,
        quote: value.into(),
        prefix: String::new(),
        suffix: String::new(),
    });
    Ok(t)
}

fn dom_targets(r: &Reading, range: Range, selected: &str) -> Result<Vec<Target>, String> {
    if range.version != 1 || range.quote != selected {
        return Err("Selection changed".into());
    }
    let mut a = endpoint(r, &range.anchor)?;
    let mut b = endpoint(r, &range.focus)?;
    if a > b {
        std::mem::swap(&mut a, &mut b)
    }
    let mut result = vec![];
    let mut text = String::new();
    for i in a.0..=b.0 {
        let p = &r.parts[i];
        if p.kind != "dom.text" {
            continue;
        }
        let s = p.text.as_deref().ok_or("Missing text")?;
        let start = if i == a.0 { a.1 } else { 0 };
        let end = if i == b.0 { b.1 } else { s.len() };
        if start == end && s.is_char_boundary(start) {
            continue;
        }
        let target = subrange(r, p, start, end)?;
        text.push_str(&s[start..end]);
        result.push(target);
    }
    // A layout can insert line breaks between nodes. Never silently add text
    // hidden by the layout or a control to the quote.
    let visible = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if result.is_empty() || visible(&text) != visible(selected) {
        return Err(
            "The visible selection differs from the source. Choose the parts explicitly.".into(),
        );
    }
    Ok(result)
}

fn passages(r: &Reading) -> impl Iterator<Item = &Part> {
    let dom = r.parts.iter().any(|p| p.kind == "dom.document");
    r.parts.iter().filter(move |p| {
        p.text.is_some()
            && if dom {
                p.kind == "dom.text"
            } else {
                !matches!(
                    p.kind.as_str(),
                    "inker.inline" | "source.symbol" | "sheet.formula"
                )
            }
    })
}

/// A native extent wins over quote matching. Ambiguous text is a review
/// request, not an instruction to move to the first match.
pub fn reader_targets(
    r: &Reading,
    selected: &str,
    selector: Option<&str>,
) -> Result<Vec<Target>, String> {
    if selected.trim().is_empty() {
        return Err("Select a passage in Read".into());
    }
    if let Some(s) = selector {
        let raw = serde_json::from_str::<serde_json::Value>(s).ok();
        if raw.as_ref().and_then(|v| v["type"].as_str()) == Some("dom-range") {
            let range: Range = serde_json::from_str(s).map_err(|_| "Malformed reading range")?;
            return dom_targets(r, range, selected);
        }
    }
    let mut hits = passages(r).flat_map(|p| {
        p.text
            .as_deref()
            .unwrap()
            .match_indices(selected)
            .map(move |(n, _)| (p, n))
    });
    let Some((p, n)) = hits.next() else {
        return Err("No matching part in this reading".into());
    };
    if hits.next().is_some() {
        return Err("Several matches · choose a part and use Range".into());
    }
    Ok(vec![subrange(r, p, n, n + selected.len())?])
}

pub fn session_targets<F: 'static>(
    r: &Reading,
    session: &dyn DocumentSession<F>,
) -> Result<Vec<Target>, String> {
    if session.editable_focus() {
        return Err("Control contents are not document selections".into());
    }
    let selected = session
        .selected_text()
        .filter(|s| !s.is_empty())
        .ok_or("Select a passage in Read")?;
    let clip = session.clip().filter(|c| c.text == selected);
    reader_targets(
        r,
        &selected,
        clip.as_ref().and_then(|c| c.selector.as_deref()),
    )
}

/// Resolve repeated passages by the reader's own range, otherwise use a
/// source ordinal only when the reader and the reading have the same count.
pub fn reveal_in_session<F: 'static>(
    session: &mut dyn DocumentSession<F>,
    r: &Reading,
    t: &Target,
    query: Option<&str>,
) -> Result<(), String> {
    if !r.contains(t) {
        return Err("Outdated reading".into());
    }
    let part = r
        .parts
        .iter()
        .find(|p| p.id == t.part)
        .ok_or("Missing part")?;
    let region = t
        .selectors
        .iter()
        .chain(&part.selectors)
        .find_map(|s| match s {
            Selector::Region { space, y, .. } if space == "document-css-px" => Some(*y),
            _ => None,
        });
    if let Some(y) = region {
        session.scroll_to((y as f32 - 20.).max(0.));
        if query.is_none() {
            return Ok(());
        }
    }
    let query = query
        .filter(|s| !s.trim().is_empty())
        .ok_or("This reader cannot reveal this region or interval")?;
    let mut offset = 0;
    if let (Some(s), [sel]) = (part.text.as_deref(), t.selectors.as_slice()) {
        let slice = sel.excerpt(s).ok_or("Stale passage")?;
        offset = slice.as_ptr() as usize - s.as_ptr() as usize;
    }
    let mut count = 0;
    let mut ordinal = None;
    for p in passages(r) {
        for (i, _) in p.text.as_deref().unwrap().match_indices(query) {
            if p.id == t.part && i == offset {
                ordinal = Some(count)
            }
            count += 1;
        }
    }
    let state = session
        .document_find(&DocumentFindQuery {
            text: query.into(),
            match_case: true,
        })
        .map_err(|e| e.to_string())?;
    let target = if count == state.count && state.complete {
        ordinal
    } else {
        None
    };
    let found = (|| {
        if !state.complete || state.count == 0 {
            return Err("The reader cannot resolve that passage".into());
        }
        let mut current = state.current.ok_or("Reader has no current match")?;
        // Avoid stepping arbitrarily through a document to approximate a match.
        if let Some(index) = target {
            if index >= state.count {
                return Err("Passage moved".into());
            }
            let forward = (index + state.count - current) % state.count;
            let back = (current + state.count - index) % state.count;
            let (n, dir) = if forward <= back {
                (forward, DocumentFindDirection::Next)
            } else {
                (back, DocumentFindDirection::Previous)
            };
            for _ in 0..n {
                let after = session.document_find_step(dir).map_err(|e| e.to_string())?;
                if after.count != state.count {
                    return Err("The reader changed during reveal".into());
                }
                current = after.current.ok_or("Reader lost the passage")?;
            }
            if current != index {
                return Err("Cannot reveal the requested occurrence".into());
            }
        } else if state.count != 1 || count > 1 {
            return Err("Ambiguous passage · review the current reading".into());
        }
        if part.kind == "dom.text" && session.selected_text().is_some() {
            let targets = session_targets(r, session)?;
            if targets.len() != 1
                || targets[0].part != part.id
                || !matches!(&targets[0].selectors[..],[Selector::Text{start,..}] if *start==offset as u64)
            {
                return Err("Reader selected another occurrence".into());
            }
        }
        Ok(())
    })();
    if found.is_err() {
        let _ = session.clear_document_find();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_text_is_resolved_by_native_paths_across_multiple_elements() {
        let body = "<p>one</p> <p>one <b>αx</b></p>";
        let doc = Source {
            owner: "reader",
            address: "page.html",
            media_type: "text/html",
            bytes: body.as_bytes(),
            body,
        }
        .read()
        .unwrap();
        let selector=serde_json::json!({"version":1,"type":"dom-range","anchor":{"path":[0,1,2,1,0],"offset":2},
            "focus":{"path":[0,1,2,0],"offset":0},"quote":"one α"}).to_string();
        let selected = reader_targets(&doc, "one α", Some(&selector)).unwrap();
        assert_eq!(selected.len(), 2);
        assert!(selected.iter().all(|t| doc.contains(t)));
        assert_eq!(selected[0].part, passages(&doc).nth(1).unwrap().id);
        assert!(reader_targets(&doc, "one", None).is_err());
        assert!(
            reader_targets(
                &doc,
                "one α",
                Some(&selector.replace("offset\":2", "offset\":1"))
            )
            .is_err()
        );
        assert!(reader_targets(&doc, "one unrelated α", Some(&selector)).is_err());
    }
}
