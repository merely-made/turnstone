use super::*;
use chirograph::{
    ContentHash, Revision, SceneEpoch,
    document::{Edition, Part},
};
use graphshell_client::remote::parts::{self, Item, Mode, Permissions, Terms};
#[test]
fn offline_note_is_not_replayed_or_offered_to_another_guest_or_revision() {
    let mut r = Reading::new(Edition::new("collection", "selection", "1", "document"));
    let mut p = Part::new("part", "passage", "Quote");
    p.text = Some("Quote".into());
    r.push(None, p);
    let target = Target::part(&r.edition, "part");
    let selection = Selection {
        reading: r.clone(),
        credit: "Approved".into(),
        assets: Default::default(),
    };
    let actor = [3; 32];
    let key = Key {
        item: Uuid::new_v4(),
        revision: Uuid::new_v4(),
    };
    let item = Item {
        key,
        contributor: [2; 32],
        credit: "Approved".into(),
        terms: Terms {
            mode: Mode::Deposit,
            point: false,
            retain: true,
            export: false,
        },
        resource: ContentHash([5; 32]),
        bytes: 5,
        available: true,
        newer: false,
        audience: None,
    };
    let mut room = Room {
        graph: Uuid::new_v4(),
        epoch: SceneEpoch(1),
        revision: Revision(2),
        parts: parts::View {
            version: 1,
            actor,
            owner: [1; 32],
            permissions: Permissions {
                annotate: true,
                retain: true,
                ..Default::default()
            },
            participants: vec![],
            items: vec![item],
            associations: vec![],
            points: vec![],
        },
    };
    let member = Uuid::new_v4();
    let mut graph = Graph::new();
    kernel::graph::apply::add_node(
        &mut graph,
        Some(member),
        "clip:private".into(),
        Default::default(),
    );
    let mut v = View::default();
    v.install(member, r).unwrap();
    let origin = Origin::new(&room, key, &selection).unwrap();
    let fields = origin.clone().attach(&graph, member).unwrap();
    ledger::restart(&mut graph, |g| fields.apply(g).unwrap());
    let fields = edit(&graph, &v, member, Job::Note(target, "My note".into())).unwrap();
    ledger::restart(&mut graph, |g| fields.apply(g).unwrap());
    let drafts = origin.drafts(&graph, &room, &selection).unwrap();
    assert_eq!(drafts.len(), 1);
    assert!(room.parts.associations.is_empty());
    let mut other = room.clone();
    other.parts.actor = [4; 32];
    assert!(origin.drafts(&graph, &other, &selection).is_err());
    let mut newer = room.clone();
    newer.parts.items[0].key.revision = Uuid::new_v4();
    assert!(origin.drafts(&graph, &newer, &selection).is_err());
    room.parts.permissions.annotate = false;
    assert!(origin.drafts(&graph, &room, &selection).is_err());
    room.parts.permissions.annotate = true;
    room.parts.associations.push(parts::Association {
        id: Uuid::new_v4(),
        actor,
        anchors: vec![drafts[0].0.clone()],
        kind: Relation::Annotation("My note".into()),
    });
    assert!(origin.drafts(&graph, &room, &selection).unwrap().is_empty());
}
