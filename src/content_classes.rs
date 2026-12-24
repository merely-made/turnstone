use std::cell::LazyCell;

use cartography::canvas::Canvas;
use eidetic::schema_facets::SchemaFacetValidator;
use eidetic::{MereNativeFieldSpec, MereNativeSchemaBuilder, SchemaDefinition, SchemaFormat};
use kernel::graph::{Graph, Node};
use periplus::{
    CLASS_FACET, ClassError, ClassMembership, ClassRegistry, ContentClass, FacetError, FacetId,
    NodeFacets,
};
use serde_json::{Value, json};

pub(crate) const WEB_PAGE_CLASS: &str = "turnstone.web-page";
pub(crate) const NOTE_CLASS: &str = "turnstone.note";
pub(crate) const DOWNLOAD_CLASS: &str = "turnstone.download";
pub(crate) const SITE_CLASS: &str = "turnstone.site";
pub(crate) const WEB_PAGE_FACET: &str = "web.page";
pub(crate) use knot_versions::note::FACET as NOTE_DOCUMENT_FACET;
pub(crate) const DOWNLOAD_FACET: &str = "download.response";
pub(crate) const REDSHANK_PROGRESS_FACET: &str = "redshank.progress";
pub(crate) const REDSHANK_NOTE_FACET: &str = "redshank.note";

pub(crate) struct BuiltinContentClasses {
    pub registry: ClassRegistry,
    pub validator: SchemaFacetValidator,
}

impl BuiltinContentClasses {
    pub fn new() -> Self {
        let mut validator = SchemaFacetValidator::new();
        validator.register(
            FacetId::new(WEB_PAGE_FACET),
            MereNativeSchemaBuilder::new("turnstone.web-page/v1")
                .description("Derived web-page profile")
                .field("version", MereNativeFieldSpec::U64, true)
                .field("address", MereNativeFieldSpec::String, true)
                .field("host", MereNativeFieldSpec::String, false)
                .build(),
        );
        knot_versions::note::register(&mut validator);
        validator.register(
            FacetId::new(DOWNLOAD_FACET),
            MereNativeSchemaBuilder::new("turnstone.download/v1")
                .description("Downloaded response custody and destination metadata")
                .field("version", MereNativeFieldSpec::U64, true)
                .field("source_url", MereNativeFieldSpec::String, true)
                .field("received_at_ms", MereNativeFieldSpec::U64, true)
                .field("byte_size", MereNativeFieldSpec::U64, true)
                .field("status", MereNativeFieldSpec::String, true)
                .field("media_type", MereNativeFieldSpec::String, false)
                .field("content_disposition", MereNativeFieldSpec::String, false)
                .field("destination_path", MereNativeFieldSpec::String, false)
                .field("content_hash", MereNativeFieldSpec::String, false)
                .field("error", MereNativeFieldSpec::String, false)
                .build(),
        );
        validator.register(
            FacetId::new(REDSHANK_PROGRESS_FACET),
            MereNativeSchemaBuilder::new("turnstone.redshank-progress/v1")
                .description("Listening progress on one podcast episode")
                .field("version", MereNativeFieldSpec::U64, true)
                .field("item_id", MereNativeFieldSpec::String, true)
                .field("position_ms", MereNativeFieldSpec::U64, true)
                .field("completed", MereNativeFieldSpec::Bool, true)
                .field("updated_at_ms", MereNativeFieldSpec::U64, true)
                .build(),
        );
        validator.register(
            FacetId::new(REDSHANK_NOTE_FACET),
            MereNativeSchemaBuilder::new("turnstone.redshank-note/v1")
                .description("One timed note's source anchor")
                .field("version", MereNativeFieldSpec::U64, true)
                .field("item_id", MereNativeFieldSpec::String, true)
                .field("annotation_id", MereNativeFieldSpec::String, true)
                .field("offset_ms", MereNativeFieldSpec::U64, true)
                .build(),
        );
        validator.register(
            FacetId::new(CLASS_FACET),
            SchemaDefinition {
                format: SchemaFormat::JsonSchema,
                schema_id: "chartulary.class/v1".to_string(),
                body: json!({"type": "string", "minLength": 1}),
            },
        );

        let mut registry = ClassRegistry::new();
        registry.register(
            ContentClass::new(
                WEB_PAGE_CLASS,
                [(
                    FacetId::new(WEB_PAGE_FACET),
                    "turnstone.web-page/v1".to_string(),
                )],
            )
            .with_label("Web page"),
        );
        registry.register(
            ContentClass::new(
                NOTE_CLASS,
                [(
                    FacetId::new(NOTE_DOCUMENT_FACET),
                    knot_versions::note::SCHEMA.to_string(),
                )],
            )
            .with_label("Note"),
        );
        registry.register(
            ContentClass::new(
                DOWNLOAD_CLASS,
                [(
                    FacetId::new(DOWNLOAD_FACET),
                    "turnstone.download/v1".to_string(),
                )],
            )
            .with_label("Download"),
        );
        registry.register(
            ContentClass::new(incipit::collections::COLLECTION_CLASS, []).with_label("Collection"),
        );
        registry.register(ContentClass::new(SITE_CLASS, []).with_label("Site"));
        Self {
            registry,
            validator,
        }
    }
}

const CLASS_FACETS: [&str; 4] = [
    CLASS_FACET,
    WEB_PAGE_FACET,
    NOTE_DOCUMENT_FACET,
    DOWNLOAD_FACET,
];

enum BuiltinClass {
    WebPage,
    Note,
    Download,
}

fn given_elsewhere(class: Option<&Value>) -> bool {
    class.and_then(Value::as_str).is_some_and(|class| {
        !class.is_empty() && ![WEB_PAGE_CLASS, NOTE_CLASS, DOWNLOAD_CLASS].contains(&class)
    })
}

fn classify(node: &Node, is_download: bool) -> Option<BuiltinClass> {
    let url = node.url();
    if is_download {
        Some(BuiltinClass::Download)
    } else if node.body.is_some() || url.starts_with("mere://") {
        Some(BuiltinClass::Note)
    } else if url.starts_with("http://") || url.starts_with("https://") {
        Some(BuiltinClass::WebPage)
    } else {
        None
    }
}

fn class_values(
    node: &Node,
    held: Option<&NodeFacets>,
    ids: &[FacetId; 4],
) -> Option<[Option<Value>; 4]> {
    if given_elsewhere(held.and_then(|facets| facets.get(&ids[0]))) {
        return None;
    }
    let download = held.and_then(|facets| facets.get(&ids[3]));
    Some(match classify(node, download.is_some())? {
        BuiltinClass::WebPage => {
            let host = url::Url::parse(node.url())
                .ok()
                .and_then(|parsed| parsed.host_str().map(str::to_owned))
                .unwrap_or_default();
            let page = json!({"version": 1, "address": node.url(), "host": host});
            [Some(json!(WEB_PAGE_CLASS)), Some(page), None, None]
        },
        BuiltinClass::Note => {
            let format = node.media_type.as_deref().unwrap_or("text/djot");
            let note = json!({"version": 1, "format": format});
            [Some(json!(NOTE_CLASS)), None, Some(note), None]
        },
        BuiltinClass::Download => [Some(json!(DOWNLOAD_CLASS)), None, None, download.cloned()],
    })
}

pub(crate) fn reconcile(canvas: &mut Canvas) -> Result<usize, FacetError> {
    reconcile_since(canvas, None)
}

pub(crate) fn reconcile_since(
    canvas: &mut Canvas,
    checked: Option<&Graph>,
) -> Result<usize, FacetError> {
    let ids = CLASS_FACETS.map(FacetId::new);
    let builtins = LazyCell::new(BuiltinContentClasses::new);
    let mut due = Vec::new();
    for node in crate::app::pages_since(canvas.graph(), checked) {
        let held = canvas.facets().facets_of(&node.id);
        let Some(values) = class_values(node, held, &ids) else {
            continue;
        };
        let stored = |id| held.and_then(|facets| facets.get(id));
        if ids.iter().zip(&values).any(|(id, value)| stored(id) != value.as_ref()) {
            due.push((node.id, values));
        } else if let (Some(facets), Some(_)) = (held, &values[3]) {
            admit(&builtins, facets)?;
        }
    }
    if due.is_empty() {
        return Ok(0);
    }
    let changed = due.len();
    let edited = crate::graph_facets::try_edit_canvas_facets(canvas, |facets| {
        for (node, values) in due {
            for (id, value) in ids.iter().zip(values) {
                match value {
                    Some(value) => facets.set(node, id.clone(), value, &builtins.validator)?,
                    None => drop(facets.remove(&node, id)),
                }
            }
            admit(&builtins, facets.facets_of(&node).expect("a page just given its class"))?;
        }
        Ok(changed)
    });
    edited.unwrap_or_else(|reason| {
        Err(FacetError {
            facet: FacetId::new(CLASS_FACET),
            reason,
        })
    })
}

fn admit(builtins: &BuiltinContentClasses, facets: &NodeFacets) -> Result<(), FacetError> {
    let ClassMembership::Known(class) = builtins.registry.membership(facets) else {
        return Err(FacetError {
            facet: FacetId::new(CLASS_FACET),
            reason: "reconciled content class is not registered".into(),
        });
    };
    class
        .admits(facets, &builtins.validator)
        .map_err(|error| match error {
            ClassError::MissingFacet(facet) => FacetError {
                facet,
                reason: "required content-class facet is absent".into(),
            },
            ClassError::InvalidFacet(error) => error,
        })
}

pub(crate) struct DownloadFacetRecord<'a> {
    pub source_url: &'a str,
    pub received_at_ms: u64,
    pub byte_size: u64,
    pub status: &'a str,
    pub media_type: Option<&'a str>,
    pub content_disposition: Option<&'a str>,
    pub destination_path: Option<&'a str>,
    pub content_hash: Option<&'a str>,
    pub error: Option<&'a str>,
}

pub(crate) fn set_download_record(
    canvas: &mut cartography::canvas::Canvas,
    node: uuid::Uuid,
    record: DownloadFacetRecord<'_>,
) -> Result<(), FacetError> {
    let builtins = BuiltinContentClasses::new();
    let mut value = serde_json::Map::from_iter([
        ("version".to_string(), json!(1)),
        ("source_url".to_string(), json!(record.source_url)),
        ("received_at_ms".to_string(), json!(record.received_at_ms)),
        ("byte_size".to_string(), json!(record.byte_size)),
        ("status".to_string(), json!(record.status)),
    ]);
    for (key, field) in [
        ("media_type", record.media_type),
        ("content_disposition", record.content_disposition),
        ("destination_path", record.destination_path),
        ("content_hash", record.content_hash),
        ("error", record.error),
    ] {
        if let Some(field) = field {
            value.insert(key.to_string(), json!(field));
        }
    }
    match crate::graph_facets::try_edit_canvas_facets(canvas, |facets| {
        facets.set(
            node,
            FacetId::new(DOWNLOAD_FACET),
            serde_json::Value::Object(value),
            &builtins.validator,
        )?;
        facets.remove(&node, &FacetId::new(WEB_PAGE_FACET));
        facets.remove(&node, &FacetId::new(NOTE_DOCUMENT_FACET));
        facets.set(
            node,
            FacetId::new(CLASS_FACET),
            json!(DOWNLOAD_CLASS),
            &builtins.validator,
        )?;
        Ok(())
    }) {
        Ok(result) => result,
        Err(error) => Err(FacetError {
            facet: FacetId::new(DOWNLOAD_FACET),
            reason: error,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use periplus::ClassMembership;

    #[test]
    fn web_and_note_classes_coexist_and_are_admitted_in_one_graph() {
        let mut canvas = cartography::canvas::Canvas::new();
        let web = canvas.visit("https://example.com/");
        let note = canvas.visit("mere://field-notes");
        let note_id = canvas.graph().get_node(note).unwrap().id;
        assert_eq!(reconcile(&mut canvas).unwrap(), 2);
        let builtins = BuiltinContentClasses::new();
        for key in [web, note] {
            let node = canvas.graph().get_node(key).unwrap();
            let node_facets = canvas.facets().facets_of(&node.id).unwrap();
            let ClassMembership::Known(class) = builtins.registry.membership(node_facets) else {
                panic!("built-in class must resolve");
            };
            class.admits(node_facets, &builtins.validator).unwrap();
        }
        assert_eq!(
            canvas.facets().get(
                &canvas.graph().get_node(web).unwrap().id,
                &FacetId::new(CLASS_FACET),
            ),
            Some(&json!(WEB_PAGE_CLASS))
        );
        assert_eq!(
            canvas.facets().get(&note_id, &FacetId::new(CLASS_FACET)),
            Some(&json!(NOTE_CLASS))
        );
    }

    #[test]
    fn reconciliation_is_idempotent() {
        let mut canvas = cartography::canvas::Canvas::new();
        canvas.visit("https://example.com/");
        assert_eq!(reconcile(&mut canvas).unwrap(), 1);
        assert_eq!(reconcile(&mut canvas).unwrap(), 0);
    }

    #[test]
    fn a_later_check_looks_at_the_pages_that_moved_and_still_finds_every_change() {
        let mut canvas = cartography::canvas::Canvas::new();
        let keys: Vec<_> = (0..3)
            .map(|n| canvas.visit(&format!("https://example.com/{n}")))
            .collect();
        assert_eq!(reconcile(&mut canvas).unwrap(), 3);
        let checked = canvas.graph().clone();
        assert_eq!(reconcile_since(&mut canvas, Some(&checked)).unwrap(), 0);

        let id = |canvas: &Canvas, n: usize| canvas.graph().get_node(keys[n]).unwrap().id;
        let (first, second) = (id(&canvas, 0), id(&canvas, 1));
        let class = FacetId::new(CLASS_FACET);
        crate::graph_facets::edit_canvas_facets(&mut canvas, |facets| facets.remove(&first, &class))
            .unwrap();
        assert!(canvas.set_node_body_for(second, Some("A note".into())));
        canvas.visit("https://example.com/new");
        assert_eq!(reconcile_since(&mut canvas, Some(&checked)).unwrap(), 3);
        assert_eq!(canvas.facets().get(&first, &class), Some(&json!(WEB_PAGE_CLASS)));
        assert_eq!(canvas.facets().get(&second, &class), Some(&json!(NOTE_CLASS)));
        let page = FacetId::new(WEB_PAGE_FACET);
        assert!(canvas.facets().get(&second, &page).is_none());
        assert_eq!(reconcile(&mut canvas).unwrap(), 0, "nothing was missed");
    }

    #[test]
    fn a_download_record_that_breaks_its_schema_is_still_refused() {
        let mut canvas = cartography::canvas::Canvas::new();
        let key = canvas.visit("https://example.com/archive.bin");
        let node = canvas.graph().get_node(key).unwrap().id;
        crate::graph_facets::edit_canvas_facets(&mut canvas, |facets| {
            let facet = FacetId::new(DOWNLOAD_FACET);
            facets.set(node, facet, json!({"version": 1}), &periplus::AcceptAll)
        })
        .unwrap()
        .unwrap();
        assert!(reconcile(&mut canvas).is_err());
    }

    #[test]
    fn download_record_displaces_the_generic_web_page_class() {
        let mut canvas = cartography::canvas::Canvas::new();
        let key = canvas.visit("https://example.com/archive.bin");
        let node = canvas.graph().get_node(key).unwrap().id;
        reconcile(&mut canvas).unwrap();
        set_download_record(
            &mut canvas,
            node,
            DownloadFacetRecord {
                source_url: "https://example.com/archive.bin",
                received_at_ms: 42,
                byte_size: 4,
                status: "completed",
                media_type: Some("application/octet-stream"),
                content_disposition: None,
                destination_path: Some("C:\\Downloads\\archive.bin"),
                content_hash: Some(&"11".repeat(32)),
                error: None,
            },
        )
        .unwrap();
        assert_eq!(reconcile(&mut canvas).unwrap(), 0);
        assert_eq!(
            canvas.facets().get(&node, &FacetId::new(CLASS_FACET)),
            Some(&json!(DOWNLOAD_CLASS))
        );
        assert!(
            canvas
                .facets()
                .get(&node, &FacetId::new(WEB_PAGE_FACET))
                .is_none()
        );
    }
}
