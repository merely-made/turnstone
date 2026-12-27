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
    pub fn reveal_selection(&mut self, id: Uuid, targets: &[Target]) -> Result<(), String> {
        let (first, rest) = targets.split_first().ok_or("Empty selection")?;
        let doc = self.maps.get(&id).ok_or("No document")?.reading();
        let index = chirograph::document::Index::new(doc)?;
        if !targets.iter().all(|t| index.contains(t)) {
            return Err("Selection changed before reveal".into());
        }
        self.reveal(id, first)?;
        self.activate_member_preserving_cursor(id);
        for map in self.maps.values_mut() {
            map.selected.clear();
        }
        self.ordered.extend_from_slice(rest);
        self.maps.get_mut(&id).unwrap().selected = self.ordered.clone();
        self.status = format!("{} parts from Read · reference only", targets.len());
        Ok(())
    }
    fn activate_member_preserving_cursor(&mut self, id: Uuid) {
        self.active = Some(id);
        self.closed.retain(|m| *m != id);
        self.visible.retain(|m| *m != id);
        self.visible.push(id);
    }
    pub fn reveal(&mut self, id: Uuid, t: &Target) -> Result<(), String> {
        let map = self.maps.get_mut(&id).ok_or("Reader unavailable")?;
        let index = chirograph::document::Index::new(map.reading())?;
        if !index.contains(t) {
            return Err("Reference only".into());
        }
        // A cycle may point into a perfectly reachable subtree. Walk from
        // the roots, in reading order, instead of choosing the first incoming
        // edge. Keep every edge of an explicit use, including its last hop.
        let mut path = t.inclusion.clone();
        let mut next = if path.is_empty() {
            t.part.clone()
        } else {
            map.reading()
                .edges
                .iter()
                .find(|e| e.id == path[0])
                .ok_or("Missing inclusion")?
                .from
                .clone()
        };
        if !map.reading().roots.contains(&next) {
            let mut queue = std::collections::VecDeque::new();
            let mut parents = std::collections::HashMap::new();
            for root in &map.reading().roots {
                parents.insert(root.as_str(), None);
                queue.push_back(root.as_str());
            }
            while let Some(parent) = queue.pop_front() {
                if parent == next {
                    break;
                }
                for e in index.edges_from(parent).iter().filter(|e| e.structural()) {
                    if let std::collections::hash_map::Entry::Vacant(slot) =
                        parents.entry(e.to.as_str())
                    {
                        slot.insert(Some((parent, &e.id)));
                        queue.push_back(&e.to);
                    }
                }
            }
            let mut prefix = vec![];
            while let Some((parent, edge)) = parents.get(next.as_str()).ok_or("Missing parent")? {
                prefix.push((*edge).clone());
                next = parent.to_string();
            }
            prefix.reverse();
            prefix.append(&mut path);
            path = prefix;
        }
        if path.len() > map.depth_limit {
            return Err("Increase the depth in Limits to reveal this part".into());
        }
        map.filter(String::new());
        for n in 0..path.len() {
            map.arrangement
                .expanded
                .insert(cartography::document_map::Placement {
                    root: next.clone(),
                    path: path[..n].to_vec(),
                });
        }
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
        self.ordered = vec![t.clone()];
        for (member, other) in &mut self.maps {
            other.selected.clear();
            if *member == id {
                other.selected.push(t.clone())
            }
        }
        self.activate_member_preserving_cursor(id);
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
        self.active
            .into_iter()
            .chain(self.visible.iter().rev().copied())
            .chain(self.closed.iter().rev().copied())
            .find(|m| {
                self.maps
                    .get(m)
                    .is_some_and(|map| map.edition() == &t.edition)
            })
    }
}
