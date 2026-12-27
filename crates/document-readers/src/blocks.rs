use super::*;
use inker::{Block, EngineDocument, InlineSpan, document::inline_text};

/// Read exactly the native blocks presented by Inker. Paths are edition-local.
pub fn native(owner: &str, d: &EngineDocument) -> Result<Reading, String> {
    let bytes = serde_json::to_vec(&d.blocks).map_err(|e| e.to_string())?;
    let mut ed = Edition::new(
        owner,
        &d.address,
        blake3::hash(&bytes).to_hex().to_string(),
        "inker/1",
    );
    ed.representation = "observed".into();
    let mut r = Reading::new(ed);
    blocks(&mut r, None, &d.blocks, 0);
    if r.parts.is_empty() {
        r.push(None, Part::new("resource", "resource", &d.address));
        r.limitations
            .push("No native blocks · whole resource only".into());
    }
    for part in &mut r.parts {
        if !part
            .selectors
            .iter()
            .any(|s| matches!(s, Selector::Native{scheme,..} if scheme=="inker-block/1"))
        {
            part.selectors.push(Selector::Native {
                scheme: "inker-member/1".into(),
                value: part.id.clone(),
            });
        }
    }
    unique_identities(&mut r);
    r.validate()?;
    Ok(r)
}

fn blocks(r: &mut Reading, parent: Option<&str>, list: &[Block], depth: usize) {
    if depth >= 128 {
        r.limitations.push("Nested block depth exceeded".into());
        return;
    }
    for block in list {
        let id = format!("block:{}", r.parts.len());
        let name = block.kind_name();
        let (role, body) = match block {
            Block::Presented { block, .. } => {
                blocks(r, parent, std::slice::from_ref(block), depth + 1);
                continue;
            },
            Block::Heading { spans, .. } => ("heading", inline_text(spans)),
            Block::Paragraph { spans } => ("passage", inline_text(spans)),
            Block::CodeBlock { text, .. } | Block::Preformatted { text } => ("code", text.clone()),
            Block::Quote { .. } => ("passage", "Quote".into()),
            Block::List { .. } => ("list", "List".into()),
            Block::Image { alt, .. } => ("media", alt.clone()),
            Block::Rule => ("separator", String::new()),
            Block::FeedHeader { title, .. } => ("heading", title.clone()),
            Block::FeedEntry { title, summary, .. } => (
                "entry",
                format!("{}\n{}", title, summary.as_deref().unwrap_or("")),
            ),
            Block::MetadataRow { label, value } => ("property", format!("{label}: {value}")),
            Block::Badge { text } => ("badge", text.clone()),
            Block::Table { .. } => ("table", String::new()),
            Block::Menu { .. } => ("menu", String::new()),
            _ => ("unknown", String::new()),
        };
        let mut p = text(&id, &format!("inker.{name}"), &body).role(role);
        p.selectors.push(Selector::Native {
            scheme: "inker-block/1".into(),
            value: id.clone(),
        });
        if let Block::FeedEntry {
            guid: Some(guid), ..
        } = block
            && !guid.is_empty()
        {
            p.native_id = Some(format!("feed-guid:{guid}"));
            p.selectors.push(Selector::Native {
                scheme: "feed-guid".into(),
                value: guid.clone(),
            });
        }
        let link = match block {
            Block::FeedEntry { article_url, .. } => article_url.as_deref(),
            Block::Image { url, .. } => Some(url.as_str()),
            _ => None,
        };
        if let Some(link) = link.filter(|s| !s.is_empty()) {
            p.selectors.push(Selector::Native {
                scheme: "inker.href".into(),
                value: link.into(),
            });
            p.actions.insert("open link".into());
        }
        if matches!(block, Block::List { .. } | Block::Quote { .. }) {
            p.text = None;
            for action in ["clip", "keep", "copy", "insert"] {
                p.actions.remove(action);
            }
        }
        r.push(parent, p);
        match block {
            Block::Heading { spans, .. } | Block::Paragraph { spans } => {
                inline(r, &id, spans, depth + 1)
            },
            Block::List { items, .. } => {
                for (i, item) in items.iter().enumerate() {
                    let item_id = format!("{id}:item:{i}");
                    r.push(
                        Some(&id),
                        Part::new(&item_id, "inker.list-item", format!("Item {}", i + 1))
                            .role("entry"),
                    );
                    blocks(r, Some(&item_id), item, depth + 1)
                }
            },
            Block::Quote { blocks: nested } => blocks(r, Some(&id), nested, depth + 1),
            Block::Table { header, rows, .. } => {
                for (i, row) in std::iter::once(header).chain(rows).enumerate() {
                    let row_id = format!("{id}:row:{i}");
                    r.push(
                        Some(&id),
                        Part::new(&row_id, "inker.row", format!("Row {i}")).role("row"),
                    );
                    for (n, cell) in row.iter().enumerate() {
                        let cell_id = format!("{row_id}:{n}");
                        r.push(
                            Some(&row_id),
                            text(&cell_id, "inker.cell", &inline_text(cell)).role("cell"),
                        );
                        inline(r, &cell_id, cell, depth + 1);
                    }
                }
            },
            Block::Menu { rows } => {
                for (i, row) in rows.iter().enumerate() {
                    let mut p = text(
                        format!("{id}:row:{i}"),
                        "inker.menu-item",
                        &inline_text(&row.label),
                    )
                    .role("entry");
                    if let Some(target) = &row.target
                        && !target.is_empty()
                    {
                        p.selectors.push(Selector::Native {
                            scheme: "menu.target".into(),
                            value: target.clone(),
                        });
                        p.actions.insert("open link".into());
                    }
                    r.push(Some(&id), p)
                }
            },
            _ => {},
        }
    }
}
fn inline(r: &mut Reading, parent: &str, items: &[InlineSpan], depth: usize) {
    if depth > 128 {
        r.limitations.push("Inline depth exceeded".into());
        return;
    }
    for (n, item) in items.iter().enumerate() {
        let key = format!("{parent}/{n}");
        let mut p = text(
            &key,
            "inker.inline",
            &inline_text(std::slice::from_ref(item)),
        );
        if let InlineSpan::Link { url, .. } = item
            && !url.is_empty()
        {
            p = p.role("reference");
            p.actions.insert("open link".into());
            p.selectors.push(Selector::Native {
                scheme: "inker.href".into(),
                value: url.clone(),
            });
        }
        r.push(Some(parent), p);
        match item {
            InlineSpan::Presented { spans, .. }
            | InlineSpan::Emphasis(spans)
            | InlineSpan::Strong(spans)
            | InlineSpan::Link { spans, .. }
            | InlineSpan::InPage { spans, .. }
            | InlineSpan::Submit { spans, .. } => inline(r, &key, spans, depth + 1),
            _ => {},
        }
    }
}
