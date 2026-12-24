use crate::action::RemovedRecord;
use browsing::beside::{Bin, bin};
use browsing::records::Removed;
use kernel::graph::Graph;
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Debug, Default, PartialEq)]
pub(crate) struct BinChange {
    pub(crate) gone: Vec<Uuid>,
    pub(crate) added: Vec<RemovedRecord>,
}

pub(crate) fn held(records: &[RemovedRecord]) -> Bin {
    let mut bin: Bin = BTreeMap::new();
    for record in records {
        let later = bin
            .get(&record.node_id)
            .is_none_or(|held| held.changed_at_ms < record.deleted_at_ms);
        if later {
            let removed = Removed {
                url: record.url.clone(),
                title: record.title.clone(),
                tags: record.tags.clone(),
                changed_at_ms: record.deleted_at_ms,
                nested: record.nested.clone(),
                facets: record.facets.clone(),
            };
            bin.insert(record.node_id, removed);
        }
    }
    bin
}

pub(crate) fn changed(sent: &Graph, now: &Graph) -> Result<BinChange, String> {
    let (sent, now) = (bin(sent)?, bin(now)?);
    let gone = sent
        .iter()
        .filter(|(page, held)| now.get(page) != Some(*held));
    let gone = gone.map(|(page, _)| *page).collect();
    let added = now
        .into_iter()
        .filter(|(page, held)| sent.get(page) != Some(held));
    let added = added.map(|(node_id, removed)| RemovedRecord {
        node_id,
        url: removed.url,
        title: removed.title,
        tags: removed.tags,
        deleted_at_ms: removed.changed_at_ms,
        nested: removed.nested,
        facets: removed.facets,
    });
    Ok(BinChange {
        gone,
        added: added.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Update;
    use crate::recycle::{BinCommand, bin_dir, spawn_bin_for_session};
    use std::sync::Arc;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn record(page: u128, at: u64) -> RemovedRecord {
        RemovedRecord {
            node_id: Uuid::from_u128(page),
            url: format!("https://{page}.test/"),
            title: None,
            tags: Vec::new(),
            deleted_at_ms: at,
            nested: None,
            facets: None,
        }
    }

    fn listed(updates: &Receiver<Update>) -> Vec<(u128, u64)> {
        let next = || updates.recv_timeout(Duration::from_secs(20)).unwrap();
        let Update::BinListed { records } = next() else {
            panic!("the bin lists its records first");
        };
        assert!(matches!(next(), Update::BinReady { .. }));
        let named = records
            .iter()
            .map(|held| (held.node_id.as_u128(), held.deleted_at_ms));
        named.collect()
    }

    #[test]
    fn a_change_from_another_device_goes_only_to_the_bin_it_names() {
        let root = tempfile::tempdir().unwrap();
        let bin = bin_dir(root.path());
        let (handle, updates) = spawn_bin_for_session(Arc::new(|| {}), Some(bin.clone()));
        assert!(listed(&updates).is_empty());
        let now = u64::try_from(crate::denizen::now_ms()).unwrap();
        handle.command(BinCommand::Record(record(1, now)));
        assert_eq!(listed(&updates), [(1, now)]);
        let change = |gone: &[u128], added: Vec<RemovedRecord>| BinChange {
            gone: gone.iter().copied().map(Uuid::from_u128).collect(),
            added,
        };
        let elsewhere = change(&[1], Vec::new());
        handle.command(BinCommand::TakeIn(root.path().join("other"), elsewhere));
        for _ in 0..2 {
            let arrived = change(&[], vec![record(2, now + 1)]);
            handle.command(BinCommand::TakeIn(bin.clone(), arrived));
            assert_eq!(listed(&updates), [(2, now + 1), (1, now)]);
        }
        let later = change(&[1, 2], vec![record(1, now + 5)]);
        handle.command(BinCommand::TakeIn(bin, later));
        assert_eq!(listed(&updates), [(1, now + 5)]);
    }

    #[test]
    fn a_page_removed_twice_is_shared_as_its_latest_removal() {
        let bin = held(&[record(1, 5), record(1, 9), record(1, 7)]);
        assert_eq!(bin[&Uuid::from_u128(1)].changed_at_ms, 9);
    }
}
