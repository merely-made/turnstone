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

pub(super) fn selection(
    items: &[Pick],
    credit: &str,
    links: &[(usize, usize)],
) -> Result<Selection, String> {
    let mut reading = Reading::new(Edition::new(
        "selection",
        Uuid::new_v4().to_string(),
        "1",
        "selection-set/1",
    ));
    let mut assets = std::collections::BTreeMap::new();
    for (i, (_, target, bytes, mime)) in items.iter().enumerate() {
        let mut part = Part::new(format!("part-{i}"), "selection", format!("Part {}", i + 1));
        if mime.starts_with("text/") {
            part.text = Some(String::from_utf8(bytes.clone()).map_err(|_| "Malformed text")?);
        } else {
            let name = format!("asset-{i}");
            part.kind = (*mime).to_string();
            part.assets.push(name.clone());
            if *mime == "image/png" {
                part = part.role("figure");
                part.selectors
                    .push(turnstone::document_parts::media::image_region(bytes)?);
            } else if matches!(*mime, "audio/wav" | "video/webm") {
                let (end, rate) = turnstone::document_parts::media::segment_duration(target, mime, bytes)?;
                part = part.role("media-segment");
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
    for (from, to) in links {
        reading.connect(&format!("part-{from}"), &format!("part-{to}"), "link");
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
    approvals: Vec<Approval>,
    revealed: Option<Anchor>,
    query: String,
    matches: Option<Vec<usize>>,
    arrangement: Option<Uuid>,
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
        self.status = Self::SAVING.into();
    }
    const SAVING: &'static str = "Review in Document Co-op. Saving a private clip.";
    pub(super) fn finish_keep(&mut self, receipt: &Rc<Cell<bool>>) {
        if self.status == Self::SAVING
            && self.draft.as_ref().is_some_and(|draft| Rc::ptr_eq(&draft.saved, receipt))
        {
            self.status = if receipt.get() {
                "Kept privately. Review the selection, audience and terms before contributing."
            } else {
                "Private save failed. Check storage and try again before contributing."
            }.into();
        }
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
mod content;
mod review;
mod targets;
use content::items;
use review::controls;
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
    } else if let Some(live) = &remote.live {
        if live.session.mounted().is_some() && !live.session.is_closing() {
            out.push(action("Check access", |_, s| s.negotiate_parts()));
        } else {
            out.push(note(live.session.status().to_string()));
        }
    }
    out.push(note(temporary::label()));
    if temporary::temporary() || remote.live.is_none() {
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
    } else if remote
        .live
        .as_ref()
        .is_some_and(|l| l.session.part_view().is_some())
    {
        out.push(Box::new(cambium::button(
            "End resident session",
            |p: &mut TreePage, _| {
                let mut remote = p.shared.remote.borrow_mut();
                let mut panel = p.shared.contributions.borrow_mut();
                match crate::web_rtc_link::disconnect(&mut *remote) {
                    Ok(()) => {
                        remote.live.take();
                        *panel = Panel::default();
                    },
                    Err(error) => panel.status = error,
                }
                p.shared.dirty.set(true);
            },
        )));
    }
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
