//! Only an acknowledgement of this exact request authorizes a copy.
//! Stage and complete separately so download is still a user gesture.
use super::*;
use crate::web_tree::reading;

const WINDOW: usize = 64;

#[derive(Default)]
pub(super) struct State {
    saving: Option<Rc<RefCell<Option<Result<(), String>>>>>,
    scope: Option<(Uuid, Person, Person)>,
    pending: Option<(Uuid, ItemKey, bool)>,
    download: Option<(f64, reading::DownloadUrl)>,
    last_point: Option<Anchor>,
    offset: usize,
}
impl Panel {
    fn clear_room(&mut self) {
        self.opened = None;
        self.media = None;
        self.picked.clear();
        self.following = None;
        self.copies = State::default();
        if let Some(d) = &mut self.draft {
            d.preview = None;
            d.audience.clear();
            d.replaces = None;
        }
    }
    fn save(&mut self, s: &mut RemoteSession, page: &mut TreePage) -> Result<(), String> {
        let ack = s
            .take_part_acknowledgement()
            .ok_or("Waiting for permission or refused")?;
        let (expected, key, export) = self
            .copies
            .pending
            .take()
            .ok_or("Request permission again")?;
        room_check(s, key)?;
        let v = &room(s)?.parts;
        if expected != ack
            || !(if export {
                v.can_export(key)
            } else {
                v.can_retain(key)
            })
        {
            return Err("Grant or contribution changed".into());
        }
        let (_, data) = self
            .opened
            .as_ref()
            .filter(|(k, _)| *k == key)
            .ok_or("Reopen the approved selection")?;
        data.validate()?;
        if export {
            let file = mere_document_lanes::retained_clip::ClipExport {
                filename: format!("selection-{}.json", key.revision),
                bytes: serde_json::to_vec(data).map_err(|e| e.to_string())?,
            };
            let url = reading::download_as(file, "application/json")?;
            self.copies.download = Some((js_sys::Date::now() + 60000., url));
            self.status = "Approved selection sent to browser downloads".into();
        } else {
            if self.copies.saving.is_some() {
                return Err("A private save is still pending".into());
            }
            let status = page
                .product
                .as_mut()
                .ok_or("No personal graph")?
                .keep_contribution(data.clone())?;
            self.copies.saving = Some(status);
            self.status = "Saving approved selection privately".into();
        }
        Ok(())
    }
}

pub(super) fn buttons(
    panel: &Panel,
    room: &Room,
    key: ItemKey,
    count: usize,
    out: &mut Vec<Child>,
) -> usize {
    let v = &room.parts;
    for (export, label, allowed) in [
        (false, "Keep", v.can_retain(key)),
        (true, "Export", v.can_export(key)),
    ] {
        if allowed {
            out.push(action(format!("Request {label}"), move |p, s| {
                room_check(s, key)?;
                let command = self::room(s)?.part_command(Action::Authorize { key, export })?;
                let request = command.request;
                s.send_parts(command)?;
                p.copies.pending = Some((request, key, export));
                Ok(())
            }));
            if panel
                .copies
                .pending
                .is_some_and(|(_, k, e)| k == key && e == export)
            {
                out.push(Box::new(cambium::button(
                    format!("Finish {label}"),
                    move |page: &mut TreePage, _| {
                        let shared = page.shared.clone();
                        let mut remote = shared.remote.borrow_mut();
                        let mut state = shared.contributions.borrow_mut();
                        if let Some(live) = &mut remote.live
                            && let Err(e) = state.save(&mut live.session, page)
                        {
                            state.status = e;
                        }
                        shared.dirty.set(true);
                    },
                )));
            }
        }
    }
    let offset = panel.copies.offset;
    for (name, at, show) in [
        ("Previous parts", offset.saturating_sub(WINDOW), offset > 0),
        ("Next parts", offset + WINDOW, offset + WINDOW < count),
    ] {
        if show {
            out.push(action(name, move |p, _| {
                p.copies.offset = at;
                Ok(())
            }));
        }
    }
    offset
}

pub(in crate::web_tree) fn poll(shared: &Shared) {
    let mut remote = shared.remote.borrow_mut();
    let mut p = shared.contributions.borrow_mut();
    let completed = p.copies.saving.as_ref().and_then(|s| s.borrow_mut().take());
    if let Some(result) = completed {
        p.copies.saving = None;
        p.status = match result {
            Ok(()) => "Approved selection saved privately".into(),
            Err(reason) => format!("Private save failed · {reason}"),
        };
        shared.dirty.set(true);
    }
    super::assets::retire(&mut p);
    let now = js_sys::Date::now();
    if p.copies
        .download
        .as_ref()
        .is_some_and(|(expires, _)| *expires < now)
    {
        p.copies.download = None;
    }
    let live = remote.live.as_mut();
    let scope = live
        .as_ref()
        .and_then(|l| l.session.part_view())
        .map(|r| (r.graph, r.parts.owner, r.parts.actor));
    if p.copies.scope != scope {
        p.clear_room();
        p.copies.scope = scope;
        shared.dirty.set(true);
    }
    let Some(live) = live else { return };
    let s = &mut live.session;
    if let Some(open) = s.take_part_reading() {
        p.opened = Some(open);
        p.copies.offset = 0;
        shared.dirty.set(true);
    }
    let Some(r) = s.part_view() else { return };
    p.picked
        .retain(|a| r.parts.item(a.key).is_ok_and(|i| i.available));
    if p.opened
        .as_ref()
        .is_some_and(|(key, _)| room_check(s, *key).is_err())
    {
        p.opened = None;
        p.copies.pending = None;
        shared.dirty.set(true);
    }
    let point = r
        .parts
        .points
        .iter()
        .find(|pt| Some(pt.actor) == p.following && pt.expires > now as u64)
        .map(|pt| pt.anchor.clone());
    if point != p.copies.last_point {
        if let Some(a) = &point
            && p.opened.as_ref().is_none_or(|(k, _)| *k != a.key)
        {
            if s.in_flight() {
                return;
            }
            if let Err(e) = s.read_parts(a.key) {
                p.status = e;
            }
            live.flush();
        }
        p.copies.last_point = point;
        shared.dirty.set(true);
    }
    if let Some(a) = &p.copies.last_point
        && let Some((key, reading)) = &p.opened
        && *key == a.key
        && let Some(i) = reading
            .reading
            .parts
            .iter()
            .position(|x| x.id == a.target.part)
        && p.copies.offset != i / WINDOW * WINDOW
    {
        p.copies.offset = i / WINDOW * WINDOW;
        shared.dirty.set(true);
    }
}
