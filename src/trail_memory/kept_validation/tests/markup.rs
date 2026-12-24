use super::*;
use mere::acquire::page_claims::Syntax;

const PAGE: &str = r#"<!doctype html><title>Survey</title>
<script type="application/ld+json">{"@id":"urn:site","urn:survey:name":"Ouse"}</script>
<p vocab="urn:survey:" about="urn:site" typeof="River" itemscope itemid="urn:site" itemtype="urn:survey:River">
<b id="score" property="score" itemprop="urn:survey:score">seven</b> of ten</p>"#;
const SHAPES: &str = r#"
    @prefix sh: <http://www.w3.org/ns/shacl#> .
    @prefix xsd: <http://www.w3.org/2001/XMLSchema#> .
    <urn:survey:shape> a sh:NodeShape ; sh:targetClass <urn:survey:River> ;
        sh:property [ sh:path <urn:survey:score> ; sh:datatype xsd:integer ] ;
        sh:property [ sh:path <urn:survey:name> ; sh:datatype xsd:integer ] .
"#;

#[test]
fn a_finding_rests_on_an_element_or_a_script_whichever_states_it() {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let shapes = root.path().join("river.ttl");
    std::fs::write(&shapes, SHAPES).unwrap();
    let mut store = FjallStore::open(crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let page = keep_page(session, &mut store, PAGE, fixture_custody());
    let generation = Uuid::new_v4();
    let report = page
        .request(&directory, generation, Shapes::File(shapes))
        .run(
            &directory,
            generation,
            Some(&page.custody),
            Some(&store),
            &Ok(StorageLimits::default()),
        )
        .result
        .unwrap();

    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let claims = &report.projection.kept().claims;
    for syntax in [Syntax::JsonLd, Syntax::Rdfa, Syntax::Microdata] {
        assert!(claims.blocks.iter().any(|block| block.syntax == syntax));
    }
    let evidence = |path: &str| {
        let found = report
            .findings
            .iter()
            .find(|entry| entry.finding.path.as_deref() == Some(path))
            .unwrap();
        let [evidence] = found.evidence.as_slice() else {
            panic!("expected one place for {path}: {:?}", found.evidence);
        };
        let block = report
            .blocks
            .iter()
            .find(|block| block.place.order == evidence.id)
            .unwrap();
        assert_eq!(evidence.detail.title, block.name);
        let statements: Vec<_> = evidence.detail.rows[2..]
            .iter()
            .map(|row| row.value.clone())
            .collect();
        (block, statements)
    };
    assert_eq!((report.findings.len(), report.blocks.len()), (2, 2));

    let (element, statements) = evidence("urn:survey:score");
    let order = element.place.order;
    assert_eq!(
        element.name,
        format!("RDFa and Microdata at DOM position {order}")
    );
    assert_eq!(element.place.element_id.as_deref(), Some("score"));
    assert_eq!(
        element.place.text,
        r#"<b id="score" property="score" itemprop="urn:survey:score">seven"#
    );
    assert_eq!(statements, [r#"<urn:site> <urn:survey:score> "seven""#]);

    let (script, statements) = evidence("urn:survey:name");
    assert!(script.name.starts_with("JSON-LD at DOM position "));
    assert_eq!(statements, [r#"<urn:site> <urn:survey:name> "Ouse""#]);
}
