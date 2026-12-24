use std::path::{Path, PathBuf};

use mere::ContextCache;
use mere::identity::proof::{self, ProofOptions, Suite};
use muniment::FjallStore;
use serde_json::Value;
use url::{Origin, Url};
use uuid::Uuid;

use crate::panes::PaneId;
use crate::research_storage::StorageLimits;
use crate::saved_sources::KeptSource;
use crate::trail_memory::{KeptDocumentRead, SourceCustody};

mod claims;
mod evidence;
mod inputs;
#[cfg(test)]
mod tests;
use evidence::{SelectedInputs, Vault};
pub(crate) use inputs::{ContextSet, choose_controller};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub source: KeptSource,
    pub order: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    UseExpected,
    ChooseController,
    ChooseContexts,
    Remember,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Controller {
    pub expected: String,
    pub json: String,
}

pub(crate) enum Command {
    Check {
        controller: Option<Controller>,
        contexts: Option<ContextSet>,
    },
    Remember(String),
}

pub struct Request {
    pub(crate) pane: PaneId,
    pub(crate) request: Uuid,
    pub(crate) target: Target,
    pub(crate) read: KeptDocumentRead,
    pub(crate) directory: PathBuf,
    pub(crate) command: Command,
}

pub(crate) struct Report {
    pub origin: Option<String>,
    pub controller: String,
    pub method: String,
    pub suite: Suite,
    pub issuer: Option<String>,
    pub notes: Vec<String>,
    pub evidence: String,
    pub remembered: bool,
    #[cfg(feature = "authoring")]
    pub receipt: Option<crate::document_versions::signatures::Receipt>,
}

pub(crate) enum Failure {
    ControllerNeeded(Option<ContextSet>),
    Refused(String),
}

impl From<String> for Failure {
    fn from(error: String) -> Self {
        Self::Refused(error)
    }
}

pub struct Reply {
    pub(crate) generation: Uuid,
    pub(crate) pane: PaneId,
    pub(crate) request: Uuid,
    pub(crate) target: Target,
    pub(crate) result: Result<Report, Failure>,
}

impl Request {
    pub(crate) fn run(
        self,
        directory: &Path,
        generation: Uuid,
        custody: Option<&SourceCustody>,
        store: Option<&FjallStore>,
        limits: &Result<StorageLimits, String>,
    ) -> Reply {
        let result = if self.read.source == self.target.source {
            self.read
                .read(directory, generation, custody, store, limits)
                .map_err(Failure::from)
                .and_then(|(document, custody, epoch)| {
                    let limit = limits
                        .as_ref()
                        .map_err(Clone::clone)?
                        .operation_read
                        .max_value_bytes;
                    let result = self.check_and_hold(&document, custody, epoch, limit);
                    if !custody.remains_current(epoch) {
                        return Err(Failure::Refused(
                            "Profile custody changed during the signature check.".into(),
                        ));
                    }
                    result
                })
        } else {
            Err(Failure::Refused(
                "The selected script belongs to another kept capture.".into(),
            ))
        };
        Reply {
            generation: self.read.generation,
            pane: self.pane,
            request: self.request,
            target: self.target,
            result,
        }
    }

    fn check_and_hold(
        &self,
        document: &crate::content::FetchedDocument,
        custody: &SourceCustody,
        epoch: Option<u64>,
        limit: usize,
    ) -> Result<Report, Failure> {
        let address = address(document)?;
        let origin = source_origin(&address);
        let vault = Vault::open(&self.directory, custody, limit)?;
        let saved = vault.selected(&self.target)?;
        let (controller, contexts, remember) = match &self.command {
            Command::Check {
                controller,
                contexts,
            } => {
                let expected = if let Some(controller) = controller {
                    controller.clone()
                } else if let Some(saved) = &saved {
                    saved.controller.clone()
                } else if let Some(controller) = origin
                    .as_deref()
                    .map(|origin| vault.remembered(origin))
                    .transpose()?
                    .flatten()
                {
                    controller
                } else {
                    return Err(Failure::ControllerNeeded(contexts.clone()));
                };
                (expected, contexts.as_ref(), false)
            },
            Command::Remember(digest) => {
                let saved = saved.as_ref().ok_or_else(|| {
                    "Check the signature before remembering its controller.".to_string()
                })?;
                if saved.digest()? != *digest || origin.is_none() {
                    return Err(Failure::Refused(
                        "The signature or its source origin changed.".into(),
                    ));
                }
                (saved.controller.clone(), None, true)
            },
        };
        let replay;
        let contexts = if let Some(contexts) = contexts {
            contexts
        } else {
            replay = if let Some(saved) = &saved {
                vault.contexts(&saved.context_revision)?
            } else {
                ContextSet::bundled()
            };
            &replay
        };
        let cache = contexts.cache();
        let now_ms = crate::denizen::now_ms();
        let mut report = check(document, self.target.order, &controller, &cache, now_ms)?;
        if !custody.remains_current(epoch) {
            return Err(Failure::Refused(
                "Profile custody changed during the signature check.".into(),
            ));
        }
        // Knot files every receipt under the name of this suite.
        #[cfg(feature = "authoring")]
        if report.suite == Suite::EddsaRdfc2022 {
            report.receipt = Some(crate::document_versions::signatures::Receipt {
                page: eidetic::Hash::of(document.body.as_bytes()),
                address: address.to_string(),
                block: self.target.order,
                controller: report.controller.clone(),
                controller_document: controller.json.clone(),
                method: report.method.clone(),
                issuer: report.issuer.clone(),
                contexts: serde_json::to_value(contexts).map_err(|e| e.to_string())?,
                checked_at_ms: now_ms,
            });
        }
        let context_revision = cache.revision().to_hex();
        let selected = SelectedInputs {
            controller,
            context_revision,
        };
        let evidence = selected.digest()?;
        vault.retain_contexts(&selected.context_revision, contexts)?;
        if saved
            .as_ref()
            .map(SelectedInputs::digest)
            .transpose()?
            .as_ref()
            != Some(&evidence)
        {
            vault.retain_selected(&self.target, &selected)?;
        }
        if remember && let Some(origin) = origin.as_deref() {
            vault.remember(origin, &selected.controller)?;
        }
        report.evidence = evidence;
        report.remembered = remember;
        Ok(report)
    }
}

fn check(
    document: &crate::content::FetchedDocument,
    order: u64,
    controller: &Controller,
    contexts: &ContextCache,
    now_ms: u64,
) -> Result<Report, String> {
    let address = address(document)?;
    let dom = genet_static_dom::StaticDocument::parse(&document.body);
    let block = gather::extract_json_ld_blocks(&dom)
        .into_iter()
        .find(|block| block.document_order == order)
        .ok_or("That JSON-LD block is absent from this capture.")?;
    let controllers: [Value; 1] =
        [serde_json::from_str(&controller.json).map_err(|error| error.to_string())?];
    let options = ProofOptions {
        now_ms: Some(now_ms),
        ..ProofOptions::assertion(&controller.expected)
    };
    let verified = proof::verify(block.dom_text.as_bytes(), &controllers, contexts, &options)
        .map_err(|error| error.to_string())?;
    let proof = &verified.proofs[0];
    Ok(Report {
        origin: source_origin(&address),
        controller: proof.controller.clone(),
        method: proof.verification_method.clone(),
        suite: proof.suite,
        issuer: claims::issuer(&proof.document, contexts),
        notes: claims::notes(&verified, now_ms),
        evidence: String::new(),
        remembered: false,
        #[cfg(feature = "authoring")]
        receipt: None,
    })
}

fn address(document: &crate::content::FetchedDocument) -> Result<Url, String> {
    document
        .effective_url
        .as_deref()
        .and_then(|value| Url::parse(value).ok())
        .ok_or_else(|| "The kept source has no effective address.".into())
}

pub(crate) fn source_origin(address: &Url) -> Option<String> {
    let origin = address.origin();
    matches!(origin, Origin::Tuple(..)).then(|| origin.ascii_serialization())
}
