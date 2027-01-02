use super::*;

#[test]
fn legacy_validation_without_history_reopens_and_registers_its_current_revision() {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let store = FjallStore::open(&crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let shapes_path = root.path().join("shapes.ttl");
    std::fs::write(&shapes_path, SHAPES).unwrap();
    let mut store = store;
    let page = keep_page(session, &mut store, HTML, fixture_custody());
    let generation = Uuid::new_v4();
    let limits = Ok(StorageLimits::default());
    let first = page
        .request(&directory, generation, Shapes::File(shapes_path.clone()))
        .run(
            &directory,
            generation,
            Some(&page.custody),
            Some(&store),
            &limits,
        )
        .result
        .unwrap();
    let journal = journal_path(&directory, &page.stored.annotation_manifest);
    let disk = DirectoryBackend::open(&journal).unwrap();
    let backend = sporran::WalletSealedBackend::with_sealer(disk, page.custody.sealer.clone());
    let legacy_shapes = StoredShapes::read_turtle(&shapes_path).unwrap().0;
    pollster::block_on(backend.put(SHAPES_KEY, &serde_json::to_vec(&legacy_shapes).unwrap()))
        .unwrap();
    pollster::block_on(backend.delete("validation-reports-v1.json")).unwrap();
    drop(backend);
    let reopened = page
        .request(&directory, generation, Shapes::Reopen)
        .run(
            &directory,
            generation,
            Some(&page.custody),
            Some(&store),
            &limits,
        )
        .result
        .unwrap();
    assert_eq!(reopened.projection.revision(), first.projection.revision());
    assert_eq!(reopened.historical, None);
    assert_eq!(reopened.revisions.len(), 1);
    assert!(reopened.execution.is_none());
    assert!(reopened.findings.is_empty());
    let checked = page
        .request(&directory, generation, Shapes::Recheck(reopened.entry))
        .run(
            &directory,
            generation,
            Some(&page.custody),
            Some(&store),
            &limits,
        )
        .result
        .unwrap();
    assert_ne!(checked.entry, reopened.entry);
    assert_eq!(checked.revisions.len(), 2);
    assert_finding(&checked);
}

#[test]
fn same_inputs_share_pages_but_not_runs_and_retry_does_not_revalidate() {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut store = FjallStore::open(&crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let path = root.path().join("shapes.ttl");
    std::fs::write(&path, SHAPES).unwrap();
    let page = keep_page(session, &mut store, HTML, fixture_custody());
    let generation = Uuid::new_v4();
    let run = |shapes, id, limits| {
        page.request(&directory, id, shapes)
            .run(
                &directory,
                id,
                Some(&page.custody),
                Some(&store),
                &Ok(limits),
            )
            .result
    };
    let check = |shapes| run(shapes, generation, StorageLimits::default()).unwrap();
    let first = check(Shapes::File(path.clone()));
    assert_eq!(first.save_error, None);
    let journal = journal_path(&directory, &page.stored.annotation_manifest);
    let open = || {
        sporran::WalletSealedBackend::with_sealer(
            DirectoryBackend::open(&journal).unwrap(),
            page.custody.sealer.clone(),
        )
    };
    let keys = || {
        pollster::block_on(open().list("validation-page-v1-"))
            .unwrap()
            .into_iter()
            .collect::<BTreeSet<_>>()
    };
    let shared = |id| {
        let history = pollster::block_on(history::History::load(&open(), usize::MAX)).unwrap();
        history
            .entry(id)
            .unwrap()
            .original
            .as_ref()
            .unwrap()
            .payloads()
            .cloned()
            .collect::<Vec<_>>()
    };
    let before = shared(first.entry);
    assert_eq!(before.len(), 3);
    let shape_id = |report: &Report| {
        let Projection::Shacl(v) = &report.projection else {
            panic!("SHACL check")
        };
        v.report().findings[0]
            .source_shape
            .as_ref()
            .unwrap()
            .to_string()
    };
    let label = shape_id(&first);
    assert!(label.starts_with("_:"));
    let repeated = check(Shapes::File(path.clone()));
    assert_ne!(first.entry, repeated.entry);
    assert_eq!(repeated.revisions.len(), 2);
    assert_eq!(first.projection.revision(), repeated.projection.revision());
    assert_eq!(before, shared(repeated.entry));
    let mut full = StorageLimits::default();
    full.validation.history_bytes = 1;
    let unsaved = run(Shapes::Recheck(repeated.entry), generation, full).unwrap();
    assert_finding(&unsaved);
    assert!(unsaved.save_error.as_deref().unwrap().contains("full"));
    assert_eq!(unsaved.revisions.len(), 2);
    assert_eq!(check(Shapes::Reopen).entry, repeated.entry);
    let ticket = unsaved.retry.unwrap();
    for (custody, storage) in [(None, Some(&store)), (Some(&page.custody), None)] {
        assert!(
            page.request(&directory, generation, Shapes::Reopen)
                .run(
                    &directory,
                    generation,
                    custody,
                    storage,
                    &Ok(StorageLimits::default())
                )
                .result
                .is_err()
        );
    }
    // Make an actual multi-file write fail in the backend, not in our quota check.
    std::fs::write(&path, SHAPES.replace("ex:RecordShape", "ex:OtherShape")).unwrap();
    let mut tiny = StorageLimits::default();
    tiny.validation.history_bytes = 1;
    let interrupted = run(Shapes::File(path.clone()), generation, tiny).unwrap();
    let pending = interrupted.retry.unwrap();
    {
        let backend = open();
        let mut state = pollster::block_on(history::History::load(&backend, usize::MAX)).unwrap();
        let before = pollster::block_on(backend.get("validation-reports-v1.json")).unwrap();
        let staging = journal.join(".muniment-redo.staging");
        std::fs::create_dir(&staging).unwrap();
        let result =
            pollster::block_on(pending.save(&backend, &mut state, &StorageLimits::default()));
        std::fs::remove_dir(staging).unwrap();
        assert!(result.is_err());
        assert_eq!(state.live, Some(repeated.entry));
        assert_eq!(state.entries.len(), 2);
        assert_eq!(
            pollster::block_on(backend.get("validation-reports-v1.json")).unwrap(),
            before
        );
    }
    assert_eq!(check(Shapes::Reopen).entry, repeated.entry);
    std::fs::remove_file(path).unwrap();
    assert!(
        run(
            Shapes::Retry(ticket.clone()),
            Uuid::new_v4(),
            StorageLimits::default()
        )
        .is_err()
    );
    let saved = check(Shapes::Retry(ticket.clone()));
    assert_finding(&saved);
    assert_eq!(saved.execution, unsaved.execution);
    assert_eq!(saved.entry, unsaved.entry);
    assert_eq!(saved.revisions.len(), 3);
    assert_eq!(saved.save_error, None);
    assert!(run(Shapes::Retry(ticket), generation, StorageLimits::default()).is_err());
    assert_eq!(before, shared(saved.entry));
    // Besides the three shared pages only the original blank labels can differ.
    assert!((4..=6).contains(&keys().len()));
    assert_journal_sealed(&DirectoryBackend::open(&journal).unwrap());

    // A report from an older engine must not change when viewed.
    let mut history = pollster::block_on(history::History::load(&open(), usize::MAX)).unwrap();
    let original = history.entries[0].original.as_mut().unwrap();
    original.execution.engine = "previous validators".into();
    original.execution.clock = "2000-01-01T00:00:00Z".into();
    let expected = original.execution.clone();
    pollster::block_on(history.save(&open(), usize::MAX)).unwrap();
    let old = check(Shapes::SelectRevision(first.entry));
    assert_finding(&old);
    assert_eq!(old.execution.as_ref(), Some(&expected));
    assert_eq!(old.findings[0].fields, first.findings[0].fields);
    assert!(
        old.findings[0]
            .fields
            .iter()
            .any(|row| row.key == "Source shape" && row.value == label)
    );
    assert_eq!(check(Shapes::Reopen).execution, Some(expected));
    assert!(
        run(
            Shapes::Recheck(saved.entry),
            generation,
            StorageLimits::default()
        )
        .is_err()
    );
    let current = check(Shapes::Recheck(first.entry));
    assert_ne!(current.entry, first.entry);
    assert_ne!(current.execution, old.execution);
    assert_eq!(current.revisions.len(), 4);
    assert_eq!(check(Shapes::FollowLive).entry, saved.entry);
    let mut history = pollster::block_on(history::History::load(&open(), usize::MAX)).unwrap();
    history.entries[0].digest.push('0');
    pollster::block_on(history.save(&open(), usize::MAX)).unwrap();
    assert!(
        run(
            Shapes::SelectRevision(first.entry),
            generation,
            StorageLimits::default()
        )
        .is_err()
    );
    assert_eq!(check(Shapes::Reopen).entry, saved.entry);
    for name in keys() {
        pollster::block_on(open().put(&name, b"interrupted page")).unwrap();
    }
    assert!(run(Shapes::Reopen, generation, StorageLimits::default()).is_err());
}

#[test]
#[ignore = "native device readback; set VALIDATION_VIEW_DIR to local test output"]
fn native_reports_at_the_saved_revision() {
    let out = PathBuf::from(std::env::var_os("VALIDATION_VIEW_DIR").unwrap());
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let mut store = FjallStore::open(crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let page = keep_page(session, &mut store, HTML, fixture_custody());
    let generation = Uuid::new_v4();
    let run = |shapes, limits| {
        page.request(&directory, generation, shapes)
            .run(
                &directory,
                generation,
                Some(&page.custody),
                Some(&store),
                &Ok(limits),
            )
            .result
            .unwrap()
    };
    let draw = |name: &str, report: Report| {
        let path = out.join(format!("{name}.png"));
        assert!(!path.exists());
        crate::swatch_pane::validation::tests::capture(page.source.clone(), report, &path);
    };
    let path = root.path().join("record.ttl");
    std::fs::write(&path, SHAPES).unwrap();
    let first = run(Shapes::File(path), StorageLimits::default());
    assert_eq!(first.save_error, None);
    draw("shacl", run(Shapes::Reopen, StorageLimits::default()));
    let mut full = StorageLimits::default();
    full.validation.history_bytes = 1;
    let report = run(Shapes::Recheck(first.entry), full);
    assert!(report.retry.is_some());
    draw("retry", report);
    let schema = root.path().join("records.shex");
    let map = root.path().join("records.map");
    std::fs::write(
        &schema,
        format!("<urn:Record> {{ <{PATH}> <http://www.w3.org/2001/XMLSchema#integer> }}"),
    )
    .unwrap();
    std::fs::write(&map, format!("<{INVALID}>@<urn:Record>")).unwrap();
    let second = run(Shapes::ShEx { schema, map }, StorageLimits::default());
    assert_eq!(second.save_error, None);
    draw("shex", run(Shapes::Reopen, StorageLimits::default()));
    check_saved_list(Some(out.join("details.png")));
}

const LIST_HTML: &str = r#"<!doctype html><html><body><p>List of links.</p>
<script type="application/ld+json">
{"@id":"urn:example:record","urn:items":{"@list":[1,{"@id":"urn:b"},{"@id":"urn:b"},{"@id":"urn:c"},1,1]}}
</script></body></html>"#;
const LIST_SHAPES: &str = r#"
  @prefix sh: <http://www.w3.org/ns/shacl#> .
  <urn:list> sh:targetNode <urn:example:record> ; sh:property [
      sh:path <urn:items> ;
      sh:message "Expected links"@en, "Liens attendus"@fr ;
      sh:memberShape [ sh:nodeKind sh:IRI ; sh:message "Not a link"@en, "Lien manquant"@fr ]
  ] .
"#;

#[test]
fn every_failing_list_position_and_language_survives_restart() {
    check_saved_list(None);
}

fn check_saved_list(capture: Option<PathBuf>) {
    let root = tempfile::tempdir().unwrap();
    let session = SessionId::new();
    let directory =
        crate::trail_memory::memory_dir(&root.path().join(session.as_uuid().to_string()));
    std::fs::create_dir_all(&directory).unwrap();
    let open = || FjallStore::open(&crate::trail_memory::sealed_memory_dir(&directory)).unwrap();
    let mut store = open();
    let path = root.path().join("shapes.ttl");
    std::fs::write(&path, LIST_SHAPES).unwrap();
    let page = keep_page(session, &mut store, LIST_HTML, fixture_custody());
    let check = |store: &FjallStore, shapes| {
        let id = Uuid::new_v4();
        page.request(&directory, id, shapes)
            .run(
                &directory,
                id,
                Some(&page.custody),
                Some(store),
                &Ok(StorageLimits::default()),
            )
            .result
            .unwrap()
    };
    let first = check(&store, Shapes::File(path.clone()));
    assert_eq!(first.save_error, None);
    let Projection::Shacl(v) = &first.projection else {
        panic!("SHACL")
    };
    let [parent] = v.report().findings.as_slice() else {
        panic!("one list finding")
    };
    assert_eq!(parent.details().len(), 3);
    let entry = first.entry;
    let fields = first.findings[0].fields.clone();
    drop(first);
    drop(store);
    std::fs::remove_file(path).unwrap();
    let store = open();
    let saved = check(&store, Shapes::Reopen);
    assert_eq!(saved.entry, entry);
    assert!(matches!(saved.projection, Projection::Saved { .. }));
    let [item] = saved.findings.as_slice() else {
        panic!("one saved list finding")
    };
    assert_eq!(item.fields, fields);
    for (language, text, n) in [
        ("en", "Expected links", 1),
        ("fr", "Liens attendus", 1),
        ("en", "Not a link", 3),
        ("fr", "Lien manquant", 3),
    ] {
        assert_eq!(
            fields
                .iter()
                .filter(|r| r.key.ends_with(&format!("({language})")) && r.value == text)
                .count(),
            n,
            "{fields:?}"
        );
    }
    let nodes: Vec<_> = fields
        .iter()
        .filter(|r| r.key == "Detail focus")
        .map(|r| &r.value)
        .collect();
    assert_eq!(nodes.len(), 3);
    assert!(nodes.windows(2).all(|pair| pair[0] == pair[1]));
    if let Some(path) = capture {
        assert!(!path.exists());
        crate::swatch_pane::validation::tests::capture(page.source.clone(), saved, &path);
    }
}
