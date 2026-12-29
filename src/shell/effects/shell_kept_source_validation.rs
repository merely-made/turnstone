use super::*;
use crate::panes::PaneId;
use crate::saved_sources::KeptSource;
use crate::swatch_pane::validation::{
    EvidenceResponse, EvidenceTarget, KeptSchema, Response, Shapes,
};
use crate::trail_memory::{
    EvidenceRequest, TrailCommand, ValidationCommand as Command, ValidationRequest,
};

impl Shell {
    pub(in crate::shell) fn validate_kept_source(
        &mut self,
        pane: PaneId,
        source: KeptSource,
        shapes: Shapes,
    ) {
        if !self.app.admits_neighborhood_validation(pane, &source) {
            return;
        }
        if shapes.changes_shapes()
            && self
                .renderers
                .gloss
                .get(&pane)
                .is_some_and(|view| view.validation_is_historical(&source))
        {
            return;
        }
        if matches!(shapes, Shapes::ChooseShEx) {
            let pick = |key: &str, title: &str, kind: &str, suffixes: &[&str]| {
                std::env::var_os("TURNSTONE_SCENARIO")
                    .and_then(|_| std::env::var_os(key))
                    .filter(|path| !path.is_empty())
                    .map(std::path::PathBuf::from)
                    .or_else(|| {
                        rfd::FileDialog::new()
                            .set_title(title)
                            .add_filter(kind, suffixes)
                            .pick_file()
                    })
            };
            let Some(schema) = pick(
                "TURNSTONE_SCENARIO_SHEX_FILE",
                "Choose a ShEx schema",
                "ShExC or ShExJ",
                &["shex", "shexc", "shexj", "json"],
            ) else {
                return;
            };
            let Some(map) = pick(
                "TURNSTONE_SCENARIO_SHAPE_MAP",
                "Choose a compact shape map",
                "Shape map",
                &["map", "smap", "shapemap", "txt"],
            ) else {
                return;
            };
            self.act(Action::ValidateKeptSource {
                pane,
                source,
                shapes: Shapes::ShEx { schema, map },
            });
            return;
        }
        if matches!(
            shapes,
            Shapes::Choose | Shapes::ChoosePack | Shapes::ChoosePackWithSchema { .. }
        ) {
            let pack = shapes != Shapes::Choose;
            let dialog = rfd::FileDialog::new();
            let dialog = if pack {
                dialog
                    .set_title("Choose a SHACL shape pack")
                    .add_filter("Mere packs", &["pack"])
            } else {
                dialog
                    .set_title("Choose SHACL shapes")
                    .add_filter("Turtle shapes", &["ttl"])
            };
            let scenario_choice = std::env::var_os("TURNSTONE_SCENARIO")
                .and_then(|_| std::env::var_os("TURNSTONE_SCENARIO_SHAPES_FILE"))
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from);
            if let Some(path) = scenario_choice.or_else(|| dialog.pick_file()) {
                let selected = match shapes {
                    Shapes::ChoosePackWithSchema { kept, files } => {
                        let mut schema = Vec::new();
                        for source in kept {
                            let Some(attempt) = self.app.admit_pinned_kept_source(&source) else {
                                return;
                            };
                            let Some(stored) = attempt.stored.clone() else {
                                return;
                            };
                            schema.push(KeptSchema {
                                source,
                                capture: attempt.request.clone(),
                                stored,
                            });
                        }
                        let files = if files {
                            let scenario = std::env::var_os("TURNSTONE_SCENARIO")
                                .and_then(|_| std::env::var_os("TURNSTONE_SCENARIO_SCHEMA_FILE"))
                                .filter(|path| !path.is_empty())
                                .map(|path| vec![std::path::PathBuf::from(path)]);
                            let Some(files) = scenario.or_else(|| {
                                rfd::FileDialog::new()
                                    .set_title("Choose RDF schema files")
                                    .add_filter(
                                        "RDF",
                                        &["ttl", "nt", "nq", "trig", "rdf", "xml", "jsonld"],
                                    )
                                    .pick_files()
                            }) else {
                                return;
                            };
                            files
                        } else {
                            Vec::new()
                        };
                        Shapes::PackWithSchema {
                            path,
                            files,
                            kept: schema,
                        }
                    },
                    Shapes::ChoosePack => Shapes::Pack(path),
                    _ => Shapes::File(path),
                };
                self.act(Action::ValidateKeptSource {
                    pane,
                    source,
                    shapes: selected,
                });
            }
            return;
        }
        let Some(capture) = self.app.admit_structured_validation(&source) else {
            return;
        };
        let Some(stored) = capture.stored.clone() else {
            return;
        };
        let request = uuid::Uuid::new_v4();
        let generation = self.app.source_capture_generation;
        let command = ValidationRequest {
            request,
            pane,
            shapes,
            read: crate::trail_memory::KeptDocumentRead {
                generation,
                capture: capture.request.clone(),
                stored,
                directory: crate::trail_memory::memory_dir(&self.app.session_dir()),
                source: source.clone(),
            },
        };
        if !self
            .renderers
            .gloss
            .get_mut(&pane)
            .is_some_and(|view| view.begin_validation(&source, request))
        {
            return;
        }
        if !self
            .trail_handle
            .command(TrailCommand::ValidateKeptSource(Box::new(
                Command::Validate(command),
            )))
        {
            self.accept_kept_source_validation(Response {
                generation,
                request,
                pane,
                source,
                result: Err("The kept source store is unavailable.".into()),
            });
        }
        self.request_redraw();
    }

    pub(in crate::shell) fn accept_kept_source_validation(&mut self, response: Response) {
        let admitted = self.app.source_capture_generation == response.generation
            && self
                .app
                .admits_neighborhood_validation(response.pane, &response.source);
        if let Some(view) = self.renderers.gloss.get_mut(&response.pane) {
            view.finish_validation(response, admitted);
            self.request_redraw();
        }
    }

    pub(in crate::shell) fn open_validation_evidence(
        &mut self,
        pane: PaneId,
        target: EvidenceTarget,
    ) {
        if !self
            .app
            .admits_neighborhood_validation(pane, &target.source)
        {
            return;
        }
        let Some((revision, historical)) = self
            .renderers
            .gloss
            .get(&pane)
            .and_then(|view| view.validation_evidence(&target))
            .map(|report| (report.projection.revision().clone(), report.historical))
        else {
            return;
        };
        let generation = self.app.source_capture_generation;
        let request = EvidenceRequest {
            generation,
            pane,
            target: target.clone(),
            revision,
            historical,
            directory: crate::trail_memory::memory_dir(&self.app.session_dir()),
        };
        if !self
            .trail_handle
            .command(TrailCommand::ValidateKeptSource(Box::new(
                Command::OpenEvidence(request),
            )))
        {
            self.accept_validation_evidence(EvidenceResponse {
                generation,
                pane,
                target,
                result: Err("The kept source store is unavailable.".into()),
            });
        }
    }

    pub(in crate::shell) fn accept_validation_evidence(&mut self, response: EvidenceResponse) {
        let EvidenceResponse {
            generation,
            pane,
            target,
            result,
        } = response;
        if self.app.source_capture_generation != generation
            || !self
                .app
                .admits_neighborhood_validation(pane, &target.source)
        {
            return;
        }
        let Some(report) = self
            .renderers
            .gloss
            .get(&pane)
            .and_then(|view| view.validation_evidence(&target))
        else {
            return;
        };
        let file_evidence = report.schema_files.contains(&target.order);
        let block_evidence = if let Some(schema) = report.schema_blocks.get(&target.order) {
            Some((
                schema.source.clone(),
                schema.origin.clone(),
                schema.block.clone(),
            ))
        } else {
            report
                .blocks
                .iter()
                .find(|block| block.place.order == target.order)
                .map(|block| (target.source.clone(), report.origin.clone(), block.clone()))
        };
        let historical = report
            .historical
            .map(|_| report.projection.revision().cursor.0);
        let result = result.and_then(|()| {
            if file_evidence {
                return Ok(());
            }
            let (source, origin, block) =
                block_evidence.ok_or("The supporting source block is unavailable.")?;
            self.reveal_structured_source(&source, &origin, &source.capture_hash, block, historical)
        });
        if let Some(view) = self.renderers.gloss.get_mut(&pane) {
            view.record_evidence_open(target.order, result);
            self.request_redraw();
        }
    }
}
