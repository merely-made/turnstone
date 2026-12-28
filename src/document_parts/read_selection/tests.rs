use super::*;
use chirograph::document::{Edition, Part};
use std::io::Cursor;

fn document(part: Part) -> (Reading, Target) {
    let mut doc = Reading::new(Edition::new("local", "file:///held", "r1", "document/1"));
    let target = Target::part(&doc.edition, &part.id);
    doc.push(None, part);
    (doc, target)
}

#[test]
fn exact_cell_uses_only_this_occurrence_and_range_and_returns_without_a_graph_action() {
    let mut doc = Reading::new(Edition::new(
        "local",
        "file:///held.csv",
        "r1",
        "document/1",
    ));
    doc.push(None, Part::new("table", "table", "Sheet"));
    let mut cell = Part::new("cell", "table.cell", "entire cell is not the selection");
    cell.text = Some("aaΔ🪶bb".into());
    cell.selectors.push(Selector::Native {
        scheme: "sheet-row-column/1".into(),
        value: "2/3".into(),
    });
    doc.push(Some("table"), cell);
    doc.connect("table", "cell", "includes");
    let mut t = Target::part(&doc.edition, "cell");
    t.inclusion.push(doc.edges.last().unwrap().id.clone());
    t.selectors.push(Selector::Text {
        unit: "utf16".into(),
        start: 2,
        end: 5,
        quote: "Δ🪶".into(),
        prefix: "aa".into(),
        suffix: "bb".into(),
    });
    assert!(!native_reveal_candidate(&doc, &t));
    let pane = PaneId(2);
    let member = Uuid::new_v4();
    let mut views = Views::default();
    let view = views.get(pane);
    view.install(member, doc).unwrap();
    view.reveal(member, &t).unwrap();
    let placement = view.current.clone();
    let offset = view.maps[&member].offset;
    view.show_selection(member, &t, || {
        panic!("a text selection has no media request")
    })
    .unwrap();
    let read = view.selection_reader.as_ref().unwrap();
    assert_eq!(read.contents, "Δ🪶");
    assert!(read.heading.contains("2/3") && read.heading.contains("This use"));
    assert_eq!(read.target, t);
    view.labels = Some(Labels::default());
    let mut scene = netrender::Scene::new(520, 306);
    assert!(view.draw_selection(&mut scene, 520, 306));
    assert!(view.status.contains("Δ🪶") && !view.status.contains("aa"));
    assert!(views.press(pane, 344., 91.) && views.release(pane, 344., 91.));
    assert!(views.reading_selection(pane));
    let buttons = views.commands(pane);
    assert_eq!(buttons.len(), 1);
    assert_eq!(buttons[0].1, BACK);
    assert!(views.perform(pane, &buttons[0].0));
    assert!(!views.perform(pane, &buttons[0].0));
    assert!(!views.reading_selection(pane));
    assert!(views.drain().is_empty());
    let view = views.get(pane);
    assert_eq!(view.selected(), std::slice::from_ref(&t));
    assert_eq!(view.current, placement);
    assert_eq!(view.maps[&member].offset, offset);
}

#[test]
fn only_held_crop_pixels_reach_the_scene() {
    let mut part = Part::new("image", "raster", "Image");
    let region = |x, width| Selector::Region {
        space: "image-pixels".into(),
        x,
        y: 0,
        width,
        height: 1,
    };
    part.selectors.push(region(0, 3));
    let (doc, mut t) = document(part);
    t.selectors.push(region(1, 1));
    let mut bytes = Cursor::new(vec![]);
    image::RgbaImage::from_raw(3, 1, vec![9, 8, 7, 255, 1, 2, 3, 255, 7, 8, 9, 255])
        .unwrap()
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    let read =
        Selection::new(Uuid::new_v4(), &doc, &t, || Ok((bytes.into_inner(), 65536))).unwrap();
    let Some(Visual::Image(_, image)) = read.visual else {
        panic!("pixel selection")
    };
    assert_eq!((image.width, image.height), (1, 1));
    assert_eq!(image.data.as_ref(), &[1, 2, 3, 255]);
    assert!(Selection::new(Uuid::new_v4(), &doc, &t, || Err("unavailable".into())).is_err());
    t.selectors = vec![region(3, 2)];
    assert!(Selection::new(Uuid::new_v4(), &doc, &t, || Ok((vec![], 65536))).is_err());
}

#[test]
fn timeline_requires_held_track_identity_and_never_opens_a_player() {
    let at = |track: &str, start, end| Selector::Time {
        track: track.into(),
        start,
        end,
        rate: 1000,
    };
    let mut part = Part::new("audio", "media.track", "Voice");
    part.selectors.push(at("L", 0, 8000));
    let (doc, mut target) = document(part);
    target.selectors = vec![at("L", 2000, 3000)];
    assert!(!native_reveal_candidate(&doc, &target));
    let view = Selection::new(Uuid::new_v4(), &doc, &target, || panic!("no playback")).unwrap();
    assert!(view.contents.contains("[2000, 3000) at 1000/s"));
    for invalid in [at("L", 2000, 9000), at("R", 2000, 3000)] {
        target.selectors = vec![invalid];
        assert!(Selection::new(Uuid::new_v4(), &doc, &target, || panic!("no playback")).is_err());
    }
}

#[test]
fn hidden_text_does_not_survive_replacement_or_escape() {
    let mut part = Part::new("body", "document.text", "Passage");
    part.text = Some("A private note".into());
    let (doc, target) = document(part);
    assert!(native_reveal_candidate(&doc, &target));
    let mut v = View::default();
    let member = Uuid::new_v4();
    v.install(member, doc.clone()).unwrap();
    v.show_selection(member, &target, || panic!()).unwrap();
    assert!(v.key(Some(member), "Escape"));
    assert!(v.selection_reader.is_none());
    v.show_selection(member, &target, || panic!()).unwrap();
    v.install(member, doc).unwrap();
    assert!(v.selection_reader.is_none() && !v.status.contains("private note"));
}
