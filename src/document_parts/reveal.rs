use super::*;
impl View {
    pub fn selected(&self) -> &[Target] {
        &self.ordered
    }
    pub fn add_target(&mut self, t: Target) -> Result<(), String> {
        let id = self.source(&t).ok_or("Expand the source first")?;
        let map = self.maps.get_mut(&id).ok_or("Stale selection")?;
        if !map.reading().contains(&t) {
            return Err("Unknown part or inclusion".into());
        }
        if !self.ordered.contains(&t) {
            self.ordered.push(t.clone());
            map.selected.push(t);
        }
        Ok(())
    }
    pub fn reveal(&mut self, id: Uuid, t: &Target) -> Result<(), String> {
        let map = self.maps.get_mut(&id).ok_or("Reader unavailable")?;
        if !map.reading().contains(t) {
            return Err("Reference only".into());
        }
        map.filter(String::new());
        let mut parent = std::collections::BTreeMap::new();
        for e in map.reading().edges.iter().filter(|e| e.structural()) {
            parent
                .entry(e.to.clone())
                .or_insert((e.from.clone(), e.id.clone()));
        }
        let mut next = t.part.clone();
        let mut path = t.inclusion.clone();
        if path.is_empty() {
            while !map.reading().roots.contains(&next) {
                let (p, edge) = parent.get(&next).ok_or("Missing parent")?;
                if path.len() >= map.depth_limit {
                    return Err("Cannot reveal through cycle or depth limit".into());
                }
                path.push(edge.clone());
                next = p.clone()
            }
            path.reverse();
        } else {
            next = map
                .reading()
                .edges
                .iter()
                .find(|e| e.id == path[0])
                .ok_or("Missing inclusion")?
                .from
                .clone();
        }
        for n in 0..path.len() {
            map.arrangement
                .expanded
                .insert(cartography::document_map::Placement {
                    root: next.clone(),
                    path: path[..n].to_vec(),
                });
        }
        map.selected = vec![t.clone()];
        self.ordered = vec![t.clone()];
        map.seek(&cartography::document_map::Placement {
            root: next,
            path: path.clone(),
        });
        self.current = map
            .rows
            .iter()
            .find(|r| r.target.part == t.part && r.place.path == path)
            .map(|r| map.offer(r));
        if self.current.is_none() {
            return Err("Inclusion unavailable in this reading".into());
        }
        Ok(())
    }
    pub fn bind(&self, t: &Target) -> Result<chirograph::document::Bound, String> {
        use chirograph::document::{Binding, Bound};
        let p = self
            .maps
            .values()
            .find_map(|map| map.part(t))
            .ok_or("Old selection")?;
        // Never copy the body into an unkept reference. Only a native ID
        // can follow automatically. Reuse of an ordinal requires review.
        Ok(Bound {
            exact: t.clone(),
            binding: if self.following && t.selectors.is_empty() {
                Binding::Following
            } else {
                Binding::Fixed
            },
            native_id: p.native_id.clone(),
            quote: None,
        })
    }
    pub fn source(&self, t: &Target) -> Option<Uuid> {
        self.maps
            .iter()
            .find_map(|(m, v)| (v.edition() == &t.edition).then_some(*m))
    }
}
