// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use mere::acquire::page_claims::{KeptPageClaims, PageClaimBlock, PageClaims};
use mere::dataset::View;
use mere::formats::parse;
use serde::{Deserialize, Serialize};

use crate::saved_sources::KeptSource;
use crate::swatch_pane::validation::KeptSchema;

const MAX_SCHEMA_BYTES: u64 = 128 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(super) enum Stored {
    Kept {
        page: Box<KeptSchema>,
    },
    File {
        name: String,
        base: String,
        format: String,
        bytes: String,
        digest: String,
    },
}

pub(super) struct ReadContext<'a> {
    pub directory: &'a Path,
    pub generation: Uuid,
    pub custody: &'a SourceCustody,
    pub store: Option<&'a FjallStore>,
    pub limits: &'a Result<StorageLimits, String>,
}

pub(super) struct Checked {
    pub name: NamedNode,
    pub claims: PageClaims,
    pub evidence: Evidence,
}

pub(super) enum Evidence {
    Kept {
        source: KeptSource,
        origin: String,
        blocks: Vec<fleece::EmbeddedJsonLdBlock>,
        claims: KeptPageClaims,
    },
    File {
        graph: NamedNode,
        name: String,
        digest: String,
    },
}

pub(super) fn source_iri(manifest: &str) -> NamedNode {
    NamedNode::new_unchecked(format!(
        "urn:mere:kept-source:{}",
        eidetic::Hash::of(manifest.as_bytes()).to_hex()
    ))
}

impl Stored {
    pub(super) fn from_file(path: &Path) -> Result<Self, String> {
        let format = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(
            format.as_str(),
            "ttl" | "nt" | "nq" | "trig" | "rdf" | "xml" | "jsonld"
        ) {
            return Err("Choose a local RDF schema file.".into());
        }
        let bytes = super::shapes::read_file(path, MAX_SCHEMA_BYTES, "RDF schema file")?;
        let base = url::Url::from_file_path(path)
            .map_err(|_| "The schema file needs an absolute path.")?
            .to_string();
        Ok(Self::File {
            name: path
                .file_name()
                .ok_or("The schema file has no name.")?
                .to_string_lossy()
                .into_owned(),
            base,
            format,
            digest: eidetic::Hash::of(&bytes).to_hex(),
            bytes: STANDARD.encode(bytes),
        })
    }

    pub(super) fn check(&self, context: &ReadContext<'_>) -> Result<Checked, String> {
        match self {
            Self::Kept { page } => {
                let read = KeptDocumentRead {
                    generation: context.generation,
                    source: page.source.clone(),
                    capture: page.capture.clone(),
                    stored: page.stored.clone(),
                    directory: context.directory.to_owned(),
                };
                let (document, _, _) = read.read(
                    context.directory,
                    context.generation,
                    Some(context.custody),
                    context.store,
                    context.limits,
                )?;
                let origin = document
                    .effective_url
                    .ok_or("The kept schema page has no effective address.")?;
                let address = url::Url::parse(&origin).map_err(|error| error.to_string())?;
                let dom = genet_static_dom::StaticDocument::parse(&document.body);
                let base = crate::swatch_pane::document_base(&dom, &address);
                let extracted = crate::swatch_pane::process_html_json_ld(
                    &dom,
                    &base,
                    &crate::swatch_pane::JsonLdScriptSelection::All,
                    crate::swatch_pane::JsonLdProcessingStrictness::PreserveDiagnostics,
                )
                .expect("all-script selection accepts an empty document");
                let name = source_iri(&page.stored.annotation_manifest);
                Ok(Checked {
                    name: name.clone(),
                    claims: extracted.claims,
                    evidence: Evidence::Kept {
                        source: page.source.clone(),
                        origin,
                        blocks: extracted.blocks,
                        claims: KeptPageClaims {
                            source: name,
                            claims: PageClaims::default(),
                        },
                    },
                })
            },
            Self::File {
                name,
                base,
                format,
                bytes,
                digest,
            } => {
                if bytes.len() as u64 > 4 * MAX_SCHEMA_BYTES.div_ceil(3) {
                    return Err("The retained RDF schema exceeds its size limit.".into());
                }
                let bytes = STANDARD
                    .decode(bytes)
                    .map_err(|_| "The retained RDF schema encoding is invalid.")?;
                if bytes.len() as u64 > MAX_SCHEMA_BYTES
                    || eidetic::Hash::of(&bytes).to_hex() != *digest
                {
                    return Err("The retained RDF schema does not match its saved digest.".into());
                }
                let id =
                    eidetic::Hash::of(format!("{base}\n{format}\n{digest}").as_bytes()).to_hex();
                let graph = NamedNode::new_unchecked(format!("urn:mere:schema-file:{id}"));
                let parsed = parsed_file(&bytes, base, format)?;
                let canonical =
                    mere::canonicalize(&parsed, View::Live, &mere::CanonOptions::default())
                        .map_err(|error| {
                            format!("Could not canonicalize RDF schema {name}: {error}")
                        })?;
                let rows = parse::parse_nquads(&canonical.nquads, None)
                    .map_err(|error| error.to_string())?;
                Ok(Checked {
                    name: graph.clone(),
                    claims: PageClaims {
                        blocks: vec![PageClaimBlock {
                            order: 0,
                            quads: rows.quads(View::Live).collect(),
                        }],
                        diagnostics: vec![],
                    },
                    evidence: Evidence::File {
                        graph,
                        name: name.clone(),
                        digest: digest.clone(),
                    },
                })
            },
        }
    }
}

fn parsed_file(
    bytes: &[u8],
    base: &str,
    format: &str,
) -> Result<mere::dataset::IndexedDataset, String> {
    let text = || std::str::from_utf8(bytes).map_err(|_| "The RDF schema file is not UTF-8.");
    match format {
        "ttl" => parse::parse_turtle(text()?, Some(base)),
        "nt" => parse::parse_ntriples(text()?, Some(base)),
        "nq" => parse::parse_nquads(text()?, Some(base)),
        "trig" => parse::parse_trig(text()?, Some(base)),
        "rdf" | "xml" => parse::parse_rdfxml(bytes, Some(base)),
        "jsonld" => parse::parse_jsonld(
            bytes,
            mere::ContextCache::full(),
            Some(base),
            parse::JsonLdOptions::default(),
        ),
        _ => return Err("The retained RDF schema format is unsupported.".into()),
    }
    .map_err(|error| format!("Could not read the RDF schema: {error}"))
}
