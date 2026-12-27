use super::*;
use layout_dom_api::LayoutDom;
use std::collections::HashMap;

/// Layout is evidence about this observation, not a replacement for DOM identity.
/// A visible part may occupy multiple fragments, or none.
pub fn observed<D: LayoutDom>(
    mut edition: Edition,
    tree: &D,
    fragments: &HashMap<D::NodeId, Vec<Selector>>,
) -> Result<Reading, String> {
    edition.representation = "observed".into();
    let mut r = Reading::new(edition);
    build(&mut r, tree, Some(fragments));
    r.validate()?;
    Ok(r)
}
pub(super) fn dom<D: LayoutDom>(r: &mut Reading, tree: &D) {
    build(r, tree, None);
}
fn build<D: LayoutDom>(
    r: &mut Reading,
    tree: &D,
    fragments: Option<&HashMap<D::NodeId, Vec<Selector>>>,
) {
    let mut stack = vec![(tree.document(), None::<String>, 0usize)];
    let mut ids = HashMap::new();
    let mut links = Vec::new();
    while let Some((id, parent, child_index)) = stack.pop() {
        let tag = tree.element_name(id).map(|n| n.local.to_string());
        let key = format!("dom:{}", r.parts.len());
        use layout_dom_api::NodeKind;
        let kind = tree.kind(id);
        // LayoutDom exposes character data on more than passage nodes. Keep
        // comments and processing instructions out of quoted document text.
        let mut p = if !matches!(
            kind,
            NodeKind::Element | NodeKind::Text | NodeKind::CdataSection
        ) {
            match kind {
                NodeKind::Document => Part::new(&key, "dom.document", "Document").role("document"),
                NodeKind::Doctype => Part::new(&key, "dom.doctype", "<!DOCTYPE>"),
                NodeKind::Comment => Part::new(&key, "dom.comment", "Comment"),
                NodeKind::ProcessingInstruction => {
                    Part::new(&key, "dom.processing-instruction", "Processing instruction")
                },
                NodeKind::DocumentFragment => Part::new(&key, "dom.fragment", "Fragment"),
                NodeKind::ShadowRoot => Part::new(&key, "dom.shadow-root", "Shadow root"),
                _ => Part::new(&key, "dom.other", "DOM node"),
            }
        } else if let Some(value) = tree.text(id) {
            if value.trim().is_empty() {
                continue;
            }
            text(&key, "dom.text", value).role("passage")
        } else {
            let name = tag.as_deref().unwrap_or("element");
            let mut p = Part::new(&key, format!("dom.{name}"), format!("<{name}>"));
            let role = match name {
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
                "p" | "blockquote" | "pre" => "passage",
                "figure" => "figure",
                "figcaption" | "caption" => "caption",
                "table" => "table",
                "tr" => "row",
                "td" | "th" => "cell",
                "a" | "link" => "reference",
                "audio" | "video" | "img" | "image" => "media",
                "li" | "item" | "entry" => "entry",
                "svg" => "diagram",
                "g" => "layer",
                "path" | "rect" | "circle" => "object",
                _ => "",
            };
            if !role.is_empty() {
                p = p.role(role)
            }
            p
        };
        // Record one ordinal per edge, not a complete path on every node.
        // Whitespace and excluded nodes still count in a native DOM range.
        if parent.is_some() {
            p.selectors.push(Selector::Native {
                scheme: "dom-child/1".into(),
                value: child_index.to_string(),
            });
        }
        if let Some(boxes) = fragments.and_then(|x| x.get(&id)) {
            p.selectors.extend(boxes.iter().cloned());
        }
        p.selectors.push(Selector::Native {
            scheme: "dom-preorder/1".into(),
            value: key.clone(),
        });
        if tag.is_some() {
            for attr in tree.attributes(id) {
                let name = attr.name.local.as_ref();
                if name == "id" && !attr.value.is_empty() {
                    p.native_id = Some(format!("dom-id:{}", attr.value));
                    ids.entry(attr.value.to_owned())
                        .and_modify(|id| *id = None)
                        .or_insert(Some(key.clone()));
                    p.label.push_str(&format!(
                        " #{}",
                        attr.value.chars().take(60).collect::<String>()
                    ));
                }
                if name == "href" && matches!(tag.as_deref(), Some("a" | "area" | "link")) {
                    p.actions.insert("open link".into());
                }
                if matches!(name, "href" | "src" | "data" | "poster" | "cite") {
                    if let Some(fragment) = attr.value.strip_prefix('#') {
                        links.push((
                            key.clone(),
                            fragment.to_string(),
                            tag.as_deref() == Some("use"),
                        ));
                    }
                    p.selectors.push(Selector::Native {
                        scheme: format!("dom.{name}"),
                        value: attr.value.to_string(),
                    });
                }
            }
        }
        p.selectors.retain(Selector::valid);
        r.push(parent.as_deref(), p);
        if let Some(name) = tag.as_deref() {
            if matches!(
                name,
                "script" | "style" | "textarea" | "input" | "select" | "iframe"
            ) {
                r.limitations
                    .push(format!("{key}: {name} internals omitted"));
                continue;
            }
            for (n, a) in tree.attributes(id).enumerate() {
                let name: &str = a.name.local.as_ref();
                if name.starts_with("on")
                    || matches!(name, "value" | "nonce" | "srcdoc" | "password")
                {
                    continue;
                }
                let mut child = text(format!("{key}@{n}"), "dom.attribute", a.value);
                child.label = format!("@{name} = {}", child.label);
                r.push(Some(&key), child);
            }
        }
        let start = stack.len();
        stack.extend(
            tree.dom_children(id)
                .enumerate()
                .map(|(i, child)| (child, Some(key.clone()), i)),
        );
        stack[start..].reverse();
    }
    unique_identities(r);
    for (from, frag, include) in links {
        if let Some(Some(to)) = ids.get(&frag) {
            r.connect(&from, to, if include { "includes" } else { "reference" })
        }
    }
    if let Some(article) = fleece::extract_article(tree) {
        let mut stack = article
            .blocks
            .iter()
            .rev()
            .map(|b| (None::<String>, b))
            .collect::<Vec<_>>();
        while let Some((parent, b)) = stack.pop() {
            let (kind, role) = match &b.block {
                fleece::Block::Heading { .. } => ("heading", "heading"),
                fleece::Block::Paragraph { .. } => ("paragraph", "passage"),
                fleece::Block::Quote { .. } => ("quote", "passage"),
                fleece::Block::List { .. } => ("list", "list"),
                fleece::Block::Table { .. } => ("table", "table"),
                fleece::Block::Figure { .. } => ("figure", "figure"),
                fleece::Block::Code { .. } => ("code", "code"),
                fleece::Block::Rule => ("rule", "separator"),
            };
            let key = format!("fleece:{}", r.parts.len());
            let mut p = text(
                &key,
                &format!("fleece.{kind}"),
                b.anchor.as_ref().map_or("", |a| &a.quote.exact),
            )
            .role(role);
            if let Some(a) = &b.anchor {
                p.selectors.push(Selector::Native {
                    scheme: "fleece-canonical/1".into(),
                    value: format!("{}:{}", a.position.start, a.position.end),
                });
            }
            r.push(parent.as_deref(), p);
            match &b.block {
                fleece::Block::Quote { blocks } => {
                    stack.extend(blocks.iter().rev().map(|b| (Some(key.clone()), b)))
                },
                fleece::Block::List { items, .. } => {
                    stack.extend(items.iter().flatten().rev().map(|b| (Some(key.clone()), b)))
                },
                _ => {},
            }
        }
    }
}
