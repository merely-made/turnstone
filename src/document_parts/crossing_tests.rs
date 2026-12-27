//! Offline inspection is a graph operation, independent of either reader.
use super::*;
use document_readers::Source;
use kernel::graph::{Graph, apply};

fn supply(
    graph: &mut Graph,
    view: &mut View,
    path: &str,
    mime: &str,
    bytes: &[u8],
) -> (Uuid, Reading) {
    let address = format!("file:///{path}");
    let doc = Source {
        owner: "private",
        address: &address,
        media_type: mime,
        bytes,
        body: std::str::from_utf8(bytes).unwrap_or_default(),
    }
    .read()
    .unwrap();
    let id = Uuid::new_v4();
    apply::add_node(graph, Some(id), address, Default::default());
    view.install(id, doc.clone()).unwrap();
    (id, doc)
}

fn first(doc: &Reading, kind: &str) -> Target {
    let p = doc.parts.iter().find(|p| p.kind == kind).unwrap();
    Target::part(&doc.edition, &p.id)
}

#[test]
fn cross_format_links_remain_exact_from_either_end_without_the_readers() {
    let mut graph = Graph::new();
    let mut view = View::default();
    let (page, html) = supply(
        &mut graph,
        &mut view,
        "article.html",
        "text/html",
        b"<p>Private words</p><figure>Diagram</figure>",
    );
    let passage = first(&html, "dom.text");
    let figure = first(&html, "dom.figure");
    let (table, csv) = supply(
        &mut graph,
        &mut view,
        "data.csv",
        "text/csv",
        b"letter,num\nx,3",
    );
    let cell = first(&csv, "table.cell");

    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(32, 24)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let (photo, image) = supply(
        &mut graph,
        &mut view,
        "drawing.png",
        "image/png",
        png.get_ref(),
    );
    let mut region = Target::part(&image.edition, "image");
    region.selectors.push(Selector::Region {
        space: "image-pixels".into(),
        x: 3,
        y: 4,
        width: 20,
        height: 10,
    });
    let mut wav = std::io::Cursor::new(Vec::new());
    {
        let mut writer = hound::WavWriter::new(
            &mut wav,
            hound::WavSpec {
                channels: 1,
                sample_rate: 8000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for i in 0..8000i16 {
            writer.write_sample(i).unwrap();
        }
        writer.finalize().unwrap();
    }
    let (audio, recording) = supply(
        &mut graph,
        &mut view,
        "sound.wav",
        "audio/wav",
        wav.get_ref(),
    );
    let (p, mut interval) = recording
        .parts
        .iter()
        .find_map(|p| {
            p.selectors
                .iter()
                .find(|s| matches!(s, Selector::Time { .. }))
                .map(|s| (p, s.clone()))
        })
        .unwrap();
    if let Selector::Time { start, end, .. } = &mut interval {
        *end /= 2;
        *start = *end / 2;
    }
    let mut time = Target::part(&recording.edition, &p.id);
    time.selectors.push(interval);
    assert!(image.contains(&region) && recording.contains(&time));
    let cases = [
        (page, passage.clone(), photo, region),
        (table, cell, page, passage),
        (audio, time, page, figure),
    ];
    for (from, a, _, b) in &cases {
        let delta =
            associations::edit(&graph, &view, *from, Job::Link(a.clone(), b.clone())).unwrap();
        graph.install_facets(delta).unwrap();
        view.show_associations(*from, &associations::list(&graph, *from).unwrap());
    }
    for id in [page, table, photo, audio] {
        view.command(id, "Close");
    }
    for (from, a, _, b) in &cases {
        assert_eq!(&view.crossing[from], &[(a.clone(), b.clone())]);
    }
    drop(view);
    for (from, a, to, b) in &cases {
        let refs = |id| associations::references_for(&graph, id).unwrap();
        assert!(
            refs(*from)
                .windows(2)
                .any(|r| &r[0].0.exact == a && &r[1].0.exact == b)
        );
        assert!(
            refs(*to)
                .windows(2)
                .any(|r| &r[0].0.exact == b && &r[1].0.exact == a)
        );
    }
    // The incoming link belongs to its author's source, not the other end.
    assert!(associations::edit(&graph, &View::default(), photo, Job::Undo(photo)).is_err());
    let key = graph.get_node_by_id(photo).unwrap().0;
    apply::apply_graph_delta(&mut graph, apply::GraphDelta::RemoveNode { key });
    assert!(
        associations::references_for(&graph, page)
            .unwrap()
            .iter()
            .any(|(b, _)| b.exact == cases[0].3)
    );
    let delta = associations::edit(&graph, &View::default(), page, Job::Undo(page)).unwrap();
    graph.install_facets(delta).unwrap();
    assert_eq!(associations::references_for(&graph, page).unwrap().len(), 4);
}
