use super::*;
use chirograph::document::{Edition, Part};
use kernel::graph::{Graph, apply};

fn repeated() -> Reading {
    let mut r = Reading::new(Edition::new("local", "graph://doc", "1", "graph"));
    r.push(None, Part::new("root", "collection", "Collection"));
    r.push(Some("root"), Part::new("f", "figure", "Figure"));
    r.connect("root", "f", "includes");
    r.connect("f", "root", "includes");
    r
}

// Exercise the resumed walk, not just the first screen. A fresh projection
// gets the persisted arrangement and current window, never the old cursors.
#[test]
fn incremental_windows_match_a_fresh_read_after_edits_and_replacement() {
    let mut doc = repeated();
    for i in 0..96 {
        doc.push(
            Some("root"),
            Part::new(format!("cell{i}"), "cell", format!("Value {i}")),
        );
        if i % 4 == 0 {
            doc.connect("root", "f", "includes");
        }
    }
    let mut view = View::default();
    let id = Uuid::new_v4();
    view.install(id, doc.clone()).unwrap();
    let area = BoardRect::new(250., 30., 315., 400.);
    let check = |map: &mut DocumentMap| {
        map.project(area);
        let mut fresh = DocumentMap::new(Arc::new(map.reading().clone()), 0).unwrap();
        fresh.arrangement =
            serde_json::from_value(serde_json::to_value(&map.arrangement).unwrap()).unwrap();
        fresh.offset = map.offset;
        fresh.page_size = map.page_size;
        fresh.depth_limit = map.depth_limit;
        fresh.project(area);
        assert_eq!(map.has_more, fresh.has_more);
        assert_eq!(map.rows.len(), fresh.rows.len());
        for (a, b) in map.rows.iter().zip(&fresh.rows) {
            assert_eq!(
                (&a.target, &a.place, &a.label),
                (&b.target, &b.place, &b.label)
            );
            assert_eq!(
                (a.open, a.nested, a.recursive),
                (b.open, b.nested, b.recursive)
            );
            assert_eq!(a.rect, b.rect);
            let hit = |m: &DocumentMap| {
                m.hit(a.rect.x + 2., a.rect.y + 2.)
                    .map(|o| (o.target, o.place))
            };
            assert_eq!(hit(map), hit(&fresh));
        }
    };
    let map = view.maps.get_mut(&id).unwrap();
    map.page_size = 7;
    check(map);
    let figure = map.offer(&map.rows[2]);
    assert!(map.toggle(&figure));
    check(map);
    for _ in 0..9 {
        map.page(true);
        check(map);
    }
    map.page(false);
    check(map);
    map.page_size = 11;
    check(map);
    let at = map.offer(&map.rows[3]);
    assert!(map.open_context(&at));
    check(map);
    map.arrangement.mixed = true;
    let at = map.offer(&map.rows[3]);
    assert_eq!(map.release(&at, 85., 120., true), DropResult::Move);
    check(map);
    for filter in ["value 1", "figure", "missing", ""] {
        map.filter(filter.into());
        check(map);
        map.page(true);
        check(map);
    }
    map.depth_limit = 1;
    check(map);
    let last = map.offer(&map.rows[0]);
    doc.edition.revision = "2".into();
    doc.edges.remove(1);
    doc.parts[1].label = "Changed figure".into();
    view.install(id, doc).unwrap();
    let replacement = view.maps.get_mut(&id).unwrap();
    check(replacement);
    assert!(!replacement.current(&last));
    assert!(!replacement.current(&figure));
}

#[test]
fn two_views_reflow_uses_notes_and_retired_actions() {
    let member = Uuid::new_v4();
    let mut graph = Graph::new();
    apply::add_node(
        &mut graph,
        Some(member),
        "graph://doc".into(),
        Default::default(),
    );
    let mut views = Views::default();
    let a = PaneId(31);
    let b = PaneId(32);
    let bounds = BoardRect::new(30., 50., 230., 250.);
    for pane in [a, b] {
        let v = views.get(pane);
        v.install(member, repeated()).unwrap();
        v.maps.get_mut(&member).unwrap().project(bounds);
    }
    let v = views.get(b);
    v.command(member, "Mix");
    let map = &v.maps[&member];
    let parent = map.offer(&map.rows[0]);
    let second = map.offer(&map.rows[2]);
    let part = map.target(&second, false).unwrap();
    let one = map.target(&second, true).unwrap();
    assert_ne!(part, one);
    for (t, label) in [(&part, "every"), (&one, "second")] {
        let facets =
            associations::edit(&graph, v, member, Job::Note(t.clone(), label.into())).unwrap();
        facets.apply(&mut graph).unwrap();
    }
    for offer in [parent, second] {
        let map = v.maps.get_mut(&member).unwrap();
        let current = map.offer(map.rows.iter().find(|r| r.place == offer.place).unwrap());
        assert!(map.open_context(&current));
        map.project(bounds);
    }
    assert_eq!(v.maps[&member].context_cards().count(), 2);
    assert!(v.maps[&member].arrangement.mixed);
    assert!(!views.get(a).maps[&member].arrangement.mixed);
    for pane in [a, b] {
        let records = associations::list(&graph, member).unwrap();
        let v = views.get(pane);
        v.show_associations(member, &records);
        for i in 0..4 {
            v.command(member, "Mark");
            let map = v.maps.get_mut(&member).unwrap();
            map.project(BoardRect::new(40. * i as f32, 10., 260., 240.));
            for n in 1..=2 {
                let row = &map.rows[n];
                let offer = map.hit(row.rect.x + 3., row.rect.y + 3.).unwrap();
                assert_eq!(map.target(&offer, false), Some(part.clone()));
                let labels = associations::at(v.annotations.get(&member), &part, &offer.place.path)
                    .collect::<Vec<_>>();
                assert_eq!(labels.len(), n);
                assert!(labels[0].ends_with("every"));
                if n == 2 {
                    assert!(labels[1].ends_with("second"));
                }
            }
        }
        let paths = views.commands(pane);
        assert!(views.perform(pane, &paths[2].0));
        assert!(!views.perform(pane, &paths[2].0));
        let v = views.get(pane);
        v.command(member, "Close");
        assert!(!v.maps.contains_key(&member));
        v.install(member, repeated()).unwrap();
        v.maps.get_mut(&member).unwrap().project(bounds);
        assert!(!views.perform(pane, &paths[2].0));
    }
    let mut removed = repeated();
    removed.edges.remove(1);
    removed.edition.revision = "2".into();
    assert!(!removed.contains(&one));
    let facets = associations::edit(&graph, views.get(a), member, Job::Undo(member)).unwrap();
    facets.apply(&mut graph).unwrap();
    assert_eq!(associations::list(&graph, member).unwrap().len(), 1);
}
#[test]
fn cycle_before_parent_and_mixed_action_preflight() {
    let id = Uuid::new_v4();
    let mut v = View::default();
    let mut doc = repeated();
    let mut text = Part::new("word", "text", "Word");
    text.text = Some("word".into());
    doc.push(Some("root"), text);
    doc.connect("f", "f", "includes");
    doc.edges.rotate_right(1);
    let figure = Target::part(&doc.edition, "f");
    let word = Target::part(&doc.edition, "word");
    v.install(id, doc).unwrap();
    v.reveal(id, &figure).unwrap();
    v.add_target(word).unwrap();
    v.command(id, "Copy");
    assert!(v.status.contains("1/2 eligible"));
    assert!(v.jobs.is_empty());
    v.submit("Limits", "3 2 3").unwrap();
    v.command(id, "Close");
    assert!(v.maps[&id].rows.is_empty());
    v.submit("Limits", "3 2 2").unwrap();
    assert!(!v.maps.contains_key(&id));
    assert!(v.submit("Limits", "0 0 0").is_err());
}
