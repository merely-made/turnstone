//! A Woodshed tune kept by its owner and shown to admitted peers.
//!
//! The owner runs the reviewed Woodshed adapter. A peer gets cards and one action, never the source.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use block_adapter::{BlockAdapter, BlockInput, CommandKind, RunResult, ViewAsk};
use chirograph::{
    AdvertisedAction, BoundsRelationship, CachePolicy, CarrierNotice, ContentHash,
    EndpointDescriptor, IntentEffect, IntentInvocation, IntentReference, IntentResult,
    PresentationBinding, PresentationCapability, PresentationCodec, PresentationKey,
    PresentationManifest, PresentationOffer, PresentationSemantics, ProjectionAck, ProjectionOffer,
    ProjectionRequest, ProjectionSession, ProjectionSnapshot, ProtocolVersion, ResourceRequest,
    ResourceResponse, ResumeReply, ResumeRequest, SemanticRole,
};
use graphshell_endpoint::{
    IntentSink, PresentationSource, ProjectionCatalog, ProjectionNoticeSource, ProjectionSource,
    ResumableProjectionSource,
};
use sceno::{
    Arrangement, Footprint, InstanceId, ProjectedItem, Representation, Scene, Score, Size2,
    SourceRef, Transform2,
};
use scenotime::{Revision, SceneEpoch, SceneSnapshot};
use serde::{Deserialize, Serialize};

pub const CLASS: &str = "progression";
pub const SESSION: &str = "woodshed.tune/chart";
const CARD: Size2 = Size2 { w: 280.0, h: 56.0 };
const GAP: f32 = 64.0;
const COLUMNS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tune {
    title: String,
    body: String,
    attrs: BTreeMap<String, String>,
    revision: u64,
}

impl Tune {
    fn fingerprint(&self) -> String {
        let source = serde_json::to_vec(&(&self.body, &self.attrs)).expect("strings encode");
        ContentHash::of(&source)
            .to_string()
            .chars()
            .take(16)
            .collect()
    }

    fn block(&self) -> BlockInput {
        BlockInput {
            class: CLASS.into(),
            body: self.body.clone(),
            attrs: self.attrs.clone(),
            revision: self.fingerprint(),
            selected: Vec::new(),
            pattern: String::new(),
        }
    }
}

struct Owner {
    adapter: Box<dyn BlockAdapter + Send>,
    path: PathBuf,
    document: String,
    name: String,
    epoch: SceneEpoch,
    tune: Tune,
}

/// The tune and its one store. Every session of every peer shares it.
#[derive(Clone)]
pub struct TuneOwner(Arc<Mutex<Owner>>);

impl TuneOwner {
    /// Opens the tune at `path`, or starts it from the adapter's own example.
    pub fn open(
        path: &Path,
        document: &str,
        name: &str,
        adapter: Box<dyn BlockAdapter + Send>,
        epoch: u64,
    ) -> Result<Self, String> {
        if adapter.claim().class != CLASS {
            return Err(format!(
                "the adapter edits {}, not {CLASS}",
                adapter.claim().class
            ));
        }
        let tune = match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map_err(|error| format!("{}: {error}", path.display()))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let example = adapter
                    .claim()
                    .example
                    .clone()
                    .ok_or("the adapter has no example tune")?;
                let tune = Tune {
                    title: example.title,
                    body: example.body,
                    attrs: example.attrs,
                    revision: 1,
                };
                store(path, &tune)?;
                tune
            },
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Ok(Self(Arc::new(Mutex::new(Owner {
            adapter,
            path: path.to_owned(),
            document: document.into(),
            name: name.into(),
            epoch: SceneEpoch(epoch),
            tune,
        }))))
    }

    /// One peer's session. Each hears about every change once.
    pub fn session(&self) -> TuneSession {
        TuneSession {
            told: self.owner().tune.revision,
            owner: self.clone(),
        }
    }

    pub fn state(&self) -> (u64, String) {
        let owner = self.owner();
        (owner.tune.revision, owner.tune.fingerprint())
    }

    /// Runs one of the adapter's writes for the owner, as a peer's action would.
    pub fn write(&self, command: &str) -> Result<u64, String> {
        self.owner().write(command)
    }

    fn owner(&self) -> MutexGuard<'_, Owner> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn store(path: &Path, tune: &Tune) -> Result<(), String> {
    let part = path.with_extension("part");
    let bytes = serde_json::to_vec_pretty(tune).map_err(|error| error.to_string())?;
    std::fs::write(&part, bytes)
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|error| format!("{}: {error}", path.display()))
}

impl Owner {
    fn write(&mut self, command: &str) -> Result<u64, String> {
        let offered = self
            .adapter
            .claim()
            .commands
            .iter()
            .find(|offered| offered.id == command && offered.kind == CommandKind::Write)
            .ok_or_else(|| format!("the tune has no action {command}"))?;
        let arg = offered.arg.as_ref().map_or("", |arg| arg.default.as_str());
        let RunResult::Attrs(attrs) = self
            .adapter
            .run(&self.tune.block(), command, arg)
            .map_err(|error| error.to_string())?
        else {
            return Err(format!("{command} did not answer with the tune"));
        };
        let tune = Tune {
            attrs,
            revision: self.tune.revision + 1,
            ..self.tune.clone()
        };
        store(&self.path, &tune)?;
        self.tune = tune;
        Ok(self.tune.revision)
    }

    fn actions(&self) -> Vec<AdvertisedAction> {
        self.adapter
            .claim()
            .commands
            .iter()
            .filter(|command| command.kind == CommandKind::Write)
            .map(|command| AdvertisedAction {
                intent: IntentReference(command.id.clone()),
                label: command.label.clone(),
                explanation: format!("Changes the tune kept on {}.", self.name),
                payload_schema: format!("woodshed/{}/v1", command.id),
                input_form: None,
                effect: IntentEffect::DomainTruth,
                icon: None,
            })
            .collect()
    }

    fn labels(&self) -> Vec<String> {
        let block = self.tune.block();
        let mut labels = vec![
            self.tune.title.clone(),
            format!("Chart source revision {}", self.tune.fingerprint()),
            format!("Woodshed tune kept on {}", self.name),
        ];
        let ask = ViewAsk {
            mode: "chart".into(),
            width: 640.0,
            selected: None,
        };
        match self.adapter.view(&block, &ask) {
            Ok(Some(view)) => labels.extend(view.regions().into_iter().map(|region| region.label)),
            _ => labels.extend(
                self.adapter
                    .rows(&block)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|row| row.label),
            ),
        }
        labels
    }

    fn snapshot(&self, session: &ProjectionSession) -> ProjectionSnapshot {
        let mut scene = Scene::new();
        let source = scene.intern_source(SourceRef::new("woodshed", &self.document));
        let mut presentation = PresentationManifest::default();
        for (index, label) in self.labels().into_iter().enumerate() {
            let (column, row) = (index % COLUMNS, index / COLUMNS);
            scene.items.push(ProjectedItem {
                source,
                space: Scene::WORLD,
                transform: Transform2::translation(
                    column as f32 * (CARD.w + GAP),
                    row as f32 * (CARD.h + GAP),
                ),
                footprint: Footprint::Rect { size: CARD },
                representation: Representation::Card,
                layer: 0,
                visible: true,
                hit: None,
                channels: Vec::new(),
            });
            let key = PresentationKey(format!("tune:{index}"));
            presentation.bindings.push(PresentationBinding {
                instance: InstanceId(index as u32),
                key: key.clone(),
            });
            presentation.offers.insert(
                key,
                vec![PresentationOffer {
                    codec: PresentationCodec::NativeGlyphV1,
                    resource: ContentHash::of(label.as_bytes()),
                    byte_size: label.len() as u64,
                    requires: PresentationCapability::NativeGlyph,
                    semantics: PresentationSemantics {
                        label,
                        role: SemanticRole::Graphic,
                        bounds: BoundsRelationship::FitWithinFootprint,
                        actions: if index == 0 {
                            self.actions()
                        } else {
                            Vec::new()
                        },
                    },
                }],
            );
        }
        ProjectionSnapshot {
            version: ProtocolVersion::V1,
            session: session.clone(),
            scene: SceneSnapshot::from_dense(self.epoch, Revision(self.tune.revision), scene)
                .expect("a grid of cards is a valid scene"),
            presentation,
            cache_policy: CachePolicy::default(),
        }
    }
}

pub struct TuneSession {
    owner: TuneOwner,
    told: u64,
}

fn known(session: &ProjectionSession) -> Result<(), String> {
    (session.0 == SESSION)
        .then_some(())
        .ok_or_else(|| "request names another session".into())
}

impl ProjectionCatalog for TuneSession {
    fn describe(&self) -> EndpointDescriptor {
        let owner = self.owner.owner();
        EndpointDescriptor {
            label: format!("Woodshed on {}", owner.name),
            projections: vec![ProjectionOffer {
                label: owner.tune.title.clone(),
                request: ProjectionRequest {
                    version: ProtocolVersion::V1,
                    session: ProjectionSession(SESSION.into()),
                    score: Score::new(Arrangement::Spiral(Default::default())),
                },
            }],
        }
    }
}

impl ProjectionSource for TuneSession {
    type Error = String;

    fn snapshot(&mut self, request: ProjectionRequest) -> Result<ProjectionSnapshot, String> {
        known(&request.session)?;
        Ok(self.owner.owner().snapshot(&request.session))
    }
}

impl PresentationSource for TuneSession {
    type Error = String;

    fn resource(&mut self, request: ResourceRequest) -> Result<ResourceResponse, String> {
        known(&request.session)?;
        let bytes = self
            .owner
            .owner()
            .labels()
            .into_iter()
            .map(String::into_bytes)
            .find(|bytes| ContentHash::of(bytes) == request.resource)
            .ok_or("no such resource")?;
        Ok(ResourceResponse {
            session: request.session,
            resource: request.resource,
            bytes,
        })
    }
}

impl ResumableProjectionSource for TuneSession {
    type Error = String;

    fn resume(&mut self, request: ResumeRequest) -> Result<ResumeReply, String> {
        known(&request.session)?;
        let owner = self.owner.owner();
        if request.epoch == owner.epoch && request.revision.0 == owner.tune.revision {
            return Ok(ResumeReply::Current(ProjectionAck {
                session: request.session,
                epoch: request.epoch,
                revision: request.revision,
            }));
        }
        Ok(ResumeReply::Snapshot(Box::new(
            owner.snapshot(&request.session),
        )))
    }
}

impl ProjectionNoticeSource for TuneSession {
    type Error = String;

    fn poll_notice(&mut self) -> Result<Option<CarrierNotice>, String> {
        let owner = self.owner.owner();
        if self.told == owner.tune.revision {
            return Ok(None);
        }
        self.told = owner.tune.revision;
        Ok(Some(CarrierNotice {
            session: ProjectionSession(SESSION.into()),
            epoch: owner.epoch,
            revision: Revision(self.told),
        }))
    }
}

impl IntentSink for TuneSession {
    type Error = String;

    fn invoke(&mut self, intent: IntentInvocation) -> Result<IntentResult, String> {
        known(&intent.session)?;
        let mut owner = self.owner.owner();
        let revision = Revision(owner.tune.revision);
        if intent.observed_epoch != owner.epoch || intent.observed_revision != revision {
            return Ok(IntentResult::stale(owner.epoch, revision));
        }
        Ok(match owner.write(&intent.intent) {
            Ok(_) => IntentResult::Accepted,
            Err(reason) => IntentResult::Rejected { reason },
        })
    }
}

#[cfg(test)]
mod tests;
