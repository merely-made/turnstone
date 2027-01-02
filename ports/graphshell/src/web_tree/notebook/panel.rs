use super::*;
use crate::web_tree::personal::files;
use cambium::{button, lens, text_field_typed, textarea_typed};

fn text(s: impl Into<String>) -> Child {
    Box::new(el("p", s.into()))
}
fn line(items: Vec<Child>) -> Child {
    Box::new(el("div", items).attr("class", "knot-line"))
}
fn action(label: &str, do_it: impl Fn(&mut TreePage) -> Result<(), String> + 'static) -> Child {
    let caption = label.to_owned();
    Box::new(
        button(&caption, move |p: &mut TreePage, _| {
            if p.personal.book.busy() {
                return;
            }
            p.personal.book.status.clear();
            if let Err(why) = do_it(p) {
                p.personal.book.status = why
            }
            p.shared.dirty.set(true)
        })
        .attr("aria-label", caption.clone())
        .attr(
            "class",
            if label.starts_with("Confirm ") || label.starts_with("Save ") {
                "commit"
            } else {
                "note-action"
            },
        ),
    )
}
fn field(body: bool) -> Child {
    let label = if body { "Note text" } else { "Note title" };
    let input = lens(
        move |input: &mut TextInput| {
            let field = if body {
                textarea_typed(input)
            } else {
                text_field_typed(input)
            };
            let style = if body {
                "display:block;min-height:96px;padding:6px;background-color:#08131b;white-space:pre-wrap"
            } else {
                "display:block;min-height:28px;padding:5px;background-color:#08131b"
            };
            field.attr("aria-label", label).attr("style", style)
        },
        move |p: &mut TreePage| {
            if body {
                &mut p.personal.book.body
            } else {
                &mut p.personal.book.name
            }
        },
    );
    Box::new(
        el("label", (el("span", label), input))
            .attr("style", "display:flex;flex-direction:column;gap:4px"),
    )
}
fn edit(p: &mut TreePage, new: bool) -> Result<(), String> {
    writable(p)?;
    let b = &mut p.personal.book;
    b.selected = None;
    if new {
        b.note = None
    }
    b.name = TextInput::new(b.note.as_ref().map_or("", |n| &n.title));
    b.body = TextInput::new(b.note.as_ref().map_or("", |n| &n.source));
    b.mode = Mode::Edit;
    Ok(())
}
fn save(p: &mut TreePage, pin: bool) -> Result<(), String> {
    let o = writable(p)?;
    let b = &p.personal.book;
    let n = match b.note.as_ref() {
        Some(n) => n.clone(),
        None => {
            let mut n = Snapshot::new(b.name.text())?;
            if let Some(id) = b.imported { n.id = id; }
            n
        },
    };
    let r = o.replace(&n, b.body.text().to_owned(), pin)?;
    p.personal.book.start(r, None)
}
fn browse(p: &TreePage, rows: &mut Vec<Child>, o: &Owner) {
    let b = &p.personal.book;
    let write = writable(p).is_ok();
    if write {
        if let Some(src) = &b.selected {
            let quote = &src.quotes[0].text;
            let preview: String = quote.chars().take(120).collect();
            let more = if preview.len() < quote.len() { "…" } else { "" };
            rows.push(text(format!("Selected: {preview}{more}")));
            rows.push(action("Clear passage", |p| {
                p.personal.book.selected = None;
                Ok(())
            }));
        } else if reading::zoom::Showing::current(p).is_some() {
            rows.push(action("Select passage", |p| {
                let choices = source::choices(p, reading::zoom::Showing::current(p))?;
                let b = &mut p.personal.book;
                b.clear_review();
                b.mode = Mode::Pick;
                b.choices = choices;
                Ok(())
            }));
        }
        rows.push(line(vec![
            action("New note", |p| edit(p, true)),
            action("Open note file", |p| files::note(p, None)),
            action("Clip to notebook", |p| run(p, "knot:clip-to-notebook")),
            action("Choose clip destination", |p| {
                run(p, "knot:choose-clip-destination")
            }),
            action("Clip and link", |p| run(p, "knot:clip-and-link")),
        ]));
    } else if p
        .product
        .as_ref()
        .and_then(|product| product.pending_citation())
        .is_some()
    {
        rows.push(action("Retry Map save", |p| {
            let product = p.product.as_mut().ok_or("Map unavailable")?;
            let reply = product
                .pending_citation()
                .ok_or("Pending citation changed")?;
            product.retry_owner_operation()?;
            p.personal.book.linking = Some(reply);
            p.personal.book.status = "Note already saved".into();
            Ok(())
        }));
    } else {
        rows.push(text("Read-only notebook"))
    }
    if o.notes().is_empty() {
        rows.push(text("Create a note or clip a passage to begin."))
    }
    let mut notes = vec![];
    for note in o.notes() {
        let id = note.id;
        let pin = if Some(id) == o.pinned() {
            " · pinned"
        } else {
            ""
        };
        let label = format!("{}{pin}", note.title);
        notes.push(action(&label, move |p| {
            let b = &mut p.personal.book;
            b.note = Some(b.owner.as_ref().ok_or("Notebook closed")?.snapshot(id)?);
            Ok(())
        }));
    }
    rows.push(line(notes));
    if let Some(n) = &b.note {
        rows.push(text(format!(
            "{} · revision {} · {}",
            n.title,
            n.revision,
            citation_count(n.passages.len())
        )));
        if write {
            let mut tools = vec![action("Edit note", |p| edit(p, false))];
            let export = |label: &str, back: bool| {
                let expected = n.clone();
                action(label, move |p| {
                    if writable(p)?.snapshot(expected.id)? != expected
                        || p.personal.book.note.as_ref() != Some(&expected) {
                        return Err("Note changed. Reopen it.".into());
                    }
                    files::note(p, Some((&expected, back)))
                })
            };
            tools.push(export("Export Markdown",false));
            if let Some(label) = files::label(p,n.id.to_string()) {
                tools.push(export(&label,true));
            }
            if !n.passages.is_empty() {
                rows.push(text("Markdown files contain note text. The citation ledger stays in this notebook."));
            }
            if o.pinned() != Some(n.id) {
                let id = n.id;
                tools.push(action("Pin destination", move |p| {
                    let o = writable(p)?;
                    let n = o.snapshot(id)?;
                    let r = o.replace(&n, n.source.clone(), true)?;
                    p.personal.book.start(r, None)
                }));
            }
            rows.push(line(tools))
        }
        if let Some(product) = p.product.as_ref()
            && !product.selection_locked()
        {
            let count = product.linked_sources(n);
            if count > 0 {
                rows.push(text(format!("Sources linked on Map: {count}")))
            }
        }
        rows.push(Box::new(el("p", n.source.clone()).attr("class", "source")));
        for (index, entry) in n.passages.iter().enumerate() {
            rows.push(text(format!(
                "Citation {} · revision {} · bytes {}–{}",
                index + 1,
                entry.revision,
                entry.range.start,
                entry.range.end
            )));
            rows.push(text(entry.source.review()));
        }
    }
}

pub(in crate::web_tree) fn view(p: &TreePage) -> Option<Child> {
    let b = &p.personal.book;
    if !b.open || p.shared.remote_is_shown() {
        return None;
    }
    let mut rows: Vec<Child> = vec![Box::new(el("h2", "Knot notebook · this browser"))];
    if b.busy() {
        rows.push(text(if b.joint.busy() {
            "Reviewing a notebook edit. Nothing saved."
        } else if b.linking.is_some() {
            "Note saved · saving Map citation…"
        } else {
            "Saving note…"
        }));
    } else {
        rows.push(action(
            if b.mode == Mode::Browse {
                "Close notebook"
            } else {
                "Cancel"
            },
            |p| {
                cancel(p);
                Ok(())
            },
        ));
    }
    let available = same_owner(p);
    if !available {
        if b.owner.is_none() && !b.status.is_empty() {
            rows.push(text(b.status.clone()));
        } else {
            rows.push(text("Notebook unavailable for this workspace."));
        }
    } else if let Some(o) = b.owner.as_ref() {
        if !b.status.is_empty() {
            rows.push(Box::new(el("p", b.status.clone()).attr("role", "status")))
        }
        if !b.busy() {
            if b.joint.held() && matches!(b.mode, Mode::Edit | Mode::Browse) {
                rows.push(action("Forget context", |p| {
                    p.personal.book.joint.forget();
                    Ok(())
                }));
            }
            match b.mode {
                Mode::Browse => browse(p, &mut rows, o),
                Mode::Edit => {
                    if b.note.is_none() {
                        rows.push(field(false))
                    } else {
                        rows.push(text(b.name.text()))
                    }
                    rows.push(field(true));
                    let mut tools = vec![action("Use selection as context", joint::hold)];
                    if b.joint.held() {
                        tools.push(action("Review joint edit", joint::begin));
                    }
                    rows.push(line(tools));
                    rows.push(line(vec![
                        action("Save note", |p| save(p, false)),
                        action("Save and pin", |p| save(p, true)),
                    ]));
                },
                Mode::Pick => {
                    rows.push(text("Choose a passage from this page"));
                    for (i, src) in b.choices.iter().enumerate().skip(b.offset).take(8) {
                        let name: String = src.quotes[0]
                            .text
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(53)
                            .collect();
                        let src = src.clone();
                        rows.push(action(&format!("{} · {name}", i + 1), move |p| {
                            select(p, src.clone())
                        }));
                    }
                    if b.offset > 0 {
                        rows.push(action("Previous passages", |p| {
                            p.personal.book.offset -= 8;
                            Ok(())
                        }))
                    }
                    if b.offset + 8 < b.choices.len() {
                        rows.push(action("More passages", |p| {
                            p.personal.book.offset += 8;
                            Ok(())
                        }))
                    }
                },
                Mode::Choose => {
                    rows.push(text(if b.command == "knot:clip-to-notebook" {
                        "Choose and pin a destination"
                    } else {
                        "Choose once · the pin will stay unchanged"
                    }));
                    for n in o.notes() {
                        let id = n.id;
                        rows.push(action(&format!("Use {}", n.title), move |p| choose(p, id)));
                    }
                    rows.push(field(false));
                    rows.push(action("Use new note", |p| choose(p, Uuid::nil())));
                },
                Mode::Confirm => {
                    let q = b.prompt.as_ref()?;
                    let note = q.review.preview();
                    rows.push(text(format!(
                        "Append to {} · revision {}",
                        note.title, q.review.receipt.base
                    )));
                    if q.graph.is_some() {
                        rows.push(text(format!(
                            "Then add to Map: {} cites {}",
                            note.address(),
                            q.source.url()
                        )))
                    }
                    for quote in &q.source.quotes {
                        rows.push(Box::new(el("p", quote.review()).attr("class", "source")))
                    }
                    rows.push(action(
                        if q.graph.is_some() {
                            "Confirm clip and link"
                        } else {
                            "Confirm clip"
                        },
                        confirm,
                    ));
                    if !o.notes().is_empty() {
                        rows.push(action("Change destination", |p| {
                            p.personal.book.prompt = None;
                            p.personal.book.mode = Mode::Choose;
                            Ok(())
                        }))
                    }
                },
            }
        }
    }
    Some(Box::new(
        el("section", rows)
            .attr("role", "dialog")
            .attr("aria-label", "Local Knot notebook")
            .attr("class", "browser-notebook"),
    ))
}
