//! Offer a single review to this specific open note. The local listener
//! never edits anything. It is dropped before the user reviews a quotation.
use super::*;
use crate::document_parts::citation::{
    Citation,
    pairing::{LIFETIME, MAX_WIRE, Ticket},
};
use crate::knot_authoring::{KnotClipStatus, KnotDocumentSession, KnotPair};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn response(socket: &mut TcpStream, code: &str) {
    let _ = write!(
        socket,
        "HTTP/1.1 {code}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: POST\r\nAccess-Control-Allow-Private-Network: true\r\nCache-Control: no-store\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
}
fn receive(socket: &mut TcpStream, ticket: &Ticket) -> Option<Citation> {
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    socket
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let host = socket.local_addr().ok()?.to_string();
    let mut input = BufReader::new(&mut *socket);
    let mut header = Read::by_ref(&mut input).take(8192);
    let mut lines = (&mut header).lines();
    let request = lines.next()?.ok()?;
    let mut length = None;
    let mut local = false;
    loop {
        let line = lines.next()?.ok()?;
        if line.is_empty() {
            break;
        }
        let (key, value) = line.split_once(':')?;
        match key.to_ascii_lowercase().as_str() {
            "host" if !local && value.trim() == host => local = true,
            "host" | "transfer-encoding" => return None,
            "content-length" if length.is_none() => {
                length = Some(value.trim().parse::<usize>().ok()?)
            },
            "content-length" => return None,
            _ => {},
        }
    }
    if !local {
        return None;
    }
    if request == "OPTIONS /insert/v1 HTTP/1.1" {
        response(socket, "204 No Content");
        return None;
    }
    if request != "POST /insert/v1 HTTP/1.1" || length? > MAX_WIRE {
        return None;
    }
    let mut bytes = vec![0; length?];
    input.read_exact(&mut bytes).ok()?;
    let quote = ticket.open(&bytes, now()).ok()?;
    response(socket, "202 Accepted");
    Some(quote)
}
fn listen(
    listener: TcpListener,
    ticket: &Ticket,
    alive: &AtomicBool,
    deadline: Instant,
) -> Option<Citation> {
    listener.set_nonblocking(true).ok()?;
    while alive.load(Ordering::Acquire) && Instant::now() < deadline {
        match listener.accept() {
            Ok((mut socket, peer)) if peer.ip().is_loopback() => {
                socket.set_nonblocking(false).ok()?;
                if let Some(quote) = receive(&mut socket, ticket) {
                    return Some(quote);
                }
            },
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            },
            Err(_) => return None,
        }
    }
    None
}
impl Shell {
    pub(super) fn poll_knot_citation(&mut self) {
        let crate::surface::FocusTarget::Content { node, appearance } = self.app.focus else {
            return;
        };
        let session = self.content_sessions.surface_session(node, appearance);
        let Some(citation) = self
            .content_sessions
            .session_mut(&session)
            .and_then(|s| s.as_any().downcast_mut::<KnotDocumentSession>())
            .and_then(KnotDocumentSession::take_part_citation)
        else {
            return;
        };
        if let Err(message) = self.reveal_knot_citation(node, &citation)
            && let Some(note) = self
                .content_sessions
                .session_mut(&session)
                .and_then(|s| s.as_any().downcast_mut::<KnotDocumentSession>())
        {
            note.citation_notice(format!("{message} · fixed quotation still available"));
            self.request_redraw();
        }
    }

    fn reveal_knot_citation(&mut self, note: Uuid, citation: &Citation) -> Result<(), String> {
        let pane = self
            .app
            .primary_graph_for_navigation(Some(note))
            .ok_or("Map closed")?;
        let graph = self.app.graph_for_pane(pane).ok_or("Map closed")?;
        self.member_address(graph, note)?;
        let t = &citation.target;
        let member = self
            .app
            .graph_runtimes
            .get(graph)
            .and_then(|runtime| runtime.canvas.graph().get_node_by_url(&t.edition.resource))
            .map(|(_, node)| node.id)
            .ok_or("Original not on this Map")?;
        if let Some(crate::retained_clip::ClipRequest::Read(id)) =
            crate::retained_clip::request(&t.edition.resource)?
        {
            self.act(crate::action::Action::SetWorkspaceMap(true));
            self.app.graph_pane_select_member(pane, member);
            return self.reopen_part_clip(pane, graph, member, id, Some(t.clone()));
        }
        // Never open a URL or reacquire the source in order to resolve a citation.
        let doc = self.document_reading(graph, member, t.edition.representation == "observed")?;
        if crate::document_parts::selected_text(&doc, t).as_ref() != Ok(&citation.text) {
            return Err("Original edition or selection unavailable".into());
        }
        self.app.graph_views.parts.get(pane).install(member, doc)?;
        self.restore_part_arrangement(pane, graph, member)?;
        self.app.graph_views.parts.get(pane).reveal(member, t)?;
        self.act(crate::action::Action::SetWorkspaceMap(true));
        self.app.graph_pane_select_member(pane, member);
        self.part_status(pane, format!("Fixed citation · {}", t.part));
        Ok(())
    }

    fn pair_handle(&self, pane: PaneId, graph: GraphId, id: Uuid) -> Result<KnotPair, String> {
        if self.app.graph_for_pane(pane) != Some(graph)
            || self.app.graph_pane_focused_member(pane) != Some(id)
        {
            return Err("Select the open Knot note on this Map".into());
        }
        let session = self
            .content_sessions
            .session(&id)
            .and_then(|s| s.as_any_ref().downcast_ref::<KnotDocumentSession>())
            .ok_or("Open an owned Knot note in Read, then use Pair on that note".to_string())?;
        session.pair_admission(&self.member_address(graph, id)?)
    }
    pub(super) fn pair_note(
        &mut self,
        pane: PaneId,
        graph: GraphId,
        id: Uuid,
    ) -> Result<(), String> {
        let editor = self.pair_handle(pane, graph, id)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let ticket = Ticket::new(
            listener.local_addr().map_err(|e| e.to_string())?.port(),
            now(),
        );
        let deadline = Instant::now() + Duration::from_secs(LIFETIME);
        if !self.copy_text(&ticket.code()) {
            return Err("Cannot copy the pairing invitation".into());
        }
        let (tx, rx) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        let stop = alive.clone();
        let proxy = self.proxy.clone();
        std::thread::Builder::new()
            .name("local citation review".into())
            .spawn(move || {
                let result = listen(listener, &ticket, &stop, deadline);
                let _ = tx.send(result);
                let _ = proxy.send_event(crate::shell::ShellEvent::ActorWake);
            })
            .map_err(|e| e.to_string())?;
        if let Some(old) = self.part_work.pairing.replace(alive.clone()) {
            old.store(false, Ordering::Release)
        }
        self.part_status(pane,format!("Copied one-use invitation for {} · 2 minutes · use Insert in this computer's browser",editor.target()));
        let mut offering = Some(editor);
        self.part_work.tasks.push(Box::new(move |shell| {
            let Some(editor) = offering.as_ref() else {
                return true;
            };
            if !alive.load(Ordering::Acquire) {
                return true;
            }
            if !shell
                .pair_handle(pane, graph, id)
                .is_ok_and(|h| editor.same_admission(&h))
            {
                alive.store(false, Ordering::Release);
                shell.part_status(pane, "Note changed · invitation cancelled");
                return true;
            }
            let quote = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => return false,
                Ok(Some(quote)) if Instant::now() < deadline => quote,
                _ => {
                    shell.part_status(pane, "Pairing expired or unavailable");
                    return true;
                },
            };
            let decision = rfd::MessageDialog::new()
                .set_title("Review private citation")
                .set_description(format!(
                    "Insert into {}?\n\n{}\n\nOnly this quotation and citation will be inserted.",
                    editor.target(),
                    quote.review()
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            let current = shell.pair_handle(pane, graph, id).ok();
            let result = offering.take().expect("one review").review(
                current.as_ref(),
                decision == rfd::MessageDialogResult::Yes,
                deadline,
                quote,
            );
            match result {
                Err(message) => shell.part_status(pane, message),
                Ok(handle) => {
                    shell.part_status(pane, format!("Saving quotation to {}", handle.target()));
                    let alive = alive.clone();
                    shell.part_work.tasks.push(Box::new(move |s| {
                        if !alive.load(Ordering::Acquire)
                            || s.app.graph_for_pane(pane) != Some(graph)
                            || s.app.graph_pane_focused_member(pane) != Some(id)
                        {
                            return true;
                        }
                        let message = match handle.status() {
                            KnotClipStatus::Ready | KnotClipStatus::Sending => return false,
                            KnotClipStatus::Saved => {
                                format!("Citation saved in {}", handle.target())
                            },
                            status => status.label(),
                        };
                        s.part_status(pane, message);
                        true
                    }));
                },
            }
            true
        }));
        Ok(())
    }
}
#[test]
fn a_loopback_invitation_can_deliver_only_one_proposal() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let ticket = Ticket::new(address.port(), now());
    let target = Target::part(
        &chirograph::document::Edition::new("reader", "file:///a", "1", "text"),
        "p",
    );
    let expected = Citation {
        target,
        text: "Δ".into(),
    };
    let data = ticket.seal(&expected).unwrap();
    let worker = std::thread::spawn(move || {
        listen(
            listener,
            &ticket,
            &AtomicBool::new(true),
            Instant::now() + Duration::from_secs(4),
        )
    });
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "POST /insert/v1 HTTP/1.1\r\nHost: {address}\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    )
    .unwrap();
    let mut status = String::new();
    stream.read_to_string(&mut status).unwrap();
    assert!(status.starts_with("HTTP/1.1 202"));
    assert_eq!(worker.join().unwrap(), Some(expected));
    assert!(TcpStream::connect(address).is_err());
}
