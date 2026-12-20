use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, RwLock};

use layout_dom_api::{LayoutDom, LocalName, Namespace, NodeKind};
use cartography::canvas::{InlineFaces, inline_face_style, inline_face_url};
use pelt_core::native::{LiveryHostLayer, LiveryHostLayerFn};

pub struct Mentions {
    pub addresses: HashSet<String>,
    pub faces: Arc<InlineFaces>,
    pub scale: f32,
}

pub fn host_layer(mentions: Arc<RwLock<Mentions>>) -> LiveryHostLayerFn {
    Arc::new(move |dom, base| {
        let mentions = mentions.read().unwrap_or_else(|poison| poison.into_inner());
        layer(dom, base, &mentions)
    })
}

pub fn layer<D: LayoutDom>(dom: &D, base: Option<&str>, mentions: &Mentions) -> LiveryHostLayer {
    let base = base.and_then(|base| url::Url::parse(base).ok());
    let href = LocalName::from("href");
    let mut faced: BTreeMap<String, String> = BTreeMap::new();
    let mut stack = vec![dom.document()];
    while let Some(node) = stack.pop() {
        stack.extend(dom.dom_children(node));
        if dom.kind(node) != NodeKind::Element
            || dom.element_name(node).is_none_or(|name| &*name.local != "a")
        {
            continue;
        }
        let Some(raw) = dom.attribute(node, &Namespace::default(), &href) else {
            continue;
        };
        let resolved = match &base {
            Some(base) => base.join(raw).ok().map(String::from),
            None => url::Url::parse(raw).ok().map(String::from),
        };
        if let Some(address) = resolved.filter(|a| mentions.addresses.contains(a)) {
            faced.insert(raw.to_owned(), address);
        }
    }
    let mut out = LiveryHostLayer::default();
    let size = inline_face_style(mentions.scale);
    for (raw, address) in faced {
        let face = inline_face_url(&address);
        out.css.push(format!(
            "a[href=\"{}\"]::before {{ content: url(\"{face}\") !important; {size}; }}",
            css_string(&raw)
        ));
        if let Some(image) = mentions.faces.resolve_image(&face, mentions.scale) {
            out.vectors.push((face, image));
        }
    }
    out
}

fn css_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            },
            '\n' | '\r' | '\u{c}' => out.push_str(&format!("\\{:x} ", ch as u32)),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use cartography::canvas::{DerivedFacePalette, TextFacePalette};

    use super::*;

    fn mentions(addresses: &[&str]) -> Mentions {
        Mentions {
            addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
            faces: Arc::new(InlineFaces::new(TextFacePalette::new(
                DerivedFacePalette::default(),
                &[],
            ))),
            scale: 2.0,
        }
    }

    #[test]
    fn only_links_naming_a_node_get_a_face() {
        let dom = genet_scripted_dom::ScriptedDom::from_serialized_document(
            "<p><a href=\"notes\">Notes</a> <a href=\"https://elsewhere.test/\">x</a> \
             <a href=\"notes\">again</a> <a>no href</a></p>",
        );
        let layer = layer(
            &dom,
            Some("https://site.test/dir/page"),
            &mentions(&["https://site.test/dir/notes"]),
        );
        assert_eq!(layer.css.len(), 1, "one rule per distinct href: {:?}", layer.css);
        let face = inline_face_url("https://site.test/dir/notes");
        assert!(layer.css[0].starts_with("a[href=\"notes\"]::before"));
        assert!(layer.css[0].contains(&format!("url(\"{face}\")")));
        assert!(layer.css[0].contains("0.5px"), "sized for scale 2: {}", layer.css[0]);
        assert_eq!(layer.vectors.len(), 1);
        assert_eq!(layer.vectors[0].0, face);
    }

    #[test]
    fn an_href_cannot_escape_its_selector() {
        assert_eq!(css_string(r#"a"] b\"#), r#"a\"] b\\"#);
        assert_eq!(css_string("a\nb"), "a\\a b");
    }
}
