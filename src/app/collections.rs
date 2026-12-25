use std::collections::BTreeMap;

use cartography::canvas::Canvas;
use incipit::collections::{self, Collection};
use kernel::graph::{Graph, NodeKey};
use serde_json::{Value, json};
use uuid::Uuid;

use super::*;
use crate::session_persistence::SessionPersistence;
use crate::shell::routing::ENGINE_GRAPHSHELL_INTERNAL;
use crate::ui::{OmnibarMode, OmnibarState};

const ADD: &str = "Add to collection…";
const REMOVE: &str = "Remove from collection…";
const RENAME: &str = "Rename collection…";
pub(crate) const NEW: &str = "New empty collection…";
pub(super) const KEPT_LINKS: &str = "graphshell.collection-links";

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Ask(Question),
    Create { name: String, pages: Vec<Uuid> },
    Add { collection: Uuid, pages: Vec<Uuid> },
    Remove { collection: Uuid, pages: Vec<Uuid> },
    Rename { collection: Uuid, name: String },
    Select { collection: Uuid },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Name,
    Add(Vec<Uuid>),
    Remove(Vec<Uuid>),
    Rename(Uuid),
}

impl Question {
    fn page(&self) -> Option<Uuid> {
        match self {
            Self::Name => None,
            Self::Add(pages) | Self::Remove(pages) => pages.first().copied(),
            Self::Rename(collection) => Some(*collection),
        }
    }
}

impl App {
    pub(super) fn collection_rows(&self) -> Vec<(String, Action)> {
        let row =
            |label: &str, question| (label.to_owned(), Action::Collection(Command::Ask(question)));
        let Some((graph, pages)) = self.pages_in_hand() else {
            return Vec::new();
        };
        let Some(runtime) = self.graph_runtimes.get(graph) else {
            return Vec::new();
        };
        let listed = runtime.subgraphs.collections(runtime.canvas.graph());
        let mut rows = vec![row(ADD, Question::Add(pages.clone()))];
        if !listed.is_empty() {
            rows.push(row(REMOVE, Question::Remove(pages.clone())));
        }
        if let [page] = pages[..]
            && let Some(collection) = listed.iter().find(|collection| collection.id == page)
        {
            rows.push(row(RENAME, Question::Rename(page)));
            if collection.members > 0 {
                rows.push((
                    format!("Select the pages in “{}”", collection.name),
                    Action::Collection(Command::Select { collection: page }),
                ));
            }
        }
        rows
    }

    pub(super) fn collection_command(&mut self, command: Command) -> Vec<Effect> {
        match command {
            Command::Ask(question) => self.ask_about_collections(question),
            Command::Select { collection } => self.select_collection(collection),
            Command::Create { name, pages } => {
                let id = Uuid::new_v4();
                let effects = self.edit_collection(pages.first().copied(), "created", |graph| {
                    let collection = collections::create(graph, id, &name)?;
                    Some((collection, add_all(graph, collection, &pages)))
                });
                if pages.is_empty()
                    && let Some(map) = self.map_of(id)
                {
                    self.with_graph_pane(map, |canvas| canvas.set_selected_members(&[id]));
                }
                effects
            },
            Command::Add { collection, pages } => {
                self.edit_collection(Some(collection), "added", |graph| {
                    let collection = graph.get_node_key_by_id(collection)?;
                    let added = add_all(graph, collection, &pages);
                    (added > 0).then_some((collection, added))
                })
            },
            Command::Remove { collection, pages } => {
                self.edit_collection(Some(collection), "removed", |graph| {
                    let collection = graph.get_node_key_by_id(collection)?;
                    let mut removed = 0;
                    for page in keys_of(graph, &pages) {
                        let allow = Canvas::default_withdraw_policy;
                        let gone = collections::remove(graph, collection, page, allow).withdrawn;
                        removed += usize::from(gone > 0);
                    }
                    (removed > 0).then_some((collection, removed))
                })
            },
            Command::Rename { collection, name } => {
                self.edit_collection(Some(collection), "renamed", |graph| {
                    let collection = graph.get_node_key_by_id(collection)?;
                    collections::rename(graph, collection, &name).then_some((collection, 0))
                })
            },
        }
    }

    pub(super) fn recompute_collection_rows(&mut self, row_limit: usize) {
        let OmnibarMode::Collections { question, .. } = &self.omnibar.mode else {
            return;
        };
        let typed = collections::clean_name(self.omnibar.text());
        let (caption, rows) = self
            .collection_answers(question, typed.as_deref())
            .unwrap_or_else(|| ("These pages are not on this map".to_owned(), Vec::new()));
        let hint = match question {
            Question::Name => "type a name",
            Question::Add(_) => "type a name for a new collection",
            Question::Remove(_) => "no collection holds them",
            Question::Rename(_) => "type another name",
        };
        let mut suggestions = vec![Suggestion::Prompt(caption)];
        if rows.is_empty() {
            suggestions.push(Suggestion::Hint(hint));
        }
        suggestions.extend(rows.into_iter().map(|(label, command)| Suggestion::Act {
            label,
            action: Action::Collection(command),
        }));
        suggestions.truncate(row_limit.max(2));
        self.omnibar.selected = suggestions
            .iter()
            .position(|row| matches!(row, Suggestion::Act { .. }))
            .unwrap_or(0);
        self.omnibar.suggestions = suggestions;
    }

    pub(super) fn restore_collection_links(&mut self, page: Uuid, kept: &Value) {
        let Some(canvas) = self
            .graph_runtimes
            .graph_containing_member(page)
            .and_then(|graph| self.graph_runtimes.canvas_mut(graph))
        else {
            return;
        };
        canvas.ingest_graph(|graph| {
            let Some(page) = graph.get_node_key_by_id(page) else {
                return false;
            };
            let kept = |side: &str| -> Vec<Uuid> {
                let ids = kept[side].as_array().into_iter().flatten();
                ids.filter_map(|id| id.as_str()?.parse().ok()).collect()
            };
            let (members, holders) = (kept("members"), kept("holders"));
            let mut restored = add_all(graph, page, &members);
            for holder in keys_of(graph, &holders) {
                restored += usize::from(collections::add(graph, holder, page));
            }
            restored > 0
        });
    }

    fn pages_in_hand(&self) -> Option<(GraphId, Vec<Uuid>)> {
        if let Some(pane) = self.graph_command_pane()
            && let Some(graph) = self.graph_for_pane(pane)
            && let Some(selected) = self.graph_views.selected_members(pane)
            && !selected.is_empty()
        {
            return Some((graph, selected.to_vec()));
        }
        let (page, _) = self.browser_command_target()?;
        Some((self.pane_or_unique_member_graph(page)?, vec![page]))
    }

    fn collection_graph(&self, page: Option<Uuid>) -> Option<GraphId> {
        match page {
            Some(page) => self.pane_or_unique_member_graph(page),
            None => self
                .graph_command_pane()
                .and_then(|pane| self.graph_for_pane(pane))
                .or_else(|| Some(self.graph_runtimes.active_graph())),
        }
    }

    fn map_of(&self, page: Uuid) -> Option<PaneId> {
        self.graph_pane_for_navigation(self.collection_graph(Some(page))?)
    }

    fn collection_answers(
        &self,
        question: &Question,
        typed: Option<&str>,
    ) -> Option<(String, Vec<(String, Command)>)> {
        let runtime = self
            .graph_runtimes
            .get(self.collection_graph(question.page())?)?;
        let graph = runtime.canvas.graph();
        let listed = runtime.subgraphs.collections(graph);
        let wanted = typed.map(str::to_lowercase);
        let matching = |collection: &&Collection| {
            wanted
                .as_ref()
                .is_none_or(|wanted| collection.name.to_lowercase().contains(wanted))
        };
        let create = |pages: &[Uuid]| {
            let (name, pages) = (typed?.to_owned(), pages.to_vec());
            let label = match pages[..] {
                [] => format!("New collection “{name}”"),
                _ => format!("New collection “{name}” with {}", called(graph, &pages)),
            };
            Some((label, Command::Create { name, pages }))
        };
        Some(match question {
            Question::Name => (
                "Name the new collection".to_owned(),
                create(&[]).into_iter().collect(),
            ),
            Question::Add(pages) => {
                let held = holding(graph, pages);
                let mut rows: Vec<_> = listed
                    .iter()
                    .filter(matching)
                    .filter(|collection| {
                        let all = held.get(&collection.id) == Some(&pages.len());
                        !all && pages[..] != [collection.id]
                    })
                    .map(|collection| {
                        let label = format!(
                            "Add to “{}” · {}",
                            collection.name,
                            counted(collection.members)
                        );
                        let (collection, pages) = (collection.id, pages.clone());
                        (label, Command::Add { collection, pages })
                    })
                    .collect();
                let taken = |name: &str| listed.iter().any(|held| held.name.to_lowercase() == name);
                if !wanted.as_deref().is_some_and(taken) {
                    rows.extend(create(pages));
                }
                (
                    format!("Add {} to a collection", called(graph, pages)),
                    rows,
                )
            },
            Question::Remove(pages) => {
                let held = holding(graph, pages);
                let rows = listed
                    .iter()
                    .filter(matching)
                    .filter(|collection| held.contains_key(&collection.id))
                    .map(|collection| {
                        let label = format!("Remove from “{}”", collection.name);
                        let (collection, pages) = (collection.id, pages.clone());
                        (label, Command::Remove { collection, pages })
                    })
                    .collect();
                (
                    format!("Remove {} from a collection", called(graph, pages)),
                    rows,
                )
            },
            Question::Rename(collection) => {
                let held = listed.iter().find(|held| held.id == *collection)?;
                let rows = typed
                    .filter(|name| *name != held.name)
                    .map(|name| {
                        let (collection, name) = (held.id, name.to_owned());
                        let label = format!("Rename to “{name}”");
                        (label, Command::Rename { collection, name })
                    })
                    .into_iter()
                    .collect();
                (format!("Rename “{}”", held.name), rows)
            },
        })
    }

    fn ask_about_collections(&mut self, question: Question) -> Vec<Effect> {
        let back_to = match self.focus {
            FocusTarget::Chrome => self.focus_after_omnibar(),
            focus => focus,
        };
        let name = match &question {
            Question::Rename(collection) => self
                .graph_runtimes
                .graph_containing_member(*collection)
                .and_then(|graph| self.graph_runtimes.canvas(graph))
                .and_then(|canvas| {
                    let graph = canvas.graph();
                    Some(graph.node_display_label(graph.get_node_key_by_id(*collection)?))
                }),
            _ => None,
        };
        let mut effects = self.cancel_smolweb_conversation();
        let target = self.fallback_shell_context();
        self.shell.begin_omnibar(target);
        self.recall.clear();
        self.recall_query.clear();
        self.omnibar = OmnibarState {
            open: true,
            mode: OmnibarMode::Collections { question, back_to },
            ..OmnibarState::default()
        };
        if let Some(name) = name {
            self.omnibar.hold_address(name);
        }
        self.focus = FocusTarget::Chrome;
        self.recompute_omnibar_suggestions();
        self.events.push(AppEvent::OmnibarOpened);
        effects.push(Effect::Redraw);
        effects
    }

    fn select_collection(&mut self, collection: Uuid) -> Vec<Effect> {
        let Some(pane) = self.map_of(collection) else {
            return vec![Effect::Redraw];
        };
        self.reveal_pane(pane);
        self.with_graph_pane(pane, |canvas| {
            let graph = canvas.graph();
            let Some(collection) = graph.get_node_key_by_id(collection) else {
                return;
            };
            let pages = ids_of(graph, collections::members(graph, collection));
            canvas.set_selected_members(&pages);
        });
        self.focus = FocusTarget::Graph(pane);
        vec![Effect::Redraw]
    }

    pub(super) fn edit_map(
        &mut self,
        graph: GraphId,
        edit: impl FnOnce(&mut Graph) -> bool,
    ) -> Option<Effect> {
        let persistence = &self.graph_runtimes.get(graph)?.persistence;
        if matches!(persistence, SessionPersistence::Refused { .. }) {
            return None;
        }
        let save = self.graph_snapshot_save_effect(graph)?;
        let ingest = |canvas: &mut Canvas| canvas.ingest_graph(edit);
        let edited = match self.graph_pane_for_navigation(graph) {
            Some(pane) => self.with_graph_pane(pane, ingest),
            None => self.graph_runtimes.canvas_mut(graph).map(ingest),
        };
        edited?.then_some(save)
    }

    fn edit_collection(
        &mut self,
        page: Option<Uuid>,
        what: &'static str,
        edit: impl FnOnce(&mut Graph) -> Option<(NodeKey, usize)>,
    ) -> Vec<Effect> {
        let graph = self.collection_graph(page);
        let mut done = None;
        let saved = graph.and_then(|graph| {
            self.edit_map(graph, |graph| {
                done = edit(graph).and_then(|(page, count)| {
                    let node = graph.get_node(page)?;
                    let (id, url) = (node.id, node.url().to_owned());
                    Some((id, url, graph.node_display_label(page), count))
                });
                done.is_some()
            })
        });
        let (Some(save), Some((id, url, name, pages))) = (saved, done) else {
            self.events.push(AppEvent::InteractionMissed {
                what: "collection",
                target: format!("nothing {what}"),
            });
            return vec![Effect::Redraw];
        };
        self.events
            .push(AppEvent::CollectionEdited { what, name, pages });
        let facts = self.content.facts(id);
        let shown = facts.is_some_and(|facts| facts.engine == ENGINE_GRAPHSHELL_INTERNAL);
        let mut effects = vec![save, Effect::Redraw];
        if shown {
            effects.extend(self.respawn_content(id, url));
        }
        effects
    }
}

pub(super) fn kept_collection_links(graph: &Graph, page: NodeKey) -> Option<Value> {
    let ids = |pages| -> Vec<String> {
        let ids = ids_of(graph, pages).into_iter();
        ids.map(|id| id.to_string()).collect()
    };
    let members = ids(collections::members(graph, page));
    let holders = ids(collections::holders(graph, page));
    let any = !members.is_empty() || !holders.is_empty();
    any.then(|| json!({"members": members, "holders": holders}))
}

fn keys_of(graph: &Graph, pages: &[Uuid]) -> Vec<NodeKey> {
    let keys = pages.iter().map(|page| graph.get_node_key_by_id(*page));
    keys.flatten().collect()
}

fn ids_of(graph: &Graph, pages: Vec<NodeKey>) -> Vec<Uuid> {
    let nodes = pages.into_iter().map(|page| graph.get_node(page));
    nodes.flatten().map(|node| node.id).collect()
}

fn add_all(graph: &mut Graph, collection: NodeKey, pages: &[Uuid]) -> usize {
    let pages = keys_of(graph, pages).into_iter();
    pages
        .filter(|page| collections::add(graph, collection, *page))
        .count()
}

fn holding(graph: &Graph, pages: &[Uuid]) -> BTreeMap<Uuid, usize> {
    let mut held = BTreeMap::new();
    for page in keys_of(graph, pages) {
        for collection in ids_of(graph, collections::holders(graph, page)) {
            *held.entry(collection).or_default() += 1;
        }
    }
    held
}

fn counted(pages: usize) -> String {
    format!("{pages} {}", if pages == 1 { "page" } else { "pages" })
}

fn called(graph: &Graph, pages: &[Uuid]) -> String {
    match keys_of(graph, pages)[..] {
        [page] => format!("“{}”", graph.node_display_label(page)),
        ref pages => counted(pages.len()),
    }
}

#[cfg(test)]
#[path = "collections/tests.rs"]
mod tests;
