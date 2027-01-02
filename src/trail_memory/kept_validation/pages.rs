//! Immutable payloads under the same profile sealer as the journal.
//! The history index commits last. An interrupted write cannot displace a prior run.
use super::StorageLimits;
use muniment::{Backend, WriteOp};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u8 = 1;
const LEVEL: i32 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Page {
    hash: String,
    bytes: usize,
    decoded: usize,
}

impl Page {
    fn key(&self) -> String {
        format!("validation-page-v1-{}", self.hash)
    }

    fn check(&self, limits: &StorageLimits) -> Result<(), String> {
        let r = &limits.operation_read;
        if self.key().len() > r.max_key_bytes
            || self.bytes > r.max_value_bytes.min(r.max_block_encoded_bytes)
            || self.decoded > r.max_block_decoded_bytes
            || self.decoded as u64 > r.max_alloc_bytes
            || self.hash.len() != 64
            || !self.hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(
                "Invalid validation page or page exceeds the value or decode limit.".into(),
            );
        }
        Ok(())
    }

    pub(super) fn charge(
        &self,
        limits: &StorageLimits,
        remaining: &mut u64,
        decoded: &mut u64,
    ) -> Result<(), String> {
        self.check(limits)?;
        *remaining = remaining
            .checked_sub(self.bytes as u64)
            .ok_or("Validation input limit reached.")?;
        *decoded = decoded
            .checked_sub(self.decoded as u64)
            .ok_or("Validation decode limit reached.")?;
        Ok(())
    }
    fn verify(&self, bytes: &[u8]) -> Result<(), String> {
        if self.bytes != bytes.len()
            || bytes.first() != Some(&VERSION)
            || blake3::hash(bytes).to_hex().as_str() != self.hash
        {
            return Err("The saved validation page has changed.".into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Parts(BTreeMap<String, Vec<u8>>);

impl Parts {
    pub(super) fn add<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<Page, String> {
        let plain = postcard::to_allocvec(value).map_err(|e| e.to_string())?;
        let mut bytes = vec![VERSION];
        bytes.extend(zstd::bulk::compress(&plain, LEVEL).map_err(|e| e.to_string())?);
        let page = Page {
            hash: blake3::hash(&bytes).to_hex().to_string(),
            bytes: bytes.len(),
            decoded: plain.len(),
        };
        self.0.entry(page.key()).or_insert(bytes);
        Ok(page)
    }

    // Break on content, not the ordinal. Bound long runs of identical values.
    pub(super) fn pages<T: Serialize>(
        &mut self,
        rows: &[T],
        limits: &StorageLimits,
    ) -> Result<Vec<Page>, String> {
        let mut start = 0;
        let mut size = 0usize;
        let mut pages = Vec::new();
        let target = limits.validation.page_findings.max(1);
        let cap = limits.operation_read.max_block_decoded_bytes;
        for (i, row) in rows.iter().enumerate() {
            let bytes = postcard::to_allocvec(row).map_err(|e| e.to_string())?;
            if i > start && size.saturating_add(bytes.len()).saturating_add(10) > cap {
                pages.push(self.add(&rows[start..i])?);
                start = i;
                size = 0;
            }
            size = size.saturating_add(bytes.len());
            let hash = blake3::hash(&bytes);
            let point = u64::from_le_bytes(hash.as_bytes()[..8].try_into().unwrap());
            let n = i + 1 - start;
            if n >= target.saturating_mul(2)
                || (n >= target / 8 && point.is_multiple_of(target as u64))
            {
                pages.push(self.add(&rows[start..=i])?);
                start = i + 1;
                size = 0;
            }
        }
        if start < rows.len() {
            pages.push(self.add(&rows[start..])?);
        }
        Ok(pages)
    }

    pub(super) async fn store<B: Backend>(
        &self,
        backend: &B,
        index: Vec<u8>,
        key: &str,
        history: &super::history::History,
        limits: &StorageLimits,
    ) -> Result<(), String> {
        let mut used = index.len() as u64;
        let mut names = BTreeSet::new();
        let mut writes = Vec::new();
        for page in history
            .entries
            .iter()
            .filter_map(|entry| entry.original.as_ref())
            .flat_map(|s| s.pages())
        {
            let name = page.key();
            if !names.insert(name.clone()) {
                continue;
            }
            used = used
                .checked_add(page.bytes as u64)
                .ok_or("Invalid validation history size.")?;
            if let Some(value) = self.0.get(&name) {
                page.check(limits)?;
                page.verify(value)?;
                if let Some(saved) = backend.get(&name).await.map_err(|e| e.to_string())? {
                    page.verify(&saved)?;
                } else {
                    writes.push(WriteOp::Put {
                        key: name,
                        value: value.clone(),
                    });
                }
            }
        }
        if used > limits.validation.history_bytes {
            return Err("The validation history is full.".into());
        }
        writes.push(WriteOp::Put {
            key: key.into(),
            value: index,
        });
        backend.apply(&writes).await.map_err(|e| e.to_string())
    }
}

pub(super) struct Reader<'a, B> {
    backend: &'a B,
    limits: &'a StorageLimits,
    pending: Option<&'a Parts>,
    remaining: u64,
    decoded: u64,
}

impl<'a, B: Backend> Reader<'a, B> {
    pub(super) fn new(
        backend: &'a B,
        limits: &'a StorageLimits,
        pending: Option<&'a Parts>,
    ) -> Self {
        let r = &limits.operation_read;
        Self {
            backend,
            limits,
            pending,
            remaining: r.max_input_bytes,
            decoded: r.max_decode_bytes.min(r.max_alloc_bytes),
        }
    }

    pub(super) async fn get<T: DeserializeOwned>(&mut self, page: &Page) -> Result<T, String> {
        page.charge(self.limits, &mut self.remaining, &mut self.decoded)?;
        let stored;
        let bytes = if let Some(data) = self.pending.and_then(|p| p.0.get(&page.key())) {
            data
        } else {
            stored = self
                .backend
                .get(&page.key())
                .await
                .map_err(|e| e.to_string())?
                .ok_or("A validation page is missing.")?;
            &stored
        };
        page.verify(bytes)?;
        let plain = zstd::bulk::decompress(&bytes[1..], page.decoded).map_err(|e| e.to_string())?;
        if plain.len() != page.decoded {
            return Err("Invalid validation page length.".into());
        }
        let (value, tail) = postcard::take_from_bytes(&plain).map_err(|e| e.to_string())?;
        if !tail.is_empty() {
            return Err("Unexpected validation page data.".into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn sparse_edits_share_pages_and_duplicate_rows_retain_multiplicity() {
        let dir = tempfile::tempdir().unwrap();
        let disk = muniment::DirectoryBackend::open(dir.path()).unwrap();
        let limits = StorageLimits::default();
        let mut parts = Parts::default();
        let mut rows = (0..50_000u32)
            .map(|n| {
                (
                    n,
                    format!("Required value at <https://example.org/items/{n}>"),
                    "https://example.org/name".to_owned(),
                )
            })
            .collect::<Vec<_>>();
        let start = Instant::now();
        let original = parts.pages(&rows, &limits).unwrap();
        let written = start.elapsed();
        let plain: usize = original.iter().map(|p| p.decoded).sum();
        let packed: usize = original.iter().map(|p| p.bytes).sum();
        assert!(packed < plain);
        pollster::block_on(async {
            for (key, bytes) in &parts.0 {
                disk.put(key, bytes).await.unwrap();
            }
            let mut reader = Reader::new(&disk, &limits, None);
            let start = Instant::now();
            let mut restored = Vec::new();
            for p in &original {
                let list: Vec<(u32, String, String)> = reader.get(p).await.unwrap();
                restored.extend(list);
            }
            let read = start.elapsed();
            assert_eq!(rows, restored);
            rows.insert(1400, rows[7].clone());
            rows[17_123].0 = 1;
            rows.remove(42_234);
            let changed = parts.pages(&rows, &limits).unwrap();
            let shared = changed.iter().filter(|p| original.contains(p)).count();
            let delta: usize = changed
                .iter()
                .filter(|p| !original.contains(p))
                .map(|p| p.bytes)
                .sum();
            eprintln!(
                "validation: rows={} pages={} bytes={plain} packed={packed} write={written:?} read={read:?} edited={} shared={shared} added={delta}",
                rows.len(),
                original.len(),
                changed.len()
            );
            assert!(shared * 2 > original.len());
            assert!(delta < packed / 2);
            let many = vec![17u64; limits.validation.page_findings * 8];
            let duplicates = parts.pages(&many, &limits).unwrap();
            assert!(duplicates.len() >= 4);
            assert!(duplicates.iter().all(|p| p == &duplicates[0]));
            let mut reader = Reader::new(&disk, &limits, Some(&parts));
            let mut seen = Vec::new();
            for p in &duplicates {
                seen.extend(reader.get::<Vec<u64>>(p).await.unwrap());
            }
            assert_eq!(seen, many);
        });
    }

    #[test]
    fn pages_enforce_each_bound_and_reject_damaged_or_incomplete_data() {
        let dir = tempfile::tempdir().unwrap();
        let disk = muniment::DirectoryBackend::open(dir.path()).unwrap();
        let mut limits = StorageLimits::default();
        limits.operation_read.max_block_decoded_bytes = 256;
        let mut parts = Parts::default();
        let pages = parts.pages(&vec![42u64; 512], &limits).unwrap();
        assert!(pages.len() > 1);
        assert!(pages.iter().all(|p| p.check(&limits).is_ok()));
        let giant = parts.add(&vec![5u64; 500]).unwrap();
        assert!(giant.check(&limits).is_err());
        let p = &pages[0];
        pollster::block_on(async {
            let mut missing = Reader::new(&disk, &limits, None);
            assert!(missing.get::<Vec<u64>>(p).await.is_err());
            let mut corrupted = parts.0.get(&p.key()).unwrap().clone();
            corrupted[1] ^= 1;
            disk.put(&p.key(), &corrupted).await.unwrap();
            assert!(missing.get::<Vec<u64>>(p).await.is_err());
            limits.operation_read.max_decode_bytes = p.decoded as u64;
            let mut reader = Reader::new(&disk, &limits, Some(&parts));
            assert!(reader.get::<Vec<u64>>(p).await.is_ok());
            assert!(reader.get::<Vec<u64>>(p).await.is_err());
            limits.operation_read.max_block_encoded_bytes = p.bytes - 1;
            assert!(p.check(&limits).is_err());
            limits.operation_read.max_block_encoded_bytes = p.bytes;
            limits.operation_read.max_key_bytes = 1;
            assert!(p.check(&limits).is_err());
        });
    }
}
