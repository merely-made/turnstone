//! Host a pane's admitted sections without copying form contents into the index.
//! Each view retains its own fields and submits through its ordinary intent type.
use super::{personal::Personal, query::*, *};
use std::collections::BTreeSet;
use cambium::{AnyView, GenetCtx, GenetElement, Keyed, TextInput, button, el};
type View<S, A> = Box<dyn AnyView<S, A, GenetCtx, GenetElement>>;
pub(crate) type Block<'a, S, A> = (&'a str, &'a str, View<S, A>);

#[derive(Default)]
pub(crate) struct Deck {
    pub personal: Personal,
    pub(crate) search: TextInput,
    pub(crate) name: TextInput,
    edit: bool,
    current: String,
    folded: BTreeSet<String>,
    error: String,
}

fn input<S: 'static, A: 'static>(
    name: &'static str,
    get: fn(&mut S) -> &mut Deck,
    search: bool,
) -> View<S, A> {
    Box::new(cambium::map_message_result(
        cambium::lens(
            move |field: &mut TextInput| {
                cambium::text_field_typed(field)
                    .attr("aria-label", name)
                    .attr(
                        "style",
                        format!(
                            "{}display:block;width:100%;min-height:26px;padding:4px",
                            cambium::SINGLE_LINE_FIELD_STYLE
                        ),
                    )
            },
            move |s: &mut S| {
                if search {
                    &mut get(s).search
                } else {
                    &mut get(s).name
                }
            },
        ),
        |_, result| match result {
            cambium::MessageResult::Stale => cambium::MessageResult::Stale,
            _ => cambium::MessageResult::<A>::RequestRebuild,
        },
    ))
}
fn press<S: 'static, A: 'static>(
    label: &str,
    f: impl Fn(&mut S) + 'static,
) -> View<S, A> {
    Box::new(
        button(label, move |s: &mut S, _| {
            f(s);
        })
        .attr("class", "shell-control")
        .attr("aria-label", label.to_owned()),
    )
}
fn row<S: 'static, A: 'static>(items: Vec<View<S, A>>) -> View<S, A> {
    Box::new(
        el("div", items)
            .attr("class", "pack-switch-row")
            .attr("style", "display:flex;flex-wrap:wrap;gap:4px"),
    )
}
impl Deck {
    fn change(&mut self, f: impl FnOnce(&mut Library)) {
        self.error = self.personal.change(f).err().unwrap_or_default();
    }
    fn clear(&mut self) {
        self.search = TextInput::default();
        self.name = TextInput::default();
        self.current.clear();
    }
    fn save(&mut self, owner: &str) {
        let name = self.name.text().trim().to_owned();
        if name.is_empty() {
            self.error = "Name this query".into();
            return;
        }
        let id = if self.current.is_empty() {
            key()
        } else {
            self.current.clone()
        };
        let terms = self.search.text().to_owned();
        self.change(|l| {
            let list = l.pane_queries.entry(owner.into()).or_default();
            if let Some(q) = list.iter_mut().find(|q| q.id == id) {
                q.name = name;
                q.terms = terms;
            } else {
                list.push(Query {
                    id: id.clone(),
                    name,
                    terms,
                    scope: Scope::Here,
                    ..Default::default()
                });
            }
        });
        if self.error.is_empty() {
            self.current = id;
        }
    }
    pub fn view<S: 'static, A: 'static>(
        &self,
        owner: &'static str,
        get: fn(&mut S) -> &mut Deck,
        mut parts: Vec<Block<'_, S, A>>,
    ) -> View<S, A> {
        let lib = self.personal.library();
        let list = lib.pane_queries.get(owner).map_or(&[][..], Vec::as_slice);
        let mut q = list
            .iter()
            .find(|q| q.id == self.current)
            .cloned()
            .unwrap_or_default();
        q.scope = Scope::Here;
        q.terms = self.search.text().to_owned();
        let order = lib.order.iter().map(|v| v.as_str()).collect::<Vec<_>>();
        parts.sort_by_key(|(name, _, _)| {
            order
                .iter()
                .position(|id| **id == format!("{owner}:{name}"))
                .unwrap_or(usize::MAX)
        });
        let entries: Vec<_> = parts
            .iter()
            .map(|(name, aliases, _)| Entry {
                id: format!("{owner}:{name}"),
                label: (*name).into(),
                description: (*aliases).into(),
                section: owner.into(),
                kind: "block".into(),
                provider: "Turnstone".into(),
                here: true,
                available: true,
                ..Default::default()
            })
            .collect();
        let mut tools = vec![press(
            if self.edit {
                "Done"
            } else {
                "Find and arrange"
            },
            move |s| {
                let d = get(s);
                d.edit ^= true;
            },
        )];
        if !q.terms.is_empty() || !q.id.is_empty() {
            tools.push(press("All sections", move |s| get(s).clear()));
        }
        for saved in list {
            let v = saved.clone();
            tools.push(press(&saved.name, move |s| {
                let d = get(s);
                d.current = v.id.clone();
                d.name = TextInput::new(&v.name);
                d.search = TextInput::new(&v.terms);
            }));
        }
        let mut header = vec![row(tools)];
        if self.edit {
            header.push(Box::new(el("div", "Find in this pane")));
            header.push(input("Find in this pane", get, true));
            header.push(Box::new(el("div", "Query name")));
            header.push(input("Query name", get, false));
            header.push(row(vec![
                press("Save query", move |s| get(s).save(owner)),
                press("Restore layout", move |s| {
                    let d = get(s);
                    d.folded.clear();
                    d.clear();
                    d.change(|l| l.order.retain(|id| !id.starts_with(&format!("{owner}:"))));
                }),
                press("Undo layout", move |s| {
                    let d = get(s);
                    d.error = d.personal.undo().err().unwrap_or_default();
                }),
                press("Clear exclusions", move |s| {
                    let d = get(s);
                    let key = d.current.clone();
                    d.change(|l| {
                        if let Some(q) = l
                            .pane_queries
                            .get_mut(owner)
                            .and_then(|v| v.iter_mut().find(|q| q.id == key))
                        {
                            q.excluded.clear();
                        }
                    });
                }),
            ]));
        }
        if !self.error.is_empty() {
            header.push(Box::new(
                el("div", self.error.clone()).attr("role", "status"),
            ));
        }
        let ids = entries.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        let selected = q.select(&entries);
        let mut rows = vec![];
        for (i, ((name, _, view), entry)) in parts.into_iter().zip(&entries).enumerate() {
            let id = &entry.id;
            if !selected.contains(&entry) {
                continue;
            }
            let mut group = vec![];
            let collapsed = self.folded.contains(id);
            if self.edit || collapsed {
                let k = id.clone();
                let mut tools = vec![press(
                    &format!("{} {name}", if collapsed { "Show" } else { "Fold" }),
                    move |s| {
                        let d = get(s);
                        if !d.folded.remove(&k) {
                            d.folded.insert(k.clone());
                        }
                    },
                )];
                for (label, j) in [
                    ("Up", i.saturating_sub(1)),
                    ("Down", (i + 1).min(ids.len() - 1)),
                ] {
                    if j == i {
                        continue;
                    }
                    let mut reordered = ids.clone();
                    reordered.swap(i, j);
                    tools.push(press(label, move |s| {
                        get(s).change(|l| {
                            l.order.retain(|v| !reordered.contains(v));
                            l.order.extend(reordered.clone());
                        })
                    }));
                }
                if !q.id.is_empty() {
                    for (label, pin) in [
                        (if q.pins.contains(id) { "Unpin" } else { "Pin" }, true),
                        ("Exclude", false),
                    ] {
                        let k = id.clone();
                        tools.push(press(label, move |s| {
                            let d = get(s);
                            let query = d.current.clone();
                            d.change(|l| {
                                if let Some(q) = l
                                    .pane_queries
                                    .get_mut(owner)
                                    .and_then(|qs| qs.iter_mut().find(|q| q.id == query))
                                {
                                    if pin {
                                        q.toggle_pin(&k);
                                    } else {
                                        q.toggle_exclusion(&k);
                                    }
                                }
                            });
                        }));
                    }
                }
                group.push(row(tools));
            }
            if !collapsed {
                group.push(view);
            }
            rows.push((
                id.clone(),
                Box::new(el("div", group).attr("data-block", id.clone())) as View<S, A>,
            ));
        }
        if rows.is_empty() {
            header.push(Box::new(
                el("div", "No matching sections").attr("role", "status"),
            ));
        }
        rows.sort_by_key(|(id, _)| q.pins.iter().position(|p| p == id).unwrap_or(usize::MAX));
        Box::new(el("div", (header, Keyed::new(rows))).attr("data-deck",owner))
    }
}
