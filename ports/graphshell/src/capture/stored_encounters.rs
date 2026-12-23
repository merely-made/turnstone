use super::*;

pub(super) const PREFIX: &str = "graphshell/browser-encounters/v1/";
const FOLD_AFTER: u64 = 64;
const LOAD_ATTEMPTS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Span {
    first: u64,
    next: u64,
}

pub(super) struct StoredEncounters {
    pub(super) live: BrowserEncounters,
    key: String,
    head: Option<Vec<u8>>,
    span: Span,
    fold: bool,
}

fn base_key<B: Backend>(host: &MereHost<B>) -> String {
    format!(
        "{PREFIX}{}",
        host.graph_session().manifest().root_graph_id.as_uuid()
    )
}

fn head_key(key: &str) -> String {
    format!("{key}/head")
}

fn batch_key(key: &str, sequence: u64) -> String {
    format!("{key}/batch/{sequence:016x}")
}

fn store_error(error: impl ToString) -> CaptureError {
    CaptureError::Store(error.to_string())
}

fn invalid(error: impl ToString) -> CaptureError {
    CaptureError::InvalidFacet(error.to_string())
}

impl StoredEncounters {
    pub(super) async fn current<B: Backend>(
        held: Option<Self>,
        host: &MereHost<B>,
        store: &B,
        rest: &impl AsyncFn(),
    ) -> Result<Self, CaptureError> {
        if let Some(held) = held.filter(|held| held.key == base_key(host)) {
            let head = store.get(&head_key(&held.key)).await.map_err(store_error)?;
            if head.is_some() && head == held.head {
                return Ok(held);
            }
        }
        Self::load(host, store, rest).await
    }

    pub(super) async fn load<B: Backend>(
        host: &MereHost<B>,
        store: &B,
        rest: &impl AsyncFn(),
    ) -> Result<Self, CaptureError> {
        let key = base_key(host);
        for _ in 0..LOAD_ATTEMPTS {
            let head = store.get(&head_key(&key)).await.map_err(store_error)?;
            let span: Span = head
                .as_deref()
                .map(serde_json::from_slice)
                .transpose()
                .map_err(invalid)?
                .unwrap_or_default();
            if span.first > span.next {
                return Err(invalid("invalid stored browser encounter span"));
            }
            let mut names = vec![key.clone()];
            names.extend((span.first..span.next).map(|sequence| batch_key(&key, sequence)));
            let stored = store.get_many(&names).await.map_err(store_error)?;
            if store.get(&head_key(&key)).await.map_err(store_error)? != head {
                continue;
            }
            return Ok(Self {
                live: replay(stored, rest).await?,
                key,
                head,
                span,
                fold: span.next - span.first >= FOLD_AFTER,
            });
        }
        Err(CaptureError::Store(
            "browser encounters kept changing while they were read".into(),
        ))
    }

    pub(super) fn forget_url(&mut self, url: &str) {
        let mut ledger = self.live.to_ledger();
        ledger.forget_url(url);
        self.live = BrowserEncounters::from_ledger(ledger);
    }

    pub(super) async fn append<B: Backend>(
        &mut self,
        batch: &mut B,
        received: &[BrowserEncounter],
    ) -> Result<(String, Option<Vec<u8>>), CaptureError> {
        if self.fold {
            return self.rewrite(batch).await;
        }
        if received.is_empty() {
            return Ok((head_key(&self.key), self.head.clone()));
        }
        let bytes = serde_json::to_vec(received).map_err(invalid)?;
        batch
            .put(&batch_key(&self.key, self.span.next), &bytes)
            .await
            .map_err(store_error)?;
        self.span.next += 1;
        self.put_head(batch).await
    }

    pub(super) async fn rewrite<B: Backend>(
        &mut self,
        batch: &mut B,
    ) -> Result<(String, Option<Vec<u8>>), CaptureError> {
        let bytes = serde_json::to_vec(&self.live.to_ledger()).map_err(invalid)?;
        batch.put(&self.key, &bytes).await.map_err(store_error)?;
        for sequence in self.span.first..self.span.next {
            batch
                .delete(&batch_key(&self.key, sequence))
                .await
                .map_err(store_error)?;
        }
        let next = self.span.next + 1;
        self.span = Span { first: next, next };
        self.fold = false;
        self.put_head(batch).await
    }

    async fn put_head<B: Backend>(
        &mut self,
        batch: &mut B,
    ) -> Result<(String, Option<Vec<u8>>), CaptureError> {
        let name = head_key(&self.key);
        let bytes = serde_json::to_vec(&self.span).map_err(invalid)?;
        batch.put(&name, &bytes).await.map_err(store_error)?;
        Ok((name, self.head.replace(bytes)))
    }
}

async fn replay(
    stored: Vec<Option<Vec<u8>>>,
    rest: &impl AsyncFn(),
) -> Result<BrowserEncounters, CaptureError> {
    let mut stored = stored.into_iter();
    let ledger: BrowserEncounterLedger = stored
        .next()
        .flatten()
        .as_deref()
        .map(serde_json::from_slice)
        .transpose()
        .map_err(invalid)?
        .unwrap_or_default();
    ledger.validate().map_err(invalid)?;
    let mut live = BrowserEncounters::from_ledger(ledger);
    for bytes in stored {
        rest().await;
        let bytes = bytes.ok_or_else(|| invalid("a stored browser encounter batch is missing"))?;
        let batch: Vec<BrowserEncounter> = serde_json::from_slice(&bytes).map_err(invalid)?;
        for encounter in batch {
            if !live.receive(encounter, usize::MAX).map_err(invalid)? {
                return Err(invalid("duplicate stored browser encounter"));
            }
        }
        live.resolve();
    }
    Ok(live)
}

#[cfg(test)]
mod tests;
