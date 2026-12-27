use super::*;
use chirograph::document::{Edition, Part};

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn document_parts_in_the_actual_map_frame() {
    check_map_frame(false);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "release scale table on the same settled layout as the whole-Map gate"]
fn document_parts_in_the_actual_map_frame_settled() {
    check_map_frame(true);
}

#[cfg(not(target_arch = "wasm32"))]
fn check_map_frame(settled: bool) {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::app::App::test_stub_at(dir.path().to_owned());
    app.viewport = (1280., 800.);
    let n = std::env::var("TURNSTONE_PART_MAP_PAGES")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(3)
        .max(1);
    let graph = crate::app::scale_tests::linked_graph(n, 3);
    app.graph_runtimes.set_graph(graph);
    app.bind_behavior_journal().unwrap();
    let pane = app.default_graph_pane();
    let id = Uuid::from_u128(0x5ca1_e000);
    app.graph_pane_select_member(pane, id);
    if settled {
        app.with_graph_pane(pane, |canvas| {
            let places = crate::app::scale_tests::grid_positions(canvas.graph());
            canvas.resize(1280, 800);
            canvas.set_physics_paused(true);
            canvas.land_paused_positions(&places);
            canvas.set_physics_paused(false);
            canvas.park_physics();
            canvas.fit_visible();
        })
        .expect("Map");
    }
    let frame = |app: &mut crate::app::App| {
        let at = Instant::now();
        let _ = std::hint::black_box(app.graph_pane_frame(pane, 1280, 800).expect("Map"));
        at.elapsed()
    };
    frame(&mut app);
    let mut closed = (0..7).map(|_| frame(&mut app)).collect::<Vec<_>>();
    closed.sort_unstable();
    let baseline = closed[3];
    for size in [10_000, 100_000] {
        let mut reading = Reading::new(Edition::new(
            "turnstone",
            "https://data0.example/item/0",
            size.to_string(),
            "table",
        ));
        reading.push(None, Part::new("root", "table", "Data"));
        for i in 1..size {
            reading.push(
                Some("root"),
                Part::new(format!("r{i}"), "row", format!("Row {i}")),
            );
        }
        let cold = Instant::now();
        let view = app.graph_views.parts.get(pane);
        view.install(id, reading).unwrap();
        frame(&mut app);
        let elapsed = cold.elapsed();
        let mut times = (0..7).map(|_| frame(&mut app)).collect::<Vec<_>>();
        times.sort_unstable();
        // Attribute parts separately without subtracting noisy full-frame
        // samples. Use the same live canvas, selection, and actual paint path.
        let mut parts = app.graph_views.parts.take(pane);
        let layer = app
            .with_graph_pane(pane, |canvas| {
                let mut samples = [std::time::Duration::ZERO; 21];
                for sample in &mut samples {
                    let mut scene = netrender::Scene::new(1280, 800);
                    let start = Instant::now();
                    parts.draw(canvas, Some(id), &mut scene, 1280, 800);
                    *sample = start.elapsed();
                    std::hint::black_box(scene);
                }
                samples.sort_unstable();
                samples[10]
            })
            .expect("Map");
        app.graph_views.parts.put(pane, parts);
        let view = app.graph_views.parts.get(pane);
        let visible = view.maps[&id].rows.len();
        assert!((2..=18).contains(&visible), "{visible} rows");
        assert!(view.key(Some(id), "Down"));
        assert!(view.key(Some(id), "Down"));
        assert_eq!(view.selected().last().unwrap().part, "r1");
        view.key(Some(id), "m");
        frame(&mut app);
        let view = app.graph_views.parts.get(pane);
        assert!(view.maps[&id].arrangement.mixed);
        assert_eq!(view.selected().last().unwrap().part, "r1");
        let at = Instant::now();
        view.key(Some(id), "Escape");
        let close = at.elapsed();
        let collapsed = frame(&mut app);
        assert!(!app.graph_views.parts.get(pane).maps.contains_key(&id));
        assert!(
            app.graph_views
                .parts
                .drain()
                .into_iter()
                .all(|(_, job)| matches!(job, Job::Remember(_)))
        );
        assert_eq!(
            app.with_graph_pane(pane, |canvas| canvas.graph().nodes().count()),
            Some(n)
        );
        eprintln!(
            "map document pages={n} settled={settled} available={size} visible={visible} baseline={baseline:?} cold={elapsed:?} median={:?} layer={layer:?} close={close:?} collapsed={collapsed:?}",
            times[3]
        );
    }
}

#[test]
fn map_parts_shortcuts_defer_to_text_entry_and_require_a_document() {
    let id = Uuid::new_v4();
    for key in ["p", "P", "Parts"] {
        let mut v = View::default();
        assert!(!v.key(None, key));
        assert!(v.key(Some(id), key));
        assert!(matches!(v.jobs.as_slice(), [Job::Expand(m, false)] if *m == id));
        v.jobs.clear();
        v.input = Some(("Find", String::new()));
        assert!(v.key(Some(id), key));
        assert!(v.jobs.is_empty());
        assert_eq!(v.input.unwrap().1, if key == "Parts" { "" } else { key });
    }
}

#[test]
fn expanding_a_row_keeps_keyboard_focus_but_retires_the_old_offer() {
    let mut v = View::default();
    let id = Uuid::new_v4();
    let mut r = Reading::new(Edition::new("reader", "table", "1", "csv"));
    r.push(None, Part::new("table", "csv.table", "Table"));
    r.push(Some("table"), Part::new("row", "table.row", "Row 1"));
    r.push(Some("row"), Part::new("cell", "table.cell", "Item"));
    v.install(id, r).unwrap();
    let bounds = BoardRect::new(0., 0., 240., 200.);
    v.maps.get_mut(&id).unwrap().project(bounds);
    v.key(None, "Down");
    v.key(None, "Down");
    let stale = v.current.clone().unwrap();
    v.key(None, "Enter");
    v.maps.get_mut(&id).unwrap().project(bounds);
    assert!(!v.maps[&id].current(&stale));
    assert!(v.maps[&id].current(v.current.as_ref().unwrap()));
    v.key(None, "Down");
    assert_eq!(v.selected()[0].part, "cell");
}

#[test]
fn mixed_and_outside_drop_are_distinct_and_clips_keep_exact_selection() {
    let pane = PaneId(1);
    let id = Uuid::new_v4();
    let mut views = Views::default();
    let v = views.get(pane);
    let mut r = Reading::new(Edition::new("reader", "example", "1", "text"));
    let mut p = Part::new("1", "paragraph", "Words");
    p.text = Some("one two one".into());
    r.push(None, p);
    v.install(id, r).unwrap();
    v.size = (800., 600.);
    let map = v.maps.get_mut(&id).unwrap();
    map.project(BoardRect::new(0., 0., 240., 200.));
    assert!(views.press(pane, 15., 15.));
    assert!(views.release(pane, 620., 300.));
    assert!(matches!(views.drain()[0].1, Job::Clip(..)));
    let v = views.get(pane);
    v.command(id, "Mix");
    assert!(views.press(pane, 15., 15.));
    assert!(views.release(pane, 620., 300.));
    assert!(
        views
            .drain()
            .iter()
            .all(|(_, job)| matches!(job, Job::Remember(_)))
    );
    let v = views.get(pane);
    v.key(None, "Down");
    assert!(v.submit("Highlight", "one").is_err());
    v.submit("Highlight", "two").unwrap();
    let Job::Clip(t, _) = &v.jobs[0] else {
        panic!()
    };
    assert_eq!(t[0].selectors[0].excerpt("one two one"), Some("two"));
}

#[test]
fn association_following_survives_reordering_but_not_ambiguous_native_ids() {
    use chirograph::document::{Binding, Index, Resolution};
    fn page(bytes: &str) -> Reading {
        document_readers::Source {
            owner: "local",
            address: "https://example.test",
            media_type: "text/html",
            bytes: bytes.as_bytes(),
            body: bytes,
        }
        .read()
        .unwrap()
    }
    let id = Uuid::new_v4();
    let mut view = View::default();
    let first = page("<main><p id='item'>Before</p></main>");
    let p = first
        .parts
        .iter()
        .find(|p| p.native_id.as_deref() == Some("dom-id:item"))
        .unwrap();
    let target = Target::part(&first.edition, &p.id);
    view.install(id, first).unwrap();
    view.reveal(id, &target).unwrap();
    let fixed = view.bind(&target).unwrap();
    view.command(id, "Follow");
    let following = view.bind(&target).unwrap();
    assert_eq!(following.binding, Binding::Following);
    let current = page("<main><p>Inserted</p><p id='item'>After</p></main>");
    let index = Index::new(&current).unwrap();
    assert_eq!(fixed.resolve(Ok(Some(&index))), Resolution::Unavailable);
    let Resolution::Exact(now) = following.resolve(Ok(Some(&index))) else {
        panic!("unique native id should resolve")
    };
    assert_ne!(target.part, now.part);
    assert_eq!(now.edition, current.edition);
    let ambiguous = page("<p id='item'>Before</p><p id='item'>After</p>");
    let index = Index::new(&ambiguous).unwrap();
    assert_eq!(following.resolve(Ok(Some(&index))), Resolution::Missing);
    assert_eq!(following.exact, target);
}

#[test]
fn ranges_are_not_captures_and_cancelled_drags_are_not_moves() {
    let mut views = Views::default();
    let pane = PaneId(7);
    let member = Uuid::new_v4();
    let mut reading = Reading::new(Edition::new("local", "a", "1", "text"));
    let mut part = Part::new("a", "passage", "Passage");
    part.text = Some("déjà vu".into());
    reading.push(None, part);
    let v = views.get(pane);
    v.install(member, reading).unwrap();
    let map = v.maps.get_mut(&member).unwrap();
    map.project(BoardRect::new(0., 0., 220., 100.));
    v.key(None, "Down");
    v.submit("Range", "déjà").unwrap();
    assert_eq!(
        v.selected()[0].selectors[0].excerpt("déjà vu"),
        Some("déjà")
    );
    v.command(member, "Follow");
    assert_eq!(
        v.bind(&v.selected()[0]).unwrap().binding,
        chirograph::document::Binding::Fixed
    );
    assert!(views.press(pane, 10., 10.));
    assert!(views.cancel(pane));
    assert!(!views.release(pane, 270., 150.));
    assert!(views.drain().is_empty());
}
