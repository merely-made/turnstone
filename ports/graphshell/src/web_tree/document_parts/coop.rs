//! Only selections scoped by the admitted owner enter the invited view.
//! Local focus, preview edits, and cancellation never emit room commands.
use super::*;
mod assets;
mod copies;
use crate::web_rtc_link::temporary;
use chirograph::document::{Edition, Part, Reading};
pub(in crate::web_tree) use copies::poll;
use graphshell_client::{
    RemoteSession,
    remote::parts::{
        Action, Anchor, Approval, Key as ItemKey, Mode, Person, Preview, Relation, Room, Selection,
        Terms,
    },
};
use std::collections::BTreeSet;

pub(super) fn selection(items: &[Pick], credit: &str) -> Result<Selection, String> {
    let mut reading = Reading::new(Edition::new(
        "selection",
        Uuid::new_v4().to_string(),
        "1",
        "selection-set/1",
    ));
    let mut assets = std::collections::BTreeMap::new();
    for (i, (_, _, bytes, mime)) in items.iter().enumerate() {
        let mut part = Part::new(format!("part-{i}"), "selection", format!("Part {}", i + 1));
        if mime.starts_with("text/") {
            part.text = Some(String::from_utf8(bytes.clone()).map_err(|_| "Malformed text")?);
        } else {
            let name = format!("asset-{i}");
            part.kind = (*mime).to_string();
            part.assets.push(name.clone());
            if *mime == "audio/wav" {
                let (end, rate) = turnstone::document_parts::media::duration(bytes)?;
                part.selectors
                    .push(turnstone::document_parts::Selector::Time {
                        track: name.clone(),
                        start: 0,
                        end,
                        rate,
                    });
            }
            assets.insert(name, bytes.clone());
        }
        reading.push(None, part);
    }
    let draft = Selection {
        reading,
        credit: credit.into(),
        assets,
    };
    draft.validate()?;
    Ok(draft)
}
struct Draft {
    approved: Selection,
    saved: Rc<Cell<bool>>,
    terms: Terms,
    audience: BTreeSet<Person>,
    preview: Option<Preview>,
    replaces: Option<ItemKey>,
}
#[derive(Default)]
pub(in crate::web_tree) struct Panel {
    draft: Option<Draft>,
    status: String,
    media: Option<assets::Media>,
    opened: Option<(ItemKey, Selection)>,
    picked: Vec<Anchor>,
    following: Option<Person>,
    copies: copies::State,
}
impl Panel {
    pub(super) fn stage(&mut self, approved: Selection, saved: Rc<Cell<bool>>) {
        self.draft = Some(Draft {
            approved,
            saved,
            terms: Terms {
                mode: Mode::Live,
                point: false,
                retain: false,
                export: false,
            },
            audience: Default::default(),
            preview: None,
            replaces: None,
        });
        self.status = "Review in Document Co-op. Saving a private clip.".into();
    }
}
fn short(p: Person) -> String {
    p[..6].iter().map(|b| format!("{b:02x}")).collect()
}
fn action(
    label: impl Into<String>,
    f: impl Fn(&mut Panel, &mut RemoteSession) -> Result<(), String> + 'static,
) -> Child {
    Box::new(cambium::button(
        label.into(),
        move |page: &mut TreePage, _| {
            let mut remote = page.shared.remote.borrow_mut();
            let mut panel = page.shared.contributions.borrow_mut();
            let result = if let Some(live) = &mut remote.live {
                let result = f(&mut panel, &mut live.session);
                live.flush();
                result
            } else {
                Err("Open an admitted invitation first".into())
            };
            panel.status = result.err().unwrap_or_default();
            page.shared.dirty.set(true);
        },
    ))
}
fn room(s: &RemoteSession) -> Result<&Room, String> {
    s.part_view()
        .ok_or_else(|| "Reconnect and check the current audience".into())
}
fn send(s: &mut RemoteSession, a: Action) -> Result<(), String> {
    let command = room(s)?.part_command(a)?;
    s.send_parts(command)
}
fn note(value: impl Into<String>) -> Child {
    Box::new(el("p", value.into()).attr("role", "status"))
}
fn controls(panel: &Panel, room: &Room, out: &mut Vec<Child>) {
    let Some(d) = &panel.draft else { return };
    let view = &room.parts;
    out.push(note(format!(
        "Credit: {} · {:?} · {} selected",
        d.approved.credit,
        d.terms.mode,
        d.approved.reading.parts.len()
    )));
    for p in &d.approved.reading.parts {
        out.push(note(p.text.clone().unwrap_or_else(|| p.label.clone())));
        assets::buttons(out, p, None);
    }
    if d.terms.mode == Mode::Deposit {
        out.push(note(if temporary::temporary(){
            "Deposit stays with the owner. Losing this guest ends live delivery and freezes earlier audiences. Attribution stays. Exports cannot be recalled."
        }else{"Deposit stays with the owner. Already exported copies cannot be recalled."}));
    } else {
        out.push(note("Live: serve only this revision while connected."))
    }
    out.push(note(format!(
        "Host {} and contributor {} included",
        short(view.owner),
        short(view.actor)
    )));
    for member in &view.participants {
        let p = member.person;
        if p == view.actor || p == view.owner {
            continue;
        }
        let label = if d.audience.contains(&p) {
            "Remove"
        } else {
            "Include"
        };
        out.push(action(format!("{label} {}", short(p)), move |panel, _| {
            let d = panel.draft.as_mut().ok_or("No preview")?;
            d.preview = None;
            if !d.audience.remove(&p) {
                d.audience.insert(p);
            }
            Ok(())
        }));
    }
    for (name, enabled) in [
        ("Deposit", d.terms.mode == Mode::Deposit),
        ("Point", d.terms.point),
        ("Keep", d.terms.retain),
        ("Export", d.terms.export),
    ] {
        out.push(action(
            format!("{}: {}", name, if enabled { "on" } else { "off" }),
            move |panel, _| {
                let d = panel.draft.as_mut().ok_or("No preview")?;
                d.preview = None;
                match name {
                    "Deposit" => d.terms.mode = if enabled { Mode::Live } else { Mode::Deposit },
                    "Point" => d.terms.point = !enabled,
                    "Keep" => d.terms.retain = !enabled,
                    _ => d.terms.export = !enabled,
                }
                Ok(())
            },
        ));
    }
    if d.preview.is_some() {
        out.push(action("Confirm contribution", |panel, session| {
            let d = panel.draft.as_mut().ok_or("No preview")?;
            let c = d
                .preview
                .take()
                .ok_or("Review again")?
                .confirm(self::room(session)?)?;
            session.send_parts(c)?;
            panel.draft = None;
            Ok(())
        }));
    } else {
        out.push(action("Review audience and terms", |panel, session| {
            let d = panel.draft.as_mut().ok_or("No draft")?;
            if !d.saved.get() {
                return Err("Check private storage before contributing".into());
            }
            let room = self::room(session)?;
            let mut audience = d.audience.clone();
            audience.extend([room.parts.actor, room.parts.owner]);
            d.preview = Some(room.preview(d.approved.clone(), d.terms, audience, d.replaces)?);
            Ok(())
        }));
    }
}
fn items(panel: &Panel, room: &Room, out: &mut Vec<Child>) {
    let v = &room.parts;
    let now = js_sys::Date::now() as u64;
    for item in &v.items {
        let key = item.key;
        out.push(note(format!(
            "{} · {} · {:?}{}{} · Keep {} / Export {}",
            item.credit,
            short(item.contributor),
            item.terms.mode,
            if item.newer {
                " · update available"
            } else {
                ""
            },
            if item.available { "" } else { " · offline" },
            v.can_retain(key),
            v.can_export(key)
        )));
        if item.available {
            out.push(action("Read approved selection", move |panel, s| {
                panel.opened = None;
                s.read_parts(key)
            }));
        }
        if item.contributor == v.actor {
            if panel.draft.is_some() {
                out.push(action("Review replacement", move |panel, _| {
                    let d = panel.draft.as_mut().ok_or("No draft")?;
                    d.replaces = Some(key);
                    d.preview = None;
                    Ok(())
                }));
            }
            out.push(action("Withdraw", move |_, s| {
                send(s, Action::Withdraw(key))
            }));
            for member in &v.participants {
                let person = member.person;
                if person == v.owner || person == v.actor {
                    continue;
                }
                let Some(audience) = &item.audience else {
                    continue;
                };
                let allow = !audience.contains(&person);
                out.push(action(
                    format!(
                        "{} {} · this revision",
                        if allow { "Approve" } else { "Remove" },
                        short(person)
                    ),
                    move |_, s| send(s, Action::Approve(vec![Approval { key, person, allow }])),
                ));
            }
        }
    }

    if let Some((key, selection)) = &panel.opened
        && v.item(*key).is_ok_and(|i| i.available)
    {
        let offset = copies::buttons(panel, room, *key, selection.reading.parts.len(), out);
        for p in selection.reading.parts.iter().skip(offset).take(64) {
            assets::buttons(out, p, Some(*key));
            let anchor = Anchor {
                key: *key,
                target: Target::part(&selection.reading.edition, &p.id),
            };
            let chosen = panel.picked.contains(&anchor);
            let pointed = v
                .points
                .iter()
                .any(|pt| pt.expires > now && pt.anchor == anchor);
            let title = format!(
                "{}{}{}",
                if pointed { "➜ " } else { "" },
                if chosen { "✓ " } else { "" },
                p.text.as_deref().unwrap_or(&p.label)
            );
            out.push(action(title, move |panel, s| {
                room_check(s, anchor.key)?;
                if let Some(at) = panel.picked.iter().position(|a| a == &anchor) {
                    panel.picked.remove(at);
                } else {
                    panel.picked.push(anchor.clone());
                }
                Ok(())
            }));
        }
    }
    if let Some(anchor) = panel.picked.last()
        && v.can_point(anchor.key)
    {
        let a = anchor.clone();
        out.push(action("Point", move |_, s| {
            send(
                s,
                Action::Point {
                    anchor: a.clone(),
                    expires: js_sys::Date::now() as u64 + 15_000,
                },
            )
        }));
        out.push(action("Stop pointing", |_, s| {
            send(s, Action::StopPointing)
        }));
    }
    if panel.following.is_some() {
        out.push(action("Stop following", |panel, _| {
            panel.following = None;
            Ok(())
        }));
    }
    if v.permissions.arrange && !panel.picked.is_empty() {
        out.push(action("Arrange selected in a row", |p, s| {
            let position = (0..p.picked.len()).map(|i| [i as i64 * 180, 0]).collect();
            send(
                s,
                Action::Associate {
                    anchors: p.picked.clone(),
                    kind: Relation::Arrangement(position),
                },
            )
        }));
    }
    for pt in v.points.iter().filter(|pt| pt.expires > now) {
        let actor = pt.actor;
        let key = pt.anchor.key;
        out.push(action(
            format!(
                "{} · {} points to {}",
                if panel.following == Some(actor) {
                    "Stop following"
                } else {
                    "Follow"
                },
                short(actor),
                pt.anchor.target.part
            ),
            move |p, s| {
                if p.following == Some(actor) {
                    p.following = None;
                    return Ok(());
                }
                room_check(s, key)?;
                p.following = Some(actor);
                Ok(())
            },
        ));
    }
    for a in &v.associations {
        out.push(note(format!(
            "{} · {:?} · {}",
            short(a.actor),
            a.kind,
            a.anchors
                .iter()
                .map(|a| a.target.part.clone())
                .collect::<Vec<_>>()
                .join(" → ")
        )));
        if a.actor == v.actor {
            let id = a.id;
            out.push(action("Undo mine", move |_, s| send(s, Action::Undo(id))));
        }
    }
    if v.permissions.annotate && !panel.picked.is_empty() {
        if panel.picked.len() == 2 {
            out.push(action("Link selections", |p, s| {
                send(
                    s,
                    Action::Associate {
                        anchors: p.picked.clone(),
                        kind: Relation::Link("related".into()),
                    },
                )
            }));
        }
        for name in ["Annotate", "Tag", "Group"] {
            out.push(action(name, move |p, s| {
                let Some(text) = crate::window()?
                    .prompt_with_message(name)
                    .map_err(|_| "Input unavailable")?
                    .filter(|s| !s.trim().is_empty())
                else {
                    return Ok(());
                };
                let kind = match name {
                    "Tag" => Relation::Tag(text),
                    "Group" => Relation::Group(text),
                    _ => Relation::Annotation(text),
                };
                send(
                    s,
                    Action::Associate {
                        anchors: p.picked.clone(),
                        kind,
                    },
                )
            }))
        }
    }
}
fn room_check(s: &RemoteSession, key: ItemKey) -> Result<(), String> {
    room(s)?.parts.item(key).and_then(|i| {
        if i.available {
            Ok(())
        } else {
            Err("Unavailable".into())
        }
    })
}
fn open_invitation(shared: Rc<Shared>) {
    let start = || -> Result<_, String> {
        let window = crate::window()?;
        let hash = window.location().hash().unwrap_or_default();
        let link = if hash.starts_with("#document-coop=") {
            hash
        } else {
            window
                .prompt_with_message("Paste the Document Co-op invitation")
                .map_err(|_| "Input unavailable")?
                .ok_or("Cancelled")?
        };
        let (_, fragment) = link.split_once('#').ok_or("Missing invitation fragment")?;
        let params =
            web_sys::UrlSearchParams::new_with_str(fragment).map_err(|_| "Malformed invitation")?;
        let guest = match params.get("document-coop").as_deref() {
            Some("guest") => true,
            Some("resident") => false,
            _ => return Err("Unknown invitation type".into()),
        };
        let signal = params.get("signal").ok_or("Missing signal URL")?;
        let endpoint = web_sys::Url::new(&signal).map_err(|_| "Invalid signal URL")?;
        if endpoint.protocol() != "https:"
            && !(endpoint.protocol() == "http:"
                && matches!(
                    endpoint.hostname().as_str(),
                    "localhost" | "127.0.0.1" | "[::1]"
                ))
        {
            return Err("Use local or secure signaling".into());
        }
        if shared.remote.borrow().live.is_some() {
            return Err("Close the current connection first".into());
        }
        let invite = params
            .get("invite")
            .filter(|s| !s.trim().is_empty())
            .ok_or("Invitation missing")?;
        let keep=guest && window.confirm_with_message("Keep this temporary guest through reloads? This requests site storage persistence. The key stays in this tab and may be restored with it. Cancel for memory only.").unwrap_or(false);
        Ok((guest, keep, signal, invite))
    };
    match start() {
        Err(e) => shared.contributions.borrow_mut().status = e,
        Ok((guest, keep, signal, invite)) => wasm_bindgen_futures::spawn_local(async move {
            if guest {
                if let Err(e) = temporary::select(keep).await {
                    shared.contributions.borrow_mut().status = e;
                    return;
                }
            } else if temporary::temporary() {
                shared.contributions.borrow_mut().status =
                    "Forget temporary guest before using a resident".into();
                return;
            }
            crate::web_rtc_link::connect_parts(shared.remote.clone(), signal, invite, guest);
        }),
    }
}
pub(in crate::web_tree) fn section(page: &TreePage) -> Child {
    let remote = page.shared.remote.borrow();
    let panel = page.shared.contributions.borrow();
    let mut out: Vec<Child> = vec![note("Document Co-op")];
    if remote.live.is_none() {
        out.push(Box::new(cambium::button(
            "Open invitation",
            |page: &mut TreePage, _| open_invitation(page.shared.clone()),
        )));
    } else {
        out.push(action("Check access", |_, s| s.negotiate_parts()));
    }
    out.push(note(temporary::label()));
    out.push(Box::new(cambium::button(
        "Forget guest",
        |p: &mut TreePage, _| {
            let mut remote = p.shared.remote.borrow_mut();
            let result = temporary::forget(&mut remote.live);
            let mut panel = p.shared.contributions.borrow_mut();
            *panel = Panel::default();
            panel.status = result.err().unwrap_or_default();
            p.shared.dirty.set(true);
        },
    )));
    if let Some(room) = remote.live.as_ref().and_then(|l| l.session.part_view()) {
        out.push(note(format!(
            "{} · signed in as {} · {} shared selections",
            room.graph,
            short(room.parts.actor),
            room.parts.items.len()
        )));
        controls(&panel, room, &mut out);
        items(&panel, room, &mut out);
    }
    if panel.draft.is_some() {
        out.push(Box::new(cambium::button(
            "Cancel · keep private",
            |p: &mut TreePage, _| p.shared.contributions.borrow_mut().draft = None,
        )));
    }
    out.push(note(panel.status.clone()));
    Box::new(
        el("section", out)
            .attr("class", "tools-section")
            .attr("aria-label", "Document Co-op"),
    )
}
