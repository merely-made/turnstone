use std::io::{self, Read};

use chirograph::Carrier;
use serde_json::Value;

use crate::Server;

pub(super) const UXTREE_URI: &str = "uxtree://snapshot";
const MAX_SNAPSHOT_BYTES: u64 = 8 * 1024 * 1024;

impl<C: Carrier> Server<C> {
    pub fn with_uxtree_snapshot(mut self, input: impl Read) -> io::Result<Self> {
        let mut text = String::new();
        input
            .take(MAX_SNAPSHOT_BYTES + 1)
            .read_to_string(&mut text)?;
        if text.len() as u64 > MAX_SNAPSHOT_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "uxtree snapshot exceeds 8 MiB",
            ));
        }
        let capture: Value = serde_json::from_str(&text).map_err(io::Error::other)?;
        if capture["kind"] != "turnstone-uxtree-snapshot" || !capture["trees"].is_array() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected a Turnstone record-uxtree export",
            ));
        }
        self.uxtree_snapshot = Some(text);
        Ok(self)
    }
}
