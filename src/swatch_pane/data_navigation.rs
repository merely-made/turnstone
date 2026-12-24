use std::sync::Arc;

use cambium::DetailSection;
use mere::{ContextCache, acquire::page_claims};
use url::Url;

use super::{SwatchState, SwatchView, validation};

/// The script that an address opens: the one its fragment names, or the first.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    First,
    Named(String),
}

impl Selection {
    fn of(fragment: Option<&str>) -> Self {
        fragment.map_or(Self::First, |id| {
            Self::Named(crate::download::percent_decode(id))
        })
    }

    fn matches(&self, index: usize, id: Option<&str>) -> bool {
        match self {
            Self::First => index == 0,
            Self::Named(name) => id == Some(name.as_str()),
        }
    }
}

struct Script {
    id: Option<String>,
    order: u64,
    text: Option<String>,
}

pub(super) struct Document {
    base: Url,
    scripts: Vec<Script>,
}

impl Document {
    pub(super) fn new(base: Url, blocks: Vec<gather::EmbeddedJsonLdBlock>) -> Arc<Self> {
        let scripts = blocks
            .into_iter()
            .map(|block| Script {
                id: block.element_id,
                order: block.document_order,
                text: (block.dom_text.len() <= page_claims::MAX_JSON_LD_BLOCK_BYTES)
                    .then_some(block.dom_text),
            })
            .collect();
        Arc::new(Self { base, scripts })
    }

    fn open(&self, selection: &Selection) -> Result<DetailSection, String> {
        let (_, script) = self
            .scripts
            .iter()
            .enumerate()
            .find(|(index, script)| selection.matches(*index, script.id.as_deref()))
            .ok_or("This page has no matching JSON-LD script.")?;
        let text = script
            .text
            .as_deref()
            .ok_or("This JSON-LD script exceeds the size limit.")?;
        let claims = page_claims::interpret(
            &ContextCache::full(),
            self.base.as_str(),
            [(script.order, text)],
        );
        if let Some(issue) = claims.diagnostics.first() {
            return Err(format!(
                "Could not read the selected script: {}",
                issue.message
            ));
        }
        validation::claim_preview(&claims)
            .ok_or_else(|| "The selected script contains no claims.".into())
    }
}

#[derive(Default)]
pub(super) struct Navigation {
    target: Option<(Arc<Document>, Selection)>,
    opened: Option<Result<DetailSection, String>>,
}

impl Navigation {
    pub(super) fn sync(&mut self, document: Option<&Arc<Document>>, address: Option<&str>) {
        let Some(document) = document else {
            *self = Self::default();
            return;
        };
        let address = address.and_then(|address| Url::parse(address).ok());
        let fragment = address
            .as_ref()
            .and_then(Url::fragment)
            .filter(|id| !id.is_empty());
        if fragment.is_none() && document.scripts.is_empty() {
            *self = Self::default();
            return;
        }
        let selection = Selection::of(fragment);
        if self.target.as_ref().is_some_and(|(current, selected)| {
            Arc::ptr_eq(current, document) && *selected == selection
        }) {
            return;
        }
        self.opened = None;
        self.target = Some((document.clone(), selection));
    }

    pub(super) fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    fn toggle(&mut self) {
        if self.opened.take().is_none()
            && let Some((document, selection)) = &self.target
        {
            self.opened = Some(document.open(selection));
        }
    }

    pub(super) fn controls(&self) -> Vec<SwatchView> {
        let Some((document, selection)) = &self.target else {
            return Vec::new();
        };
        let label = match (&self.opened, selection) {
            (Some(_), _) => "Back to whole document".into(),
            (_, Selection::Named(id)) => format!("Open #{id} as data"),
            _ => "Open first JSON-LD script as data".to_owned(),
        };
        let source = Arc::downgrade(document);
        let requested = selection.clone();
        let control = cambium::el::<_, SwatchState, ()>("button", label)
            .attr("type", "button")
            .attr("class", "shell-control");
        let button = cambium::on_click(
            control,
            move |state: &mut SwatchState, _: cambium::PointerClick| {
                if let Some(selection) = &mut state.neighborhood {
                    let data = &mut selection.validation.data;
                    if data.target.as_ref().is_some_and(|(current, target)| {
                        source.as_ptr() == Arc::as_ptr(current) && *target == requested
                    }) {
                        data.toggle();
                    }
                }
            },
        );
        let mut rows: Vec<SwatchView> = vec![Box::new(button)];
        match &self.opened {
            Some(Ok(section)) => rows.push(Box::new(cambium::detail_panel(std::slice::from_ref(
                section,
            )))),
            Some(Err(message)) => rows.push(validation::note(message.clone())),
            None => {},
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use genet_static_dom::StaticDocument;

    #[test]
    fn data_navigation_targets_a_script_and_never_changes_whole_document_checks() {
        let html = r#"<script type="application/ld+json" id="bad">{</script>
        <script type="application/ld+json" id="a b">{"@id":"https://example.org/a","https://example.org/p":"kept"}</script>"#;
        let dom = StaticDocument::parse(html);
        let base = Url::parse("https://example.org/").unwrap();
        let document = Document::new(base.clone(), gather::extract_json_ld_blocks(&dom));
        let mut navigation = Navigation::default();
        navigation.sync(Some(&document), Some("https://example.org/#a%20b"));
        assert!(!navigation.is_open());
        navigation.toggle();
        assert!(matches!(navigation.opened, Some(Ok(_))));
        for address in [
            "https://example.org/#absent",
            "https://example.org/#bad",
            "https://example.org/",
        ] {
            navigation.sync(Some(&document), Some(address));
            assert!(!navigation.is_open());
            navigation.toggle();
            assert!(matches!(navigation.opened, Some(Err(_))));
        }
        navigation.sync(None, None);
        assert!(!navigation.is_open());
        let whole = crate::swatch_pane::read_statements(&dom, &base, &Default::default());
        assert_eq!((whole.blocks.len(), whole.diagnostics.len()), (1, 1));
    }
}
