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
        graph.install_facets(facets).unwrap();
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
    graph.install_facets(facets).unwrap();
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
