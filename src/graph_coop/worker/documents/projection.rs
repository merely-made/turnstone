use super::*;
pub(super) fn contribution(key: Key) -> String {
    format!("contribution:{}:{}", key.item, key.revision)
}

pub(super) fn node(key: Key, part: &str) -> String {
    format!("part:{}:{}:{}", key.item, key.revision, part)
}
fn connect(model: &mut MereViewModel, from: &str, to: &str, kind: &str) {
    model.graph.relations.push(mere_view::RelationEntry {
        key: format!("parts:{}", model.graph.relations.len()),
        from: from.into(),
        to: to.into(),
        provenance: mere_view::Provenance::Other(kind.into()),
    })
}

pub(crate) fn guest_reading(
    data: &Data,
    documents: &DocumentPanel,
) -> (MereViewModel, HashMap<String, PortableCardV1>) {
    let mut model = MereViewModel {
        title: "Invited graph".into(),
        status: ViewStatus::Ready,
        graph: mere_view::GraphModel {
            nodes: data
                .nodes
                .iter()
                .map(|n| mere_view::NodeEntry {
                    key: n.id.to_string(),
                    label: if n.title.is_empty() {
                        n.address.clone()
                    } else {
                        n.title.clone()
                    },
                    state: mere_view::NodeState::Available,
                })
                .collect(),
            relations: data
                .relations
                .iter()
                .enumerate()
                .map(|(i, r)| mere_view::RelationEntry {
                    key: format!("{}>{}:{}:{i}", r.from, r.to, r.kind),
                    from: r.from.to_string(),
                    to: r.to.to_string(),
                    provenance: mere_view::Provenance::Other(
                        r.kind
                            .rsplit('#')
                            .next()
                            .unwrap_or(&r.kind)
                            .replace('.', " "),
                    ),
                })
                .collect(),
        },
        ..Default::default()
    };
    let mut cards: HashMap<String, PortableCardV1> = data
        .nodes
        .iter()
        .map(|n| {
            (
                n.id.to_string(),
                PortableCardV1 {
                    title: n.title.clone(),
                    values: vec![chirograph::CardValueV1 {
                        label: "Address".into(),
                        value: n.address.clone(),
                    }],
                    badges: vec![],
                    media: vec![],
                },
            )
        })
        .collect();
    if let Some(view) = &data.parts {
        for item in &view.items {
            let key = contribution(item.key);
            let pointed = |p: Option<&str>| {
                view.points.iter().any(|point| {
                    point.expires > coop::now_ms()
                        && point.anchor.key == item.key
                        && p.is_none_or(|part| point.anchor.target.part == part)
                })
            };
            let state = if !item.available {
                "Unavailable"
            } else if item.newer {
                "Newer version available"
            } else {
                match item.terms.mode {
                    Mode::Deposit => "Deposited",
                    Mode::Live => "Live",
                }
            };
            model.graph.nodes.push(mere_view::NodeEntry {
                key: key.clone(),
                label: if pointed(None) {
                    format!("Point · {}", item.credit)
                } else {
                    item.credit.clone()
                },
                state: if item.available {
                    mere_view::NodeState::Available
                } else {
                    mere_view::NodeState::Unavailable
                },
            });
            cards.insert(
                key.clone(),
                PortableCardV1 {
                    title: item.credit.clone(),
                    values: vec![],
                    badges: vec![state.into()],
                    media: vec![],
                },
            );
            let Some(selection) = documents.open.get(&item.key) else {
                continue;
            };
            let visible = documents.visible(item.key, selection);
            let ids: BTreeSet<_> = visible.iter().map(|p| p.id.as_str()).collect();
            let children: BTreeSet<_> = selection
                .reading
                .edges
                .iter()
                .filter(|e| {
                    e.structural() && ids.contains(e.from.as_str()) && ids.contains(e.to.as_str())
                })
                .map(|e| e.to.as_str())
                .collect();
            for p in &visible {
                let part = node(item.key, &p.id);
                model.graph.nodes.push(mere_view::NodeEntry {
                    key: part.clone(),
                    label: if pointed(Some(&p.id)) {
                        format!("Point · {}", p.label)
                    } else {
                        p.label.clone()
                    },
                    state: mere_view::NodeState::Available,
                });
                cards.insert(
                    part.clone(),
                    PortableCardV1 {
                        title: p.label.clone(),
                        values: vec![chirograph::CardValueV1 {
                            label: p.kind.clone(),
                            value: p
                                .text
                                .clone()
                                .unwrap_or_else(|| format!("{} assets", p.assets.len())),
                        }],
                        badges: vec![item.credit.clone()],
                        media: vec![],
                    },
                );
                if !children.contains(p.id.as_str()) {
                    connect(&mut model, &key, &part, "contains")
                }
            }
            for e in &selection.reading.edges {
                if !(ids.contains(e.from.as_str()) && ids.contains(e.to.as_str())) {
                    continue;
                }
                connect(
                    &mut model,
                    &node(item.key, &e.from),
                    &node(item.key, &e.to),
                    &e.kind,
                )
            }
        }
        for a in &view.associations {
            if let Relation::Link(kind) = &a.kind
                && let [from, to] = a.anchors.as_slice()
            {
                let projected = |target: &Anchor| {
                    if cards.contains_key(&node(target.key, &target.target.part)) {
                        node(target.key, &target.target.part)
                    } else {
                        contribution(target.key)
                    }
                };
                connect(&mut model, &projected(from), &projected(to), kind);
            }
        }
    }
    (model, cards)
}
