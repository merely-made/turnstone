use super::*;

fn read(name: &str, mime: &str, bytes: &[u8]) -> Reading {
    let r = Source {
        owner: "local",
        address: name,
        media_type: mime,
        bytes,
        body: std::str::from_utf8(bytes).unwrap_or(""),
    }
    .read()
    .unwrap();
    let copy: Reading = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
    assert_eq!(r, copy);
    copy.validate().unwrap();
    super::catalog::roundtrip(&copy);
    copy
}
#[test]
fn source_and_code_preserve_order() {
    let r = read("intro.md", "text/markdown", "# A\n> π\n".as_bytes());
    assert_eq!(r.parts[1].text.as_deref(), Some("> π\n"));
    let c = read("a.rs", "text/plain", b"fn f() {}");
    assert_eq!(c.parts[0].kind, "source.line");
    assert_eq!(c.parts[1].text.as_deref(), Some("f"));
    assert!(c.parts[1].roles[0].inferred);
    assert!(matches!(&c.parts[1].selectors[0],Selector::Native{value,..} if value=="1:3:4"));
}
#[test]
fn web_includes_are_inert() {
    let doc = read(
        "site.html",
        "text/html",
        b"<!DOCTYPE html><!--secret--><p>page</p>",
    );
    assert_eq!(
        doc.parts
            .iter()
            .filter(|p| p.kind == "dom.document")
            .count(),
        1
    );
    assert!(doc.parts.iter().any(|p| p.kind == "dom.doctype"));
    assert!(!serde_json::to_string(&doc).unwrap().contains("secret"));
    let r=read("https://example.org","text/html",br##"<article><script>throw 'secret';</script><input value="secret"><iframe src="https://never.invalid/"></iframe><figure id="photo"><figcaption>A</figcaption></figure><a href="#photo">look</a></article>"##);
    assert!(
        r.parts
            .iter()
            .any(|p| p.roles.iter().any(|t| t.name == "figure"))
    );
    assert!(r.edges.iter().any(|e| e.kind == "reference"));
    assert!(!serde_json::to_string(&r).unwrap().contains("secret"));
}
#[test]
fn csv_does_not_run_formulas_and_json_references_can_cycle() {
    let r = read("table.csv", "text/csv", b"row,amount\n1,=1+1\n");
    assert!(r.parts.iter().any(|p| p.text.as_deref() == Some("=1+1")));
    let r = read(
        "doc.json",
        "application/json",
        br##"{"node":{"$ref":"#/node"},"other":{"$ref":"#/node"}}"##,
    );
    assert!(
        r.edges
            .iter()
            .any(|e| e.from == "#/node" && e.to == "#/node")
    );
}
#[test]
fn rotated_pdf_scan_has_addressable_page_not_fabricated_text() {
    use lopdf::{Document, Object, dictionary};
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let page=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages,"MediaBox"=>vec![0.into(),0.into(),640.into(),420.into()],"Rotate"=>90});
    doc.objects.insert(
        pages,
        Object::Dictionary(dictionary! {"Type"=>"Pages","Kids"=>vec![page.into()],"Count"=>1}),
    );
    let root = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages});
    doc.trailer.set("Root", root);
    let mut data = vec![];
    doc.save_to(&mut data).unwrap();
    let r = read("scan.pdf", "application/pdf", &data);
    assert_eq!(r.parts.len(), 1);
    assert!(r.parts[0].selectors.iter().any(
        |s| matches!(s,Selector::Region{space,width:640,height:420,..} if space.ends_with(":90"))
    ));
    assert!(r.limitations.iter().any(|s| s.contains("text unavailable")));
}
#[test]
fn image_region_is_constrained_to_the_captured_extent() {
    let mut data = Input::new(vec![]);
    image::RgbaImage::new(25, 20)
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    let r = read("plot.png", "image/png", data.get_ref());
    let mut t = Target::part(&r.edition, "image");
    t.selectors.push(Selector::Region {
        space: "image-pixels".into(),
        x: 3,
        y: 3,
        width: 22,
        height: 17,
    });
    assert!(r.contains(&t));
    if let Selector::Region { x, .. } = &mut t.selectors[0] {
        *x += 1
    }
    assert!(!r.contains(&t));
}
#[test]
fn audio_keeps_real_timebase_without_playback() {
    let mut wav = b"RIFF".to_vec();
    wav.extend((36u32 + 16000).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(8000u32.to_le_bytes());
    wav.extend(16000u32.to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend(16000u32.to_le_bytes());
    wav.resize(wav.len() + 16000, 0);
    let r = read("clip.wav", "audio/wav", &wav);
    assert!(
        r.parts
            .iter()
            .flat_map(|p| p.selectors.iter())
            .any(|s| matches!(s,Selector::Time{start:0,rate,end,..} if rate==end))
    );
}
