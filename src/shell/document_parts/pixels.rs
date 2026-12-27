//! Sample the reader's actual texture before the window compositor can
//! overlay application controls. A changed edition retires the request.
use super::super::{CompositeLayer, NodeDocuments, NodeSurfaces};
use super::*;
use crate::document_parts::media::{self, Frame};
use crate::surface::{SurfaceId, SurfaceKind};
use genet_render_host::{PendingRgbaReadback, RenderCore};
use std::time::{Duration, Instant};

pub(super) struct Viewport {
    pane: PaneId,
    graph: GraphId,
    runtime: Uuid,
    member: Uuid,
    admission: Option<Uuid>,
    origin: Option<[f64; 2]>,
    claim: custody::Claim,
    crop: Crop,
    created: Instant,
    sampled: Option<Result<Sample, String>>,
}
struct Sample {
    id: SurfaceId,
    identity: (u64, u64),
    scale: f32,
    pixels: PendingRgbaReadback,
}

impl Work {
    pub(in crate::shell) fn sample_viewport(
        &mut self,
        layers: &[CompositeLayer],
        documents: &NodeDocuments,
        core: &RenderCore,
    ) {
        let Some(v) = self.viewport.as_mut().filter(|v| v.sampled.is_none()) else {
            return;
        };
        let mut visible = layers
            .iter()
            .filter(|l| matches!(l.kind,SurfaceKind::Content(node) if node==v.member));
        let Some(layer) = visible.next() else { return };
        v.sampled = Some((|| {
            if visible.next().is_some() {
                return Err("Show just the appearance to capture in Read".into());
            }
            let id = SurfaceId(layer.id);
            let s = documents
                .appearance(v.member, id)
                .and_then(|d| d.session_identity())
                .ok_or("Reader unavailable")?;
            let texture = layer
                .raster
                .as_ref()
                .ok_or("This reader does not expose pixels")?;
            let [w, h] = layer.dimensions;
            let pixels = core
                .start_rgba8_readback(texture, w, h)
                .map_err(|e| e.to_string())?;
            Ok(Sample {
                id,
                identity: (s.instance_id, s.generation),
                scale: layer.raster_scale,
                pixels,
            })
        })());
    }
}

fn capture((target, content): (Target, Vec<u8>)) -> Capture {
    Capture {
        target,
        kind: CaptureKind::Crop,
        content,
        media_type: "image/png".into(),
    }
}

pub(super) fn image(crop: &Crop, bytes: &[u8], doc: &Reading) -> Result<Capture, String> {
    media::crop_image(crop, doc, bytes, crate::retained_clip::limits()?.max_bytes).map(capture)
}

impl Shell {
    pub(super) fn capture_crop(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        crop: Crop,
    ) -> Result<(), String> {
        let member = self.copy_source_for(pane, &crop.target)?;
        let map = &self.app.graph_views.parts.get(pane).maps[&member];
        if map.part(&crop.target).is_some_and(|p| p.kind == "raster") {
            let bytes = self.part_media(member, &crop.target)?;
            let map = &self.app.graph_views.parts.get(pane).maps[&member];
            let image = image(&crop, &bytes, map.reading())?;
            return self.finish_crop(pane, graph, member, crop, image);
        }
        if self.part_work.viewport.is_some() || !self.part_work.crops.is_empty() {
            return Err("A viewport capture is already pending".into());
        }
        if self.content_sessions.surface_mut(&member).is_some() {
            let id = self.request_page_capture(member)?;
            self.part_work.crops.insert(id.get(), (pane, member, crop));
        } else {
            let runtime = self
                .app
                .graph_runtimes
                .get(graph)
                .ok_or("Map unavailable")?
                .instance;
            let admission = self.content_sessions.admission(member);
            let origin = self.observed_scroll(member);
            let claim = self.part_claim()?;
            self.part_work.viewport = Some(Viewport {
                pane,
                graph,
                runtime,
                member,
                admission,
                origin,
                claim,
                crop,
                created: Instant::now(),
                sampled: None,
            });
        }
        self.part_status(pane, "Capturing visible Read viewport…");
        Ok(())
    }
    pub(super) fn poll_part_viewport(&mut self) {
        let Some(mut v) = self.part_work.viewport.take() else {
            return;
        };
        let pane = v.pane;
        let result = (|| -> Result<(), String> {
            if self.app.graph_for_pane(v.pane) != Some(v.graph)
                || self.app.graph_runtimes.get(v.graph).map(|g| g.instance) != Some(v.runtime)
                || self.content_sessions.admission(v.member) != v.admission
                || !v.claim.valid(self)
            {
                return Err("Capture destination or document changed".into());
            }
            if v.created.elapsed() > Duration::from_secs(5) {
                return Err("Show this document beside Map in Read and retry Crop".into());
            }
            let Some(sample) = v.sampled.as_mut() else {
                self.part_work.viewport = Some(v);
                self.request_redraw();
                return Ok(());
            };
            let sample = sample.as_mut().map_err(|e| e.clone())?;
            let Some(pixels) = sample.pixels.poll() else {
                self.part_work.viewport = Some(v);
                self.request_redraw();
                return Ok(());
            };
            let pixels = pixels.map_err(|e| e.to_string())?;
            let session = self
                .content_sessions
                .appearance(v.member, sample.id)
                .and_then(|d| d.session_identity())
                .ok_or("Reader closed during capture")?;
            if sample.identity != (session.instance_id, session.generation)
                || self.copy_source_for(v.pane, &v.crop.target)? != v.member
            {
                return Err("Capture source changed".into());
            }
            let scroll = self.observed_scroll(v.member);
            if scroll != v.origin {
                return Err("Reader scrolled during capture · choose Crop again".into());
            }
            let frame = Frame {
                origin: scroll.unwrap_or_default(),
                scale: [f64::from(sample.scale); 2],
                space: if scroll.is_some() {
                    "document-css-px"
                } else {
                    "reader-viewport"
                },
                stamp: format!(
                    "read:{}:{}:{}",
                    session.instance_id, session.generation, sample.id.0
                ),
            };
            let doc = self.document_reading(
                v.graph,
                v.member,
                v.crop.target.edition.representation == "observed",
            )?;
            let data = media::crop_viewport(
                &v.crop,
                &doc,
                frame,
                &pixels.rgba,
                (pixels.width, pixels.height),
                [0, 0, pixels.width, pixels.height],
                crate::retained_clip::limits()?.max_bytes,
            )?;
            self.finish_crop(v.pane, v.graph, v.member, v.crop, capture(data))
        })();
        if let Err(e) = result {
            self.part_status(pane, e)
        }
    }

    pub(in crate::shell) fn complete_document_crop(
        &mut self,
        id: u64,
        member: Uuid,
        result: Result<(&[u8], inker::PageCaptureViewportFacts, Option<f32>), String>,
    ) {
        let Some((pane, owner, crop)) = self.part_work.crops.remove(&id) else {
            return;
        };
        let outcome = (|| -> Result<(), String> {
            let (bytes, facts, scale) = result?;
            if owner != member || self.copy_source_for(pane, &crop.target)? != member {
                return Err("Capture source changed".into());
            }
            let graph = self.app.graph_for_pane(pane).ok_or("Map closed")?;
            let doc = self.document_reading(
                graph,
                member,
                crop.target.edition.representation == "observed",
            )?;
            let mut reader = image::ImageReader::with_format(
                std::io::Cursor::new(bytes),
                image::ImageFormat::Png,
            );
            let limit = crate::retained_clip::limits()?.max_bytes;
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(limit);
            reader.limits(limits);
            let pixels = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
            let (w, h) = pixels.dimensions();
            if (w, h) != (facts.output_width_pixels, facts.output_height_pixels) {
                return Err("Invalid captured dimensions".into());
            }
            let frame = Frame {
                origin: facts
                    .css_scroll_origin
                    .map(|o| [o.x.into(), o.y.into()])
                    .unwrap_or_default(),
                scale: facts
                    .css_viewport_extent
                    .map(|v| {
                        [
                            f64::from(w) / f64::from(v.width),
                            f64::from(h) / f64::from(v.height),
                        ]
                    })
                    .unwrap_or([f64::from(scale.unwrap_or(1.)); 2]),
                space: if facts.css_scroll_origin.is_some()
                    && (facts.css_viewport_extent.is_some() || scale.is_some())
                {
                    "document-css-px"
                } else {
                    "reader-viewport"
                },
                stamp: format!("viewport:{member}:{id}"),
            };
            let data = media::crop_viewport(
                &crop,
                &doc,
                frame,
                pixels.as_raw(),
                (w, h),
                [0, 0, w, h],
                limit,
            )?;
            self.finish_crop(pane, graph, member, crop, capture(data))
        })();
        if let Err(e) = outcome {
            self.part_status(pane, e)
        }
    }

    fn finish_crop(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        member: Uuid,
        crop: Crop,
        image: Capture,
    ) -> Result<(), String> {
        let doc = &self.app.graph_views.parts.get(pane).maps[&member];
        let mut captures = vec![image];
        for (target, body) in crop.companions(doc.reading())? {
            let kind = if target.selectors.is_empty() {
                CaptureKind::Element
            } else {
                CaptureKind::Highlight
            };
            captures.push(Capture {
                target,
                kind,
                content: body.into_bytes(),
                media_type: "text/plain".into(),
            })
        }
        let links = crop.links(doc.reading());
        self.capture_parts(pane, graph, captures, crop.credit, links)
    }
}
