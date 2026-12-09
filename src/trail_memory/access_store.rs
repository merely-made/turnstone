// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The session's access history (synthesis D37, D39): every visit saved as an
//! `AccessRecord` in the session memory store, with the records held in memory
//! beside it. The store is the authority; the held copy is what recall lays
//! out as events for Eidetic's mint, so a re-mint reads memory rather than
//! every manifest again.

use std::collections::{HashMap, HashSet};

use eidetic::BrowsingTrace;
use pandect::access::{
    AccessRecord, AccessRecordFilter, bootstrap_access_record_schema, query_access_records,
    save_access_record,
};
use uuid::Uuid;

use super::access_import::traces_from_records;
use super::access_writer::TOOLING;

/// Every access record of the open session, oldest first.
pub(super) struct AccessLog {
    records: Vec<AccessRecord>,
    ids: HashSet<Uuid>,
}

impl AccessLog {
    /// Store the record schema (once) and read every record the store holds.
    pub(super) fn load(store: &mut muniment::FjallStore) -> Result<Self, eidetic::Error> {
        pollster::block_on(bootstrap_access_record_schema(store, TOOLING))?;
        let records = pollster::block_on(query_access_records(
            store,
            &AccessRecordFilter::default(),
        ))?;
        let ids = records.iter().map(|record| record.record_id).collect();
        Ok(Self { records, ids })
    }

    #[cfg(test)]
    pub(super) fn empty() -> Self {
        Self {
            records: Vec::new(),
            ids: HashSet::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn records(&self) -> &[AccessRecord] {
        &self.records
    }

    /// Save one record unless its id is already held. The store write comes
    /// first, so a record that is held is a record that is saved.
    pub(super) fn append(
        &mut self,
        store: &mut muniment::FjallStore,
        record: AccessRecord,
    ) -> Result<bool, eidetic::Error> {
        if self.ids.contains(&record.record_id) {
            return Ok(false);
        }
        pollster::block_on(save_access_record(store, &record, TOOLING))?;
        self.ids.insert(record.record_id);
        self.records.push(record);
        Ok(true)
    }

    /// Save the records whose ids are absent; how many were added. A failed
    /// save stops the pass with the records saved so far kept.
    pub(super) fn adopt(
        &mut self,
        store: &mut muniment::FjallStore,
        records: Vec<AccessRecord>,
    ) -> Result<usize, eidetic::Error> {
        let mut added = 0;
        for record in records {
            if self.append(store, record)? {
                added += 1;
            }
        }
        Ok(added)
    }

    /// Access history as the traversal corpus the recall mint reads, with
    /// titles filled in for the pages that have none.
    pub(super) fn traces_with_titles(&self, titles: &HashMap<&str, &str>) -> Vec<BrowsingTrace> {
        traces_from_records(&self.records)
            .iter()
            .map(|trace| trace.with_titles(titles))
            .collect()
    }
}
