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
    let Some((key, selection)) = &panel.documents.local else {
        return;
    };
    line(out, format!("Offline · {}", selection.credit));
    out.push(field(6, "Private annotation draft", get));
    for part in &selection.reading.parts {
        let anchor = Anchor {
            key: *key,
            target: Target::part(&selection.reading.edition, &part.id),
        };
        if panel.documents.marker.as_ref() == Some(&anchor) {
            line(out, "Selected locally")
        }
        show_part(out, selection, part);
        let local = anchor.clone();
        out.push(ui.run("Point locally", move |panel| {
            panel.documents.marker = Some(local.clone());
            Ok(())
        }));
        out.push(ui.run("Draft annotation", move |panel| {
            let note = panel.inputs[6].text().trim().to_string();
            if note.is_empty() {
                return Err("Enter your note first".into());
            }
            panel.documents.annotation = Some((anchor.clone(), note));
            Ok(())
        }));
        for edge in selection
            .reading
            .edges
            .iter()
            .filter(|edge| edge.from == part.id)
        {
            let endpoint = Anchor {
                key: *key,
                target: Target::part(&selection.reading.edition, &edge.to),
            };
            out.push(
                ui.run(format!("{} → {}", edge.kind, edge.to), move |panel| {
                    panel.documents.marker = Some(endpoint.clone());
                    Ok(())
                }),
            );
        }
    }
    if let Some((anchor, note)) = &panel.documents.annotation
        && anchor.key == *key
    {
        line(out, format!("Draft · {} · {}", anchor.target.part, note));
        if panel
            .update
            .data
            .as_ref()
            .and_then(|d| d.parts.as_ref())
            .is_some_and(|v| v.permissions.annotate && v.item(*key).is_ok_and(|i| i.available))
        {
            let action = Action::Associate {
                anchors: vec![anchor.clone()],
                kind: Relation::Annotation(note.clone()),
            };
            out.push(ui.run("Submit draft to collection", move |panel| {
                panel.part(action.clone())
            }));
        }
        out.push(ui.run("Discard draft", |panel| {
            panel.documents.annotation = None;
            Ok(())
        }));
    }
    out.push(ui.run("Close offline reading", |panel| {
        panel.documents.local = None;
        panel.documents.marker = None;
        Ok(())
    }));
}
