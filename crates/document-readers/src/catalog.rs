use super::*;
#[test]
fn workbook_keeps_merged_region_and_uncached_formula_but_omits_hidden_sheet() {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(Input::new(Vec::new()));
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Open" sheetId="1" r:id="rId1"/><sheet name="Hidden" sheetId="2" state="hidden" r:id="rId2"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet"/><Relationship Id="rId2" Target="worksheets/sheet2.xml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet"/></Relationships>"#,
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1"><v>12</v></c></row><row r="2"><c r="C2"><f>Missing!A1+3</f></c></row></sheetData><mergeCells count="1"><mergeCell ref="A1:B1"/></mergeCells></worksheet>"#,
        ),
        (
            "xl/worksheets/sheet2.xml",
            r#"<worksheet><sheetData><row r="1"><c r="A1"><v>987654321</v></c></row></sheetData></worksheet>"#,
        ),
    ] {
        zip.start_file(
            name,
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored),
        )
        .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    let data = zip.finish().unwrap().into_inner();
    let r = Source {
        owner: "local",
        address: "book.xlsx",
        media_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        bytes: &data,
        body: "",
    }
    .read()
    .unwrap();
    roundtrip(&r);
    assert!(r.parts.iter().any(|p| p.kind == "table.merged"));
    assert!(
        r.parts
            .iter()
            .any(|p| p.id == "sheet:0/1/2/formula" && p.text.as_deref() == Some("Missing!A1+3"))
    );
    assert!(r.parts.iter().any(|p| p.kind == "table.column"));
    assert!(
        !serde_json::to_string(&r.parts)
            .unwrap()
            .contains("987654321")
    );
    assert!(r.limitations.iter().any(|l| l.contains("Hidden")));
}
use inker::{
    Block, EngineDocument, InlineSpan,
    document::{MenuItemKind, MenuRow},
};

pub(super) fn roundtrip(r: &Reading) {
    let idx = Index::new(r).unwrap();
    for p in &r.parts {
        for selector in p.selectors.iter().map(Some).chain([None]) {
            let mut target = Target::part(&r.edition, &p.id);
            target.selectors.extend(selector.cloned());
            let copy: Target =
                serde_json::from_slice(&serde_json::to_vec(&target).unwrap()).unwrap();
            assert_eq!(copy, target);
            assert!(idx.contains(&copy), "{copy:?}");
            let mut wrong = copy;
            wrong.edition.revision.push('x');
            assert!(!idx.contains(&wrong));
        }
    }
}

#[test]
fn native_blocks_preserve_path_and_ambiguous_label_is_not_identity() {
    use Block::*;
    let words = || vec![InlineSpan::Text("entry".into())];
    let para = || Paragraph { spans: words() };
    let doc = EngineDocument {
        address: "gemini://example/doc".into(),
        title: None,
        lang: None,
        content_type: "text/gemini".into(),
        trust: Default::default(),
        provenance: Default::default(),
        navigation: Default::default(),
        diagnostics: vec![],
        blocks: vec![
            Presented {
                presentation: Default::default(),
                block: Box::new(Heading {
                    level: 1,
                    spans: words(),
                }),
            },
            para(),
            CodeBlock {
                language: None,
                text: "literal".into(),
            },
            Quote {
                blocks: vec![List {
                    ordered: true,
                    items: vec![vec![para()], vec![para()]],
                }],
            },
            Image {
                url: "image.png".into(),
                alt: "picture".into(),
            },
            Preformatted {
                text: "verbatim".into(),
            },
            Rule,
            FeedHeader {
                title: "Feed".into(),
                summary: None,
                subtitle: None,
                source_url: None,
            },
            FeedEntry {
                title: "entry".into(),
                guid: Some("stable".into()),
                article_url: Some("article".into()),
                summary: Some("Body".into()),
                date: None,
                published: None,
                updated: None,
                source_url: None,
                enclosures: vec![],
                content_address: None,
            },
            MetadataRow {
                label: "Key".into(),
                value: "Value".into(),
            },
            Badge {
                text: "unread".into(),
            },
            Table {
                alignments: vec![],
                header: vec![words()],
                rows: vec![vec![words()]],
            },
            Menu {
                rows: ["a", "b"]
                    .map(|url| MenuRow {
                        kind: MenuItemKind::Document,
                        label: words(),
                        target: Some(url.into()),
                        marker: None,
                    })
                    .to_vec(),
            },
        ],
    };
    let r = native("reader", &doc).unwrap();
    roundtrip(&r);
    assert_eq!(native("reader", &doc).unwrap(), r);
    assert!(reader_targets(&r, "entry", None).is_err());
    let items = r
        .parts
        .iter()
        .filter(|p| p.kind == "inker.menu-item")
        .collect::<Vec<_>>();
    assert_eq!(items.len(), 2);
    assert_ne!(items[0].id, items[1].id);
    assert!(items.iter().all(|p| p.actions.contains("open link")));
    assert!(r.parts.iter().all(|p| !p.selectors.is_empty()));
    assert!(
        r.parts
            .iter()
            .any(|p| p.native_id.as_deref() == Some("feed-guid:stable"))
    );
    let mut changed = doc;
    changed.blocks.swap(0, 3);
    let next = native("reader", &changed).unwrap();
    assert_ne!(next.edition, r.edition);
    assert_eq!(next, native("reader", &changed).unwrap());
    changed.blocks.clear();
    let empty = native("reader", &changed).unwrap();
    assert_eq!(empty.parts.len(), 1);
    assert!(!empty.limitations.is_empty());
}

#[test]
fn selectors_do_not_survive_reordered_or_edited_private_sources() {
    for (address, mime, bytes) in [
        ("file.csv", "text/csv", "key,amount\na,=secret\na,3"),
        (
            "file.json",
            "application/json",
            r##"{"member":{"$ref":"#/member"},"value":12}"##,
        ),
        ("file.rs", "text/plain", "pub fn thing() {}"),
        (
            "file.html",
            "text/html",
            "<input value='secret'><h1>header</h1><figure><p>A</p></figure>",
        ),
        ("file.md", "text/markdown", "## heading\n\n> quote\n"),
    ] {
        let source = Source {
            address,
            owner: "test",
            media_type: mime,
            body: bytes,
            bytes: bytes.as_bytes(),
        };
        let r = with_document(source.read().unwrap());
        roundtrip(&r);
        let mut changed = bytes.to_owned();
        changed.push(' ');
        let next = Source {
            bytes: changed.as_bytes(),
            body: &changed,
            ..source
        }
        .read()
        .unwrap();
        assert_ne!(r.edition, next.edition);
        assert!(!next.contains(&Target::part(&r.edition, &r.parts[0].id)));
    }
}
