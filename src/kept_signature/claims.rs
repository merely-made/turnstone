//! What a verified block says, for the reader who asked who signed it.
use std::collections::BTreeSet;

use mere::ContextCache;
use mere::dataset::View;
use mere::identity::credential::{Credential, Validity};
use mere::identity::proof::Verified;
use serde_json::Value;

const ISSUER: &str = "https://www.w3.org/2018/credentials#issuer";

/// The one issuer that the block's statements name. Canonical JSON is signed without its contexts,
/// so a missing context leaves the issuer unknown.
pub(super) fn issuer(document: &Value, contexts: &ContextCache) -> Option<String> {
    let text = document.to_string();
    let options = mere::JsonLdOptions::default();
    let dataset = mere::parse_jsonld(text.as_bytes(), contexts.clone(), None, options).ok()?;
    let mut issuers: BTreeSet<_> = dataset
        .quads(View::Live)
        .filter_map(|quad| match quad.object {
            oxrdf::Term::NamedNode(issuer) if quad.predicate.as_str() == ISSUER => {
                Some(issuer.into_string().into())
            },
            _ => None,
        })
        .collect();
    issuers.pop_first().filter(|_| issuers.is_empty())
}

/// What "verified" leaves open.
pub(super) fn notes(verified: &Verified, now_ms: u64) -> Vec<String> {
    let mut notes: Vec<_> = verified
        .previous
        .iter()
        .map(|earlier| {
            let signer = &earlier.controller;
            format!("Confirms an earlier signature by {signer}, which verified too.")
        })
        .collect();
    match verified.unchecked.len() {
        0 => {},
        1 => notes.push("Another signature on this block was not checked.".into()),
        count => notes.push(format!(
            "{count} other signatures on this block were not checked."
        )),
    }
    notes.extend(credential(&verified.proofs[0].document, now_ms));
    notes
}

pub(super) fn credential(document: &Value, now_ms: u64) -> Vec<String> {
    let types = &document["type"];
    let types = types
        .as_array()
        .map_or(std::slice::from_ref(types), Vec::as_slice);
    if !types.iter().any(|kind| kind == "VerifiableCredential") {
        return Vec::new();
    }
    let credential = match Credential::read(document) {
        Ok(credential) => credential,
        Err(error) => {
            return vec![format!(
                "The credential's dates and status were not read: {error}."
            )];
        },
    };
    let date = |key: &str| document[key].as_str().unwrap_or_default();
    let mut notes = Vec::new();
    match credential.validity(now_ms) {
        Validity::Valid => {},
        Validity::NotYet => notes.push(format!(
            "The credential is not valid before {}.",
            date("validFrom")
        )),
        Validity::Past => notes.push(format!("The credential expired on {}.", date("validUntil"))),
    }
    if !credential.status.is_empty() {
        notes.push("Whether the issuer has withdrawn the credential was not checked.".into());
    }
    notes
}
