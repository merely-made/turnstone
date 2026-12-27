//! Reader ceilings. The actual part, extent, source lifetime and custody
//! checks may narrow these further; a label never confers permission.
use super::*;

pub fn capabilities(engine: &str) -> Option<&'static str> {
    Some(match engine {
        "genet.livery" | "genet.scripted" | "genet.scripted.nova" => {
            "Supplied markup; observed tree and available layout boxes; accessible frames only"
        },
        "genet.reader"
        | "mere.document"
        | "nematic.micron"
        | "nematic.gemtext"
        | "nematic.markdown"
        | "nematic.gopher"
        | "nematic.finger"
        | "nematic.scroll"
        | "nematic.nex"
        | "nematic.guppy"
        | "nematic.titan"
        | "nematic.feed"
        | "nematic.text"
        | "nematic.markdown.pack"
        | "nematic.gemtext.pack" => {
            "Available native blocks, spans and links; no included resources loaded"
        },
        "fleece.retained-clip" => {
            "Held selection only; invited material requires separate export permission"
        },
        "graphshell.internal" => "Graph record and links only when source is absent",
        "turnstone.saved-source" | "turnstone.source" | "turnstone.mod-parser" => {
            "Held source and available reader blocks; unknown formats expose the resource only"
        },
        "turnstone.practice-wav" => "Known tracks and intervals; no playback",
        "knot.authoring" => "Saved source ranges; only owned writable notes support Edit",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub rows: usize,
    pub depth: usize,
    /// Closed-reader cache in source parts, not projected occurrences.
    pub cached_parts: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            rows: 18,
            depth: 64,
            cached_parts: 0,
        }
    }
}
impl View {
    pub(super) fn set_limits(&mut self, value: &str) -> Result<(), String> {
        let mut values = value.split_whitespace().map(str::parse::<usize>);
        let (Some(Ok(rows @ 1..=512)), Some(Ok(depth @ 1..=1024)), Some(Ok(cached_parts)), None) =
            (values.next(), values.next(), values.next(), values.next())
        else {
            return Err("Limits: rows 1–512, depth 1–1024, cached closed parts 0 or more".into());
        };
        self.limits = Limits {
            rows,
            depth,
            cached_parts,
        };
        for map in self.maps.values_mut() {
            map.depth_limit = depth;
            map.rows.clear();
            map.generation += 1;
            map.offset = 0;
        }
        self.current = None;
        self.trim_closed();
        self.status = format!("{rows} rows · depth {depth} · up to {cached_parts} closed parts");
        Ok(())
    }
    pub(super) fn trim_closed(&mut self) {
        let mut remaining = self.limits.cached_parts;
        for member in self.closed.iter().rev() {
            let Some(map) = self.maps.get(member) else {
                continue;
            };
            if let Some(rest) = remaining.checked_sub(map.reading().parts.len()) {
                remaining = rest;
            } else {
                self.maps.remove(member);
            }
        }
        self.closed.retain(|id| self.maps.contains_key(id));
        self.ordered
            .retain(|t| self.maps.values().any(|m| m.edition() == &t.edition));
    }
    /// Check every member before dispatch. In particular, a partial Copy or
    /// Clip must not silently turn into a different set. Custody and freshness
    /// are enforced again at the host boundary, including on drag and drop.
    pub(super) fn check_command(&self, cmd: &str) -> Result<(), String> {
        let material = matches!(cmd, "Clip" | "Keep" | "Share");
        let textual = matches!(cmd, "Copy" | "Insert");
        if !material && !textual {
            return Ok(());
        }
        if cmd == "Insert" && self.ordered.len() != 1 {
            return Err("Select one passage to insert".into());
        }
        let mut missing = vec![];
        for (i, t) in self.ordered.iter().enumerate() {
            let Some(map) = self.source(t).and_then(|id| self.maps.get(&id)) else {
                return Err("Selection expired".into());
            };
            let p = map.part(t).ok_or("Part expired")?;
            if material
                && (p.kind == "raster" || matches!(t.selectors.as_slice(), [Selector::Time { .. }]))
            {
                continue;
            }
            if (p.text.is_some() && t.selectors.is_empty())
                || selected_text(map.reading(), t).is_ok()
            {
                continue;
            }
            missing.push(format!("{}: {}", i + 1, p.kind));
        }
        if missing.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{cmd} · {}/{} eligible · unavailable: {}",
            self.ordered.len() - missing.len(),
            self.ordered.len(),
            missing.join(", ")
        ))
    }
}
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn registered_document_readers_have_specific_ceilings() {
    let mut registry = crate::shell::standard_content_engines();
    let profile = tempfile::tempdir().unwrap();
    crate::engine_pack::SmolwebPack::new(profile.path()).register(&mut registry);
    for id in registry.engine_ids().chain([
        "turnstone.mod-parser",
        "turnstone.source",
        "knot.authoring",
        "genet.scripted",
        "genet.scripted.nova",
    ]) {
        assert!(
            capabilities(id).is_some_and(|s| !s.is_empty()),
            "undeclared reader: {id}"
        );
    }
    assert!(capabilities("external.unknown").is_none());
}
