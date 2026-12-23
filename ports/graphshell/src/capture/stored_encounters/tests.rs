use muniment::MemoryBackend;

use super::super::tests::{DEVICE, PERSONA, scoped, selected, visit};
use super::*;

struct Bench {
    store: MemoryBackend,
    host: MereHost<MemoryBackend>,
    capture: BrowserHistoryCapture,
}

impl Bench {
    async fn new() -> Self {
        let mut store = MemoryBackend::new();
        let host = MereHost::fixture(
            store.clone(),
            selected(),
            graphshell_host::mere_host::fixture_handlers(),
        )
        .unwrap();
        let capture = BrowserHistoryCapture::load(&mut store, HistoryCapturePolicy::consented())
            .await
            .unwrap();
        Self {
            store,
            host,
            capture,
        }
    }

    async fn save(&mut self, visits: Vec<BrowserVisit>) {
        self.capture
            .ingest_batch(&mut self.host, &mut self.store, visits, PERSONA, DEVICE, 1)
            .await
            .unwrap();
    }

    async fn ledger(&self) -> Vec<u8> {
        let ledger = browser_encounters(&self.host, &self.store).await.unwrap();
        serde_json::to_vec(&ledger).unwrap()
    }

    fn held(&self) -> Vec<u8> {
        let stored = self.capture.encounters.as_ref().unwrap();
        serde_json::to_vec(&stored.live.to_ledger()).unwrap()
    }

    async fn batches(&self) -> usize {
        let prefix = format!("{}/batch/", base_key(&self.host));
        self.store.list(&prefix).await.unwrap().len()
    }
}

fn page(number: u64) -> BrowserVisit {
    let parent = match number {
        0 => BrowserParent::Root,
        _ => BrowserParent::Visit {
            visit_id: (number - 1).to_string(),
        },
    };
    let url = format!("https://pages.example/{number}");
    scoped(
        visit(&number.to_string(), &url, None, 1_000 + number),
        "a",
        parent,
    )
}

#[test]
fn reading_the_saved_visits_rests_before_each_batch() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        for number in 0..4 {
            bench.save(vec![page(number)]).await;
        }
        let rests = std::cell::Cell::new(0);
        let read = StoredEncounters::load(&bench.host, &bench.store, &async || {
            rests.set(rests.get() + 1);
        })
        .await
        .unwrap();
        assert_eq!(rests.get(), 4);
        let read = serde_json::to_vec(&read.live.to_ledger()).unwrap();
        assert_eq!(read, bench.held());
    });
}

#[test]
fn each_save_adds_one_batch_and_reopening_gives_the_same_record() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        for numbers in [vec![0, 2], vec![1], vec![3, 4]] {
            bench.save(numbers.into_iter().map(page).collect()).await;
            assert_eq!(bench.held(), bench.ledger().await);
        }
        assert_eq!(bench.batches().await, 3);
        assert_eq!(bench.store.get(&base_key(&bench.host)).await.unwrap(), None);
        bench.save(vec![page(4)]).await;
        assert_eq!(bench.batches().await, 3);
    });
}

#[test]
fn many_batches_fold_into_one_record_at_the_first_save_after_opening() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        for number in 0..FOLD_AFTER {
            bench.save(vec![page(number)]).await;
        }
        assert_eq!(bench.batches().await as u64, FOLD_AFTER);
        bench.capture.encounters = None;
        bench.save(vec![page(FOLD_AFTER)]).await;
        assert_eq!(bench.batches().await, 0);
        bench.save(vec![page(FOLD_AFTER + 1)]).await;
        assert_eq!(bench.batches().await, 1);
        assert_eq!(bench.held(), bench.ledger().await);
    });
}

#[test]
fn a_record_stored_before_batches_still_opens_and_grows() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        bench.save(vec![page(0), page(1)]).await;
        let (key, old) = (base_key(&bench.host), bench.ledger().await);
        for name in bench.store.list(&format!("{key}/")).await.unwrap() {
            bench.store.delete(&name).await.unwrap();
        }
        bench.store.put(&key, &old).await.unwrap();
        bench.capture.encounters = None;
        bench.save(vec![page(1), page(2)]).await;
        assert_eq!(bench.store.get(&key).await.unwrap(), Some(old));
        assert_eq!(bench.batches().await, 1);
        assert_eq!(bench.capture.encounters.as_ref().unwrap().live.len(), 3);
        assert_eq!(bench.held(), bench.ledger().await);
    });
}

#[test]
fn a_record_changed_elsewhere_is_read_again() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        bench.save(vec![page(0)]).await;
        let stale = bench.capture.encounters.take();
        bench.save(vec![page(1)]).await;
        bench.capture.encounters = stale;
        bench.save(vec![page(2)]).await;
        assert_eq!(bench.capture.encounters.as_ref().unwrap().live.len(), 3);
        assert_eq!(bench.held(), bench.ledger().await);
    });
}

#[test]
fn a_missing_batch_is_an_error() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        bench.save(vec![page(0)]).await;
        bench.save(vec![page(1)]).await;
        let lost = batch_key(&base_key(&bench.host), 0);
        bench.store.delete(&lost).await.unwrap();
        assert!(matches!(
            browser_encounters(&bench.host, &bench.store).await,
            Err(CaptureError::InvalidFacet(_))
        ));
    });
}

#[test]
fn forgetting_an_address_leaves_it_in_no_stored_batch() {
    pollster::block_on(async {
        let mut bench = Bench::new().await;
        bench.save(vec![page(0), page(1)]).await;
        bench.save(vec![page(2)]).await;
        let gone = "https://pages.example/1";
        bench
            .capture
            .forget_url(
                &mut bench.host,
                &mut bench.store,
                gone,
                ForgetMode::HistoryOnly,
                2,
            )
            .await
            .unwrap();
        let key = base_key(&bench.host);
        let mut names = bench.store.list(&key).await.unwrap();
        names.sort();
        assert_eq!(names, [key.clone(), head_key(&key)]);
        let kept = String::from_utf8(bench.store.get(&key).await.unwrap().unwrap()).unwrap();
        assert!(kept.contains("https://pages.example/0") && !kept.contains(gone));
        bench.save(vec![page(3)]).await;
        assert_eq!(bench.held(), bench.ledger().await);
    });
}
