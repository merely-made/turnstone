use super::*;
use chirograph::document::{Edition, Part, Reading};
use coop::parts::{Item, Permissions, View};

fn selection() -> Selection {
    let mut reading = Reading::new(Edition::new("credit", "selection", "1", "text"));
    let mut p = Part::new("passage", "text/plain", "Passage");
    p.text = Some("Reviewed passage".into());
    reading.push(None, p);
    Selection {
        credit: "Approved source".into(),
        reading,
        assets: BTreeMap::new(),
    }
}

fn guest() -> (Panel, mpsc::Receiver<(u64, Command)>) {
    let view = View {
        version: 1,
        actor: [1; 32],
        owner: [0; 32],
        participants: vec![parts::Member {
            person: [1; 32],
            editor: true,
            permissions: Permissions::OWNER,
            expires: u64::MAX,
        }],
        permissions: Permissions::OWNER,
        items: vec![],
        associations: vec![],
        points: vec![],
    };
    Panel::test_guest(Data {
        graph: pandect::SessionId(uuid::Uuid::new_v4()),
        owner: coop::hex(&view.owner),
        guest: Some(coop::hex(&view.actor)),
        access: "editor".into(),
        epoch: scenotime::SceneEpoch(1),
        revision: scenotime::Revision(1),
        nodes: vec![],
        authors: vec![],
        relations: vec![],
        live: Default::default(),
        record_actions: vec![],
        parts: Some(view),
    })
}

#[test]
fn destination_review_is_local_until_confirmed_and_scoped_to_the_active_profile() {
    let (mut panel, commands) = guest();
    bring_selection(selection()).unwrap();
    assert!(
        bring_selection(selection()).is_err(),
        "the destination does not silently replace a pending clip"
    );
    assert!(panel.pending_clip());
    panel.cancel_pending_clip().unwrap();
    assert!(!panel.pending_clip());
    assert!(panel.bring(None).is_err());
    assert!(commands.try_recv().is_err());
    bring_selection(selection()).unwrap();
    panel.bring(None).unwrap();
    let reviewed = panel.documents.draft.as_ref().unwrap().publication();
    assert_eq!(
        reviewed.selection.reading.parts[0].text.as_deref(),
        Some("Reviewed passage")
    );
    assert_eq!(reviewed.audience, BTreeSet::from([[0; 32], [1; 32]]));
    panel.documents.draft = None;
    assert!(commands.try_recv().is_err(), "cancel is silent");
    panel.preview_parts(selection()).unwrap();
    panel.update.data.as_mut().unwrap().revision.0 += 1;
    assert!(panel.confirm().is_err());
    assert!(commands.try_recv().is_err());
    panel.preview_parts(selection()).unwrap();
    panel
        .revise(|draft| draft.terms.mode = Mode::Deposit)
        .unwrap();
    panel.confirm().unwrap();
    let (_, Command::Parts(cmd)) = commands.try_recv().unwrap() else {
        panic!("expected a contribution")
    };
    let Action::Publish(p) = cmd.action else {
        panic!("expected a publication")
    };
    assert_eq!(p.terms.mode, Mode::Deposit);
    assert_eq!(p.selection, selection());
    let (tx, _rx) = mpsc::channel();
    let reply = panel.documents.reply::<Selection>(tx).unwrap();
    bring_selection(selection()).unwrap();
    clear_pending();
    assert!(reply.send(Ok(selection())).is_err());
    let (mut next, _) = guest();
    assert!(next.bring(None).is_err());
    assert!(!panel.documents.current());
}

#[test]
fn expansion_and_ordinary_focus_send_nothing_and_do_not_create_graph_edits() {
    let (mut panel, commands) = guest();
    let key = Key {
        item: uuid::Uuid::new_v4(),
        revision: uuid::Uuid::new_v4(),
    };
    let body = selection();
    let data = panel.update.data.as_mut().unwrap();
    let view = data.parts.as_mut().unwrap();
    view.items.push(Item {
        key,
        contributor: [1; 32],
        credit: body.credit.clone(),
        terms: Terms {
            mode: Mode::Deposit,
            point: true,
            export: false,
            retain: true,
        },
        resource: chirograph::ContentHash::of(b"test"),
        bytes: 4,
        available: true,
        newer: false,
        audience: None,
    });
    assert_eq!(guest_reading(data, &panel.documents).0.graph.nodes.len(), 1);
    panel
        .documents
        .refresh(Some(data), Some((key, body.clone())));
    let (map, cards) = guest_reading(data, &panel.documents);
    assert!(data.nodes.is_empty());
    assert_eq!(map.graph.nodes.len(), 2);
    assert_eq!(map.graph.relations.len(), 1);
    assert!(cards.contains_key(&node(key, "passage")));
    assert!(cards.contains_key(&contribution(key)));
    assert!(!cards.contains_key(&key.item.to_string()));
    assert!(commands.try_recv().is_err());
    assert!(panel.documents.focused(data).is_none());
    let anchor = Anchor {
        key,
        target: chirograph::document::Target::part(&body.reading.edition, "passage"),
    };
    let arrangement = parts::Association {
        id: uuid::Uuid::new_v4(),
        actor: [0; 32],
        anchors: vec![anchor.clone()],
        kind: Relation::Arrangement(vec![[30, 70]]),
    };
    assert!(panel.documents.placements().is_empty());
    panel.documents.place(&arrangement).unwrap();
    assert_eq!(
        panel.documents.placements()[&node(key, "passage")],
        (0.3, 0.7)
    );
    panel.documents.unplace(arrangement.id);
    assert!(panel.documents.placements().is_empty());
    panel.documents.place(&arrangement).unwrap();
    data.parts.as_mut().unwrap().points.push(parts::Point {
        actor: [0; 32],
        anchor,
        expires: u64::MAX,
    });
    assert!(panel.documents.focused(data).is_none());
    panel.documents.attention.following = Some([0; 32]);
    assert_eq!(panel.documents.focused(data), Some(node(key, "passage")));
    panel.documents.attention.following = None;
    assert!(commands.try_recv().is_err());
    data.parts.as_mut().unwrap().items.clear();
    panel.documents.refresh(Some(data), None);
    assert!(panel.documents.open.is_empty());
    assert!(panel.documents.placements().is_empty());
}
#[test]
fn guest_projection_limits_visible_parts_and_searches_only_the_received_body() {
    let (mut panel, requests) = guest();
    let key = Key {
        item: uuid::Uuid::new_v4(),
        revision: uuid::Uuid::new_v4(),
    };
    let mut body = selection();
    body.reading.parts[0]
        .roles
        .push(chirograph::document::Role {
            name: "caption".into(),
            evidence: "Shared description".into(),
            inferred: true,
        });
    for i in 1..10000 {
        let mut p = Part::new(i.to_string(), "text/plain", format!("Item {i}"));
        p.text = Some(format!("Disclosed {i}"));
        body.reading.push(None, p);
    }
    panel.documents.open.insert(key, body);
    let docs = &mut panel.documents;
    assert_eq!(docs.visible(key, &docs.open[&key]).len(), 12);
    docs.page(key, true);
    assert_eq!(docs.visible(key, &docs.open[&key])[0].id, "12");
    docs.find(key, "Disclosed 9999", "4").unwrap();
    assert_eq!(docs.visible(key, &docs.open[&key])[0].id, "9999");
    docs.find(key, "Caption", "4").unwrap();
    assert_eq!(docs.visible(key, &docs.open[&key])[0].id, "passage");
    docs.find(key, "unapproved sibling", "4").unwrap();
    assert!(docs.visible(key, &docs.open[&key]).is_empty());
    docs.collapse(key);
    assert!(docs.windows.is_empty());
    assert!(requests.try_recv().is_err());
}

#[test]
fn retained_invitations_resume_offline_without_broadcast_and_retire_stale_replies() {
    clear_pending();
    let (mut panel, messages) = guest();
    panel.update.data = None;
    let scope = GuestScope {
        graph: uuid::Uuid::new_v4(),
        owner: [4; 32],
        recipient: [3; 32],
    };
    let key = Key {
        item: uuid::Uuid::new_v4(),
        revision: uuid::Uuid::new_v4(),
    };
    let id = eidetic::ManifestId(eidetic::Hash::of(b"scoped manifest"));
    panel.documents.bind_scope(Some(scope));
    let query = take_offline_index().unwrap();
    assert_eq!(query.scope, scope);
    query.reply.send(Ok(BTreeMap::from([(key, id)]))).unwrap();
    panel.drain();
    panel.documents.reopen(key).unwrap();
    let read = take_reopen().unwrap();
    assert_eq!(read.id, id);
    assert_eq!(read.origin, GuestClip { scope, key });
    read.reply.send(Ok(selection())).unwrap();
    panel.documents.local_dirty = false;
    panel.drain();
    assert_eq!(panel.documents.local, Some((key, selection())));
    panel.documents.reopen(key).unwrap();
    let late = take_reopen().unwrap();
    panel.documents.bind_scope(Some(GuestScope {
        recipient: [7; 32],
        ..scope
    }));
    assert!(late.reply.send(Ok(selection())).is_err());
    assert!(panel.documents.local.is_none());
    assert!(panel.documents.offline.is_empty());
    assert!(messages.try_recv().is_err());
    clear_pending();
}

#[test]
fn a_late_catalogue_cannot_resurrect_a_withdrawn_reading() {
    clear_pending();
    let (mut panel, _) = guest();
    let data = panel.update.data.as_ref().unwrap();
    let key = Key {
        item: uuid::Uuid::new_v4(),
        revision: uuid::Uuid::new_v4(),
    };
    let id = eidetic::ManifestId(eidetic::Hash::of(b"withdrawn"));
    panel.documents.refresh(Some(data), None);
    let query = take_offline_index().unwrap();
    query.reply.send(Ok(BTreeMap::from([(key, id)]))).unwrap();
    panel.drain();
    assert!(panel.documents.offline.is_empty());
    assert!(panel.documents.reopen(key).is_err());
    clear_pending();
}

#[test]
fn a_private_offline_point_stays_local_and_a_draft_needs_the_original_actor_and_revision() {
    let (mut panel, messages) = guest();
    let mut data = panel.update.data.take().unwrap();
    let view = data.parts.as_mut().unwrap();
    let scope = GuestScope {
        graph: *data.graph.as_uuid(),
        owner: view.owner,
        recipient: view.actor,
    };
    let key = Key {
        item: uuid::Uuid::new_v4(),
        revision: uuid::Uuid::new_v4(),
    };
    let mut body = selection();
    for n in 0..DocumentPanel::OFFLINE_PAGE {
        body.reading.push(
            None,
            Part::new(format!("approved-{n}"), "label", "Approved"),
        );
    }
    let end = body.reading.parts.last().unwrap().id.clone();
    body.reading.connect("passage", &end, "link");
    let link = body
        .reading
        .edges
        .iter()
        .find(|e| e.kind == "link")
        .unwrap();
    let target = Anchor {
        key,
        target: chirograph::document::Target::part(&body.reading.edition, &link.to),
    };
    view.items.push(Item {
        key,
        contributor: scope.owner,
        credit: body.credit.clone(),
        terms: Terms {
            mode: Mode::Deposit,
            point: false,
            export: false,
            retain: true,
        },
        resource: chirograph::ContentHash::of(b"test"),
        bytes: 4,
        available: true,
        newer: false,
        audience: None,
    });
    panel.documents.bind_scope(Some(scope));
    panel.documents.local = Some((key, body));
    panel.documents.local_point(target.clone()).unwrap();
    assert_eq!(panel.documents.local_page, DocumentPanel::OFFLINE_PAGE);
    let mut foreign = target.clone();
    foreign.target.part = "not-selected".into();
    assert!(panel.documents.local_point(foreign).is_err());
    panel
        .documents
        .local_draft(target.clone(), "Read again")
        .unwrap();
    assert_eq!(
        panel.documents.annotation.as_ref().unwrap().origin,
        GuestClip { scope, key }
    );
    assert!(panel.submit_offline_draft().is_err());
    assert!(messages.try_recv().is_err());
    for case in 0..5 {
        let mut wrong = data.clone();
        let view = wrong.parts.as_mut().unwrap();
        match case {
            0 => view.actor = [3; 32],
            1 => view.permissions.annotate = false,
            2 => view.items[0].key.revision = uuid::Uuid::new_v4(),
            3 => view.items[0].available = false,
            _ => view.items[0].terms.retain = false,
        }
        panel.update.data = Some(wrong);
        assert!(panel.submit_offline_draft().is_err());
        assert!(messages.try_recv().is_err());
    }
    panel.update.data = Some(data);
    panel.documents.refresh(panel.update.data.as_ref(), None);
    assert!(
        messages.try_recv().is_err(),
        "Reconnection must not send the draft"
    );
    panel.submit_offline_draft().unwrap();
    let (_, Command::Parts(cmd)) = messages.try_recv().unwrap() else {
        panic!("expected a document action")
    };
    assert_eq!(
        cmd.action,
        Action::Associate {
            anchors: vec![target],
            kind: Relation::Annotation("Read again".into())
        }
    );
    panel.update.authorized = Some(cmd.request);
    panel.documents.acknowledge(&mut panel.update);
    assert!(panel.documents.annotation.is_none());
    assert!(messages.try_recv().is_err());
    clear_pending();
}
