use std::collections::BTreeMap;

use super::*;
use cambium::{
    FocusEvent, FocusPhase, HoverEvent, HoverPhase, button, detail_panel, el, on_focus, on_hover,
};
use graphshell::link_inspection::{LinkTarget, ObservedLinkInspection};
use graphshell::page_links::{KeptOccurrence, KeptPageLinks, load};

mod statements;

const LISTED: usize = 200;

type Held = Result<Option<KeptPageLinks>, String>;
type Loaded = (u64, BTreeMap<String, Held>);

pub(super) struct PageLinks {
    store: IndexedDbBackend,
    wanted: Vec<String>,
    revision: u64,
    started: Option<(u64, Vec<String>)>,
    held: BTreeMap<String, Held>,
    completed: Rc<RefCell<Option<Loaded>>>,
    open: Option<(String, usize)>,
    pointed: Option<(String, usize)>,
}

impl PageLinks {
    pub(super) fn new(store: IndexedDbBackend) -> Self {
        Self {
            store,
            wanted: Vec::new(),
            revision: 0,
            started: None,
            held: BTreeMap::new(),
            completed: Rc::new(RefCell::new(None)),
            open: None,
            pointed: None,
        }
    }

    pub(super) fn ready(&self) -> bool {
        self.completed.borrow().is_some()
    }

    pub(super) fn changed(&mut self) {
        self.revision += 1;
    }

    pub(super) fn collect(&mut self) -> bool {
        let Some((revision, held)) = self.completed.borrow_mut().take() else {
            return false;
        };
        let current = self
            .started
            .as_ref()
            .is_some_and(|(started, _)| *started == revision);
        if current && revision == self.revision {
            self.held = held;
        }
        true
    }

    fn needs(&self, wanted: &[String]) -> bool {
        self.started
            .as_ref()
            .is_none_or(|(revision, started)| *revision != self.revision || started != wanted)
    }
}

impl SavedProduct {
    pub(in crate::web_tree) fn page_links_need(&self, wanted: &[String]) -> bool {
        self.app.is_some() && !self.selection_locked() && self.page_links.needs(wanted)
    }

    pub(in crate::web_tree) fn read_page_links(&mut self, wanted: Vec<String>) {
        if !self.page_links_need(&wanted) {
            return;
        }
        let pane = &mut self.page_links;
        if pane.wanted != wanted {
            pane.revision += 1;
            pane.open = None;
            pane.pointed = None;
            pane.held.retain(|address, _| wanted.contains(address));
        }
        pane.wanted.clone_from(&wanted);
        pane.started = Some((pane.revision, wanted.clone()));
        if wanted.is_empty() {
            pane.held.clear();
            return;
        }
        let (store, completed, revision) =
            (pane.store.clone(), pane.completed.clone(), pane.revision);
        self.spawn_storage_task(async move {
            let mut held = BTreeMap::new();
            for address in wanted {
                let record = load(&store, &address)
                    .await
                    .map_err(|error| error.to_string());
                held.insert(address, record);
            }
            *completed.borrow_mut() = Some((revision, held));
        });
    }

    fn page_record(&self, address: &str) -> Option<&Held> {
        self.page_links.held.get(address)
    }
}

fn address_of(page: &TreePage, member: Uuid) -> Option<String> {
    let graph = page.product.as_ref()?.source_graph().ok()?;
    Some(graph.get_node_by_id(member)?.1.url().to_owned())
}

pub(in crate::web_tree) fn wanted(page: &TreePage) -> Vec<String> {
    let mut members = Vec::new();
    if page.tools_open() {
        members.extend(super::super::source_binding::member(page));
        if let Some(link) = page.inspected_link {
            members.extend([link.first, link.second]);
        }
    }
    let mut addresses: Vec<_> = members
        .into_iter()
        .filter_map(|member| address_of(page, member))
        .collect();
    addresses.sort();
    addresses.dedup();
    addresses
}

fn passage(occurrence: &KeptOccurrence) -> String {
    match &occurrence.context {
        Some(context) => {
            let shortened: String = context.exact.chars().take(160).collect();
            format!("{}[{shortened}]{}", context.prefix, context.suffix)
        },
        None if occurrence.text.trim().is_empty() => "[link without text]".into(),
        None => format!("[{}]", occurrence.text),
    }
}

fn point(page: &mut TreePage, key: &(String, usize)) {
    if let Some(product) = &mut page.product {
        product.page_links.pointed = Some(key.clone());
    }
}

fn pointed(product: &SavedProduct, record: &KeptPageLinks) -> Child {
    let found = product
        .page_links
        .pointed
        .as_ref()
        .filter(|(address, _)| *address == record.url)
        .and_then(|(_, order)| {
            record
                .occurrences
                .iter()
                .find(|occurrence| occurrence.order == *order)
        });
    let text = match found {
        Some(occurrence) => format!(
            "Link {} on {}, seen {} · {} · {}",
            occurrence.order + 1,
            record.url,
            captured_at(record.captured_at_ms),
            passage(occurrence),
            destination(occurrence),
        ),
        None => "Point at a link, or move to it with Tab, to see where it was seen.".into(),
    };
    Box::new(
        el("p", text)
            .attr("class", "page-link-pointed")
            .attr("style", "min-height:6em")
            .attr("aria-live", "polite"),
    )
}

fn destination(occurrence: &KeptOccurrence) -> String {
    occurrence
        .target
        .clone()
        .unwrap_or_else(|| occurrence.href.clone())
}

fn row(product: &SavedProduct, record: &KeptPageLinks, occurrence: &KeptOccurrence) -> Child {
    let key = (record.url.clone(), occurrence.order);
    let open = product.page_links.open.as_ref() == Some(&key);
    let destination = destination(occurrence);
    let (hovered, focused) = (key.clone(), key.clone());
    let mut children: Vec<Child> = vec![
        Box::new(on_focus(
            on_hover(
                button(passage(occurrence), move |page: &mut TreePage, _| {
                    if let Some(product) = &mut page.product {
                        let pane = &mut product.page_links;
                        pane.open = (pane.open.as_ref() != Some(&key)).then(|| key.clone());
                    }
                })
                .attr("aria-expanded", if open { "true" } else { "false" })
                .attr("title", destination.clone())
                .attr("data-page-link", occurrence.order.to_string()),
                move |page: &mut TreePage, event: HoverEvent| {
                    if event.phase == HoverPhase::Enter {
                        point(page, &hovered);
                    }
                },
            ),
            move |page: &mut TreePage, event: FocusEvent| {
                if event.phase == FocusPhase::Gained {
                    point(page, &focused);
                }
            },
        )),
        Box::new(el("div", destination.clone()).attr("class", "page-link-target")),
    ];
    if open {
        let inspection = ObservedLinkInspection {
            target: LinkTarget::new(Uuid::nil(), Uuid::nil()),
            observations: vec![record.observation(occurrence)],
            total: 1,
        };
        children.push(Box::new(detail_panel(&inspection.details())));
        if let Some(target) = occurrence.target.clone() {
            children.push(Box::new(button(
                "Copy this link",
                move |page: &mut TreePage, _| {
                    if let Some(product) = &mut page.product {
                        product.copy_address(&target);
                    }
                },
            )));
        }
    }
    Box::new(el("li", children))
}

fn list(
    product: &SavedProduct,
    record: &KeptPageLinks,
    occurrences: Vec<&KeptOccurrence>,
    label: String,
) -> Vec<Child> {
    let total = occurrences.len();
    let rows: Vec<Child> = occurrences
        .into_iter()
        .take(LISTED)
        .map(|occurrence| row(product, record, occurrence))
        .collect();
    let mut children: Vec<Child> = vec![
        pointed(product, record),
        Box::new(el("ol", rows).attr("aria-label", label)),
    ];
    if total > LISTED {
        children.push(Box::new(el(
            "p",
            format!(
                "{} more links are kept but not listed here.",
                total - LISTED
            ),
        )));
    }
    children
}

pub(in crate::web_tree) fn access_section(page: &TreePage, member: Uuid) -> Child {
    let Some((product, address)) = page.product.as_ref().zip(address_of(page, member)) else {
        return Box::new(el("div", ()));
    };
    let mut children: Vec<Child> = vec![Box::new(el("h3", "Links seen on this page"))];
    match product.page_record(&address) {
        None => children.push(Box::new(status_note("", "Reading kept pages…"))),
        Some(Err(error)) => children.push(Box::new(status_note(
            "",
            format!("The kept page could not be read · {error}"),
        ))),
        Some(Ok(None)) => children.push(Box::new(el("p", "This page's links have not been kept."))),
        Some(Ok(Some(record))) => {
            children.push(Box::new(el(
                "p",
                format!(
                    "{} links to {} addresses, as shown in this browser at {}. The live page may differ.",
                    record.total_occurrences,
                    record.total_targets,
                    captured_at(record.captured_at_ms),
                ),
            )));
            children.extend(list(
                product,
                record,
                record.occurrences.iter().collect(),
                "Links seen on this page".into(),
            ));
            children.extend(statements::section(record));
            let limits: Vec<_> = record
                .limits()
                .into_iter()
                .map(|limit| el("li", limit))
                .collect();
            if !limits.is_empty() {
                children.push(Box::new(el("h4", "What this capture leaves out")));
                children.push(Box::new(
                    el("ul", limits).attr("aria-label", "What this capture leaves out"),
                ));
            }
        },
    }
    Box::new(el("div", children).attr("class", "page-links"))
}

pub(in crate::web_tree) fn pair_section(page: &TreePage, target: LinkTarget) -> Child {
    let ends = address_of(page, target.first).zip(address_of(page, target.second));
    let Some((product, (first, second))) = page.product.as_ref().zip(ends) else {
        return Box::new(el("div", ()));
    };
    let mut children: Vec<Child> = Vec::new();
    for (from, to) in [(&first, &second), (&second, &first)] {
        let Some(Ok(Some(record))) = product.page_record(from) else {
            continue;
        };
        let found: Vec<_> = record.to_address(to).collect();
        if found.is_empty() {
            continue;
        }
        children.push(Box::new(el(
            "p",
            format!("Seen on {from}, linking to {to}"),
        )));
        children.extend(list(product, record, found, format!("Seen on {from}")));
    }
    if children.is_empty() {
        return Box::new(el("div", ()));
    }
    children.insert(0, Box::new(el("h3", "Where this link was seen")));
    Box::new(el("div", children).attr("class", "page-links"))
}

fn captured_at(at_ms: u64) -> String {
    js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at_ms as f64))
        .to_locale_string("default", &js_sys::Object::new())
        .into()
}

pub(in crate::web_tree) fn fields(page: &TreePage, snapshot: ProbeSnapshot) -> ProbeSnapshot {
    let Some(product) = &page.product else {
        return snapshot;
    };
    let pane = &product.page_links;
    let records: Vec<_> = pane
        .held
        .values()
        .filter_map(|held| held.as_ref().ok()?.as_ref())
        .collect();
    let joined = |values: Vec<String>| values.join("|");
    snapshot
        .with_field("page-links-wanted", joined(pane.wanted.clone()))
        .with_field(
            "page-links-held",
            joined(records.iter().map(|record| record.url.clone()).collect()),
        )
        .with_field(
            "page-links-occurrences",
            records
                .iter()
                .map(|record| record.occurrences.len())
                .sum::<usize>()
                .to_string(),
        )
        .with_field(
            "page-links-statements",
            records
                .iter()
                .filter_map(|record| record.statements.as_ref())
                .map(|read| read.kept.len())
                .sum::<usize>()
                .to_string(),
        )
        .with_field(
            "page-links-error",
            pane.held
                .values()
                .find_map(|held| held.as_ref().err().cloned())
                .unwrap_or_default(),
        )
        .with_field(
            "page-links-pointed",
            pane.pointed
                .as_ref()
                .map(|(address, order)| format!("{address} {order}"))
                .unwrap_or_default(),
        )
        .with_field(
            "page-links-open",
            pane.open
                .as_ref()
                .map(|(address, order)| format!("{address} {order}"))
                .unwrap_or_default(),
        )
}
