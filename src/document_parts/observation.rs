use chirograph::document::{Edition, Reading, Selector};
use document_session_api::authoring_reads::AuthoringQuad;
use genet_livery::authoring::AuthoringGeometry;
use genet_scripted_dom::{NodeId, ScriptedDom};
use layout_dom_api::LayoutDom;
use std::collections::HashMap;

pub(crate) type Fragments = HashMap<NodeId, Vec<Selector>>;

#[cfg(target_arch = "wasm32")]
pub fn live(
    session: &dyn inker::DocumentSession<netrender::Scene>,
    edition: Edition,
) -> Result<Reading, String> {
    // A session may have its own representation instead of an observed DOM.
    let any = session.as_any_ref();
    if let Some(page) = any.downcast_ref::<genet_documents::LiveryDocumentSession>() {
        let doc = page.document();
        return observe(
            edition,
            page.address(),
            doc.dom(),
            doc.with_authoring_geometry(boxes),
        );
    }
    let doc = any
        .downcast_ref::<mere_document_lanes::ReaderDocumentSession>()
        .map(|s| s.source_document())
        .or_else(|| {
            any.downcast_ref::<mere_document_lanes::SmolwebDocumentSession>()
                .map(|s| s.document().source_document())
        })
        .ok_or("This reader does not expose an observed document")?;
    if doc.address != edition.resource {
        return Err("Reader changed".into());
    }
    document_readers::native("turnstone", &doc)
}

pub(crate) fn observe(
    mut edition: Edition,
    live_address: &str,
    dom: &ScriptedDom,
    fragments: Option<Fragments>,
) -> Result<Reading, String> {
    if live_address != edition.resource {
        return Err("This page navigated. Refresh before expanding its parts.".into());
    }
    // A repaint, viewport change or a value typed into a form must not
    // invalidate a passage. A tree mutation or replaced session must.
    edition
        .revision
        .push_str(&format!(":{}", dom.page_changes()));
    let mut reading = document_readers::observed(
        edition,
        dom,
        fragments.as_ref().unwrap_or(&Fragments::new()),
    )?;
    if fragments.is_none() {
        reading
            .limitations
            .push("Current layout unavailable; showing the observed tree without boxes".into());
    }
    Ok(reading)
}

pub(crate) fn boxes(frame: AuthoringGeometry<'_, ScriptedDom>) -> Fragments {
    let mut fragments = HashMap::new();
    let mut stack = vec![frame.dom.document()];
    while let Some(node) = stack.pop() {
        if frame.dom.element_name(node).is_some() {
            let regions: Vec<_> = frame
                .box_quads(node)
                .into_iter()
                .filter_map(|q| bounds(q.border.or(q.content)?, frame.scroll))
                .collect();
            if !regions.is_empty() {
                fragments.insert(node, regions);
            }
        }
        stack.extend(frame.dom.dom_children(node));
    }
    fragments
}

/// Keep the outward-rounded bounds of each separate fragment, even for
/// transformed boxes. Convert viewport CSS pixels to document coordinates.
pub(crate) fn bounds(quad: AuthoringQuad, scroll: (f32, f32)) -> Option<Selector> {
    let mut left = f64::INFINITY;
    let mut top = f64::INFINITY;
    let mut right = f64::NEG_INFINITY;
    let mut bottom = f64::NEG_INFINITY;
    for [x, y] in quad {
        let x = f64::from(x) + f64::from(scroll.0);
        let y = f64::from(y) + f64::from(scroll.1);
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    if right <= left || bottom <= top {
        return None;
    }
    let selector = Selector::Region {
        space: "document-css-px".into(),
        x: left.floor() as i64,
        y: top.floor() as i64,
        width: (right.ceil() - left.floor()) as u64,
        height: (bottom.ceil() - top.floor()) as u64,
    };
    selector.valid().then_some(selector)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::Target;

    #[test]
    fn reflow_preserves_a_passage_but_mutation_replacement_and_navigation_do_not() {
        let address = "https://example.org/article";
        let mut dom = ScriptedDom::from_serialized_document(
            r#"<p id="p">Received</p><script>unrequested()</script><input value="hidden">"#,
        );
        dom.set_observing(true);
        let id = dom.element_by_id(dom.document(), "p").unwrap();
        dom.set_text_content(id, "Observed");
        let mut edition = Edition::new("turnstone", address, "session:1", "genet.observed/1");
        edition.generation = Some(1);
        let observed = observe(edition.clone(), address, &dom, None).unwrap();
        assert_eq!(observed.edition.representation, "observed");
        let passage = observed
            .parts
            .iter()
            .find(|p| p.text.as_deref() == Some("Observed"))
            .unwrap();
        let target = Target::part(&observed.edition, &passage.id);
        let region = bounds(
            [[2.5, 1.0], [4.5, 1.0], [4.5, 3.0], [2.5, 3.0]],
            (12.0, 5.0),
        )
        .unwrap();
        assert!(matches!(
            region,
            Selector::Region {
                x: 14,
                y: 6,
                width: 3,
                height: 2,
                ..
            }
        ));
        let fragments = HashMap::from([(id, vec![region])]);
        let reflow = observe(edition.clone(), address, &dom, Some(fragments)).unwrap();
        assert!(reflow.contains(&target));
        assert!(reflow.parts.iter().any(|p| {
            p.kind == "dom.p"
                && p.selectors
                    .iter()
                    .any(|s| matches!(s, Selector::Region { .. }))
        }));
        assert!(
            !reflow
                .parts
                .iter()
                .any(|p| matches!(p.text.as_deref(), Some("hidden" | "unrequested()")))
        );
        let mut replaced = edition.clone();
        replaced.generation = Some(2);
        assert!(
            !observe(replaced, address, &dom, None)
                .unwrap()
                .contains(&target)
        );
        assert!(observe(edition.clone(), "https://other.example/", &dom, None).is_err());
        dom.set_text_content(id, "Changed");
        assert!(
            !observe(edition, address, &dom, None)
                .unwrap()
                .contains(&target)
        );
    }
}
