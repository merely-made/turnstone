//! Changing which revisions a saved query reads. The result and its reach are
//! worked out first; the catalog is written only on a separate request that
//! names the catalog it was worked out from.

use super::*;
use crate::linked_queries::{Change, Edition, Proposal, Reach};
use std::collections::BTreeSet;
use turnstone_ontology::{Profile, SavedView, SourceResult};

type Held = BTreeMap<String, Read>;
pub(super) type Read = (String, RecordIndex, crate::saved_sources::Target);

pub(super) fn revision(stored: Option<&[u8]>) -> String {
    stored.map_or_else(String::new, |bytes| eidetic::Hash::of(bytes).to_string())
}

pub(super) struct Bind<'a> {
    pub scope: &'a str,
    pub profile: &'a Profile,
    pub admissions: &'a [Admission],
    pub view: &'a SavedView,
    pub keys: &'a [Key],
}

impl Bind<'_> {
    fn chosen(&self) -> Result<BTreeMap<String, Key>, String> {
        let mut chosen = BTreeMap::new();
        for key in self.keys {
            let admission = self
                .admissions
                .iter()
                .find(|a| a.key == *key && a.error.is_none() && a.key.is_sealed())
                .ok_or("A selected capture is unavailable.")?;
            let id = linked_queries::source_id(admission);
            if !self.view.sources.contains(&id) || chosen.insert(id, key.clone()).is_some() {
                return Err(
                    "Choose one current revision for each selected source in this query.".into(),
                );
            }
        }
        if chosen.is_empty() {
            return Err("Choose a retained revision first.".into());
        }
        Ok(chosen)
    }

    fn rows(&self, view: &SavedView, held: &Held) -> Result<Vec<SourceResult>, String> {
        view.evaluate(self.scope, self.profile, |id| {
            held.get(id)
                .map(|(revision, index, _)| AdmittedSource { revision, index })
        })
    }

    /// The outcome of binding `keys`, and the catalog that would hold it.
    pub fn propose(
        &self,
        catalog: &Catalog,
        catalog_revision: String,
        mut read: impl FnMut(&Admission) -> Result<Read, String>,
        current: impl Fn() -> Result<(), String>,
    ) -> Result<(Outcome, Catalog), String> {
        let chosen = self.chosen()?;
        if let Some(existing) = catalog.views.get(&self.view.name)
            && existing != self.view
        {
            return Err("A different query already uses this name. Choose another name.".into());
        }
        let mut next = catalog.clone();
        next.views.insert(self.view.name.clone(), self.view.clone());
        next.bindings.extend(chosen.clone());

        let mut issues = Vec::new();
        let mut before = Held::new();
        let mut after = Held::new();
        for id in &self.view.sources {
            for (bindings, held) in [
                (&next.bindings, &mut after),
                (&catalog.bindings, &mut before),
            ] {
                current()?;
                let Some(admission) = admitted(self.admissions, bindings, id) else {
                    continue;
                };
                match read(admission) {
                    Ok(found) => {
                        held.insert(id.clone(), found);
                    },
                    Err(reason) => {
                        let issue = format!("{id} · {reason}");
                        if chosen.get(id) == Some(&admission.key) {
                            return Err(issue);
                        }
                        if !issues.contains(&issue) {
                            issues.push(issue);
                        }
                    },
                }
            }
        }
        let changed: BTreeSet<&String> = chosen
            .iter()
            .filter(|(id, key)| catalog.bindings.get(*id) != Some(*key))
            .map(|(id, _)| id)
            .collect();
        let rows = self.rows(self.view, &after)?;
        let present = if catalog.views.contains_key(&self.view.name) {
            self.rows(self.view, &before)?
        } else {
            Vec::new()
        };
        let reach = catalog
            .views
            .iter()
            .filter(|(name, view)| {
                **name != self.view.name && view.sources.iter().any(|id| changed.contains(id))
            })
            .map(|(name, view)| {
                let change = self
                    .rows(view, &before)
                    .and_then(|old| Ok(Change::between(&old, &self.rows(view, &after)?)));
                Reach {
                    view: name.clone(),
                    change: change.ok(),
                }
            })
            .collect();
        let proposal = Proposal {
            view: self.view.clone(),
            keys: self.keys.to_vec(),
            catalog: catalog_revision,
            change: Change::between(&present, &rows),
            reach,
            editions: chosen
                .iter()
                .filter_map(|(id, key)| {
                    let admission = self.admissions.iter().find(|a| a.key == *key)?;
                    Some(Edition {
                        source: id.clone(),
                        title: match admission.title.trim() {
                            "" => admission.url.clone(),
                            title => title.to_string(),
                        },
                        target: after.get(id)?.2.clone(),
                    })
                })
                .collect(),
        };
        let outcome = Outcome {
            rows,
            issues,
            proposal: Some(Box::new(proposal)),
            ..Default::default()
        };
        Ok((outcome, next))
    }
}
