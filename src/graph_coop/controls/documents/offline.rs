use super::*;
pub(super) fn render<S: 'static>(
    out: &mut Vec<Child<S>>,
    panel: &Panel,
    ui: &Actions<S>,
    get: AccessMut<S>,
) {
    if panel.documents.has_scope() {
        out.push(ui.run("Reload retained selections", |panel| {
            panel.documents.reload_offline_index()
        }));
    }
    for (n, key) in panel.documents.offline.keys().copied().enumerate() {
        out.push(
            ui.run(format!("Open offline selection {}", n + 1), move |panel| {
                panel.documents.reopen(key)
            }),
        );
    }
    if let Some(draft) = &panel.documents.annotation {
        line(
            out,
            format!(
                "Private draft by {} · {} · {}",
                person(draft.origin.scope.recipient),
                targets::describe(&draft.anchor.target),
                draft.text
            ),
        );
        if let Some(data) = panel.update.data.as_ref() {
            match panel.documents.offline_submission(data) {
                Ok(_) => {
                    out.push(ui.run("Submit draft to collection", Panel::submit_offline_draft))
                },
                Err(reason) => line(out, reason),
            }
        } else {
            line(out, "Reconnect to submit under this identity");
        }
        out.push(ui.run("Discard draft", |panel| {
            panel.documents.annotation = None;
            Ok(())
        }));
    }
    let Some((key, selection)) = &panel.documents.local else {
        return;
    };
    line(out, format!("Offline · {}", selection.credit));
    out.push(field(6, "Private annotation draft", get));
    out.push(field(7, "start,end or x,y,width,height", get));
    let page = crate::graph_coop::worker::DocumentPanel::OFFLINE_PAGE;
    let start = panel.documents.local_page;
    let count = selection.reading.parts.len();
    let end = (start + page).min(count);
    line(out, format!("Parts {}–{end} of {count}", start + 1));
    if start > 0 {
        out.push(ui.run("Previous offline parts", move |panel| {
            panel.documents.local_page = start.saturating_sub(page);
            Ok(())
        }));
    }
    if end < count {
        out.push(ui.run("Next offline parts", move |panel| {
            panel.documents.local_page = end;
            Ok(())
        }));
    }
    for part in selection.reading.parts.iter().skip(start).take(page) {
        show_part(out, selection, part);
        let anchor = Anchor {
            key: *key,
            target: Target::part(&selection.reading.edition, &part.id),
        };
        let mut selected = anchor.clone();
        if let Some(marker) = &panel.documents.marker
            && marker.key == *key
            && marker.target.part == part.id
        {
            line(
                out,
                format!("Selected locally · {}", targets::describe(&marker.target)),
            );
            selected = marker.clone();
        }
        out.push(ui.run("Point locally", move |panel| {
            panel.documents.local_point(anchor.clone())
        }));
        let base = selected.clone();
        out.push(ui.run("Point to range locally", move |panel| {
            let (_, selection) = panel
                .documents
                .local
                .as_ref()
                .ok_or("Offline selection closed")?;
            let local = targets::ranged(selection, base.clone(), &panel.inputs[7].text())?;
            panel.documents.local_point(local)
        }));
        if panel.documents.annotation.is_none() {
            out.push(ui.run("Draft annotation", move |panel| {
                panel
                    .documents
                    .local_draft(selected.clone(), &panel.inputs[6].text())
            }));
        }
        for edge in &selection.reading.edges {
            if edge.to == part.id && edge.kind == "includes" {
                let mut target = Target::part(&selection.reading.edition, &part.id);
                target.inclusion.push(edge.id.clone());
                let use_of = Anchor { key: *key, target };
                out.push(ui.run(format!("This use · {}", edge.id), move |panel| {
                    panel.documents.local_point(use_of.clone())
                }));
            }
            if edge.from == part.id {
                let endpoint = Anchor {
                    key: *key,
                    target: Target::part(&selection.reading.edition, &edge.to),
                };
                out.push(
                    ui.run(format!("{} → {}", edge.kind, edge.to), move |panel| {
                        panel.documents.local_point(endpoint.clone())
                    }),
                );
            }
        }
    }
    out.push(ui.run("Close offline reading", |panel| {
        panel.documents.local = None;
        panel.documents.marker = None;
        Ok(())
    }));
}
