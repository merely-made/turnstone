use graphshell_host::page_markup::Place;
use layout_dom_api::LayoutDom;

use super::*;
use crate::contributed_surface::SurfaceProviderRegistry;
use crate::panes::GraphId;
use crate::saved_sources::Key;

#[test]
fn the_reader_renders_literal_text_and_rejects_another_session() {
    let reader = Reader::default();
    let session = SessionId::new();
    let source = Reader::source(session);
    let text = "{\"description\":\"<a href='https://example.test'>link</a>\"}\n";
    let block = Block {
        source: "https://example.test/response".into(),
        capture: "blake3:example".into(),
        part: SourceBlock {
            name: "Microdata at DOM position 4".into(),
            place: Place {
                order: 4,
                element_id: Some("evidence".into()),
                text: text.into(),
            },
        },
        historical_cursor: None,
    };
    *reader.current.borrow_mut() = Some(OpenBlock {
        admission: KeptSource {
            key: Key {
                session,
                graph: GraphId::new(),
                node: Uuid::new_v4(),
                annotation_manifest: "blake3:annotation".into(),
            },
            request: Uuid::new_v4(),
            capture_hash: "blake3:example".into(),
        },
        generation: Uuid::new_v4(),
        block: Rc::new(block),
    });
    let kind = PaneKindId::new(PANE_KIND);
    let mut registry = SurfaceProviderRegistry::new();
    registry
        .register_provider(Provider::new(reader.clone()))
        .unwrap();
    let pane = registry.admit(&kind, &source).unwrap();
    assert!(pane.availability().is_available());
    let dom = pane.dom_ref();
    let pre = dom.all_with_class(dom.document(), "source-block-text")[0];
    let children: Vec<_> = dom.dom_children(pre).collect();
    assert_eq!(children.len(), 1);
    assert_eq!(dom.text(children[0]), Some(text));
    let words: Vec<_> = dom
        .dom_children(dom.parent(pre).unwrap())
        .flat_map(|part| dom.dom_children(part).collect::<Vec<_>>())
        .filter_map(|part| dom.text(part))
        .collect();
    assert!(words.contains(&"Microdata at DOM position 4"), "{words:?}");

    let other = registry
        .admit(&kind, &Reader::source(SessionId::new()))
        .unwrap();
    assert!(!other.availability().is_available());
    reader.current.borrow_mut().take();
    let revoked = registry.admit(&kind, &source).unwrap();
    assert!(!revoked.availability().is_available());
}
