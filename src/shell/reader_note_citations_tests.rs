// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

fn candidate(path: PathBuf, target: &Target) -> Candidate {
    let address = Url::from_file_path(&path).unwrap().to_string();
    Candidate {
        note: NoteChoice {
            generation: uuid::Uuid::new_v4(),
            context_admission: uuid::Uuid::new_v4(),
            session: target.key.session,
            graph: target.key.graph,
            member: uuid::Uuid::new_v4(),
            address,
        },
        title: "Old graph label".into(),
        path,
    }
}

#[test]
fn closed_note_lookup_uses_only_admitted_files_and_the_full_target() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("notes");
    fs::create_dir(&root).unwrap();
    let (fixture, target) = crate::knot_saved_citations::tests::fixture();
    let first = root.join("first custom name.djot");
    let second = root.join("second.djot");
    let same_words = root.join("same words, other range.djot");
    let foreign = directory.path().join("outside.djot");
    let detached = root.join("not attached.djot");
    let hidden = root.join(".ignored.djot");
    let current = fixture.replace("My authored observation", "Saved first title");
    let duplicate = format!("{fixture}\n{fixture}");
    fs::write(&first, &current).unwrap();
    fs::write(&second, &duplicate).unwrap();
    fs::write(
        &same_words,
        fixture
            .replace("start=11&end=15", "start=0&end=4")
            .replace("\"start\":11", "\"start\":0")
            .replace("\"end\":15", "\"end\":4"),
    )
    .unwrap();
    for path in [&foreign, &detached, &hidden] {
        fs::write(path, &fixture).unwrap();
    }
    let candidates = [first.clone(), second.clone(), same_words, foreign, hidden]
        .into_iter()
        .map(|path| candidate(path, &target))
        .collect();
    let graph_instance = uuid::Uuid::new_v4();
    let result = saved_note_citations(
        &root,
        candidates,
        &target,
        graph_instance,
        65536,
        &AtomicBool::new(false),
        None,
    );
    assert_eq!(result.skipped, 0);
    assert!(!result.interrupted);
    let rows = result.rows;
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0].note_label,
        "Saved first title · first custom name.djot"
    );
    assert_ne!(rows[0].note.member, rows[1].note.member);
    assert_eq!(rows[1].note.member, rows[2].note.member);
    assert_eq!(rows[0].revision, blake3::hash(current.as_bytes()));
    assert!(rows.iter().all(|row| row.graph_instance == graph_instance));
    assert_eq!(rows[2].revision, blake3::hash(duplicate.as_bytes()));
    assert_ne!(rows[1].occurrence_id, rows[2].occurrence_id);
    assert_eq!(&current[rows[0].note_range.clone()], "café");
    assert_eq!(&duplicate[rows[2].note_range.clone()], "café");

    // A later disk edit wins over any retained editor snapshot or prior rows.
    fs::write(
        &first,
        current.replace("\n\ncafé\n", "\n\nEdited on disk.\n"),
    )
    .unwrap();
    let result = saved_note_citations(
        &root,
        vec![candidate(first, &target)],
        &target,
        graph_instance,
        65536,
        &AtomicBool::new(false),
        None,
    );
    assert!(result.rows.is_empty());
    assert_eq!(result.skipped, 0);
}

#[test]
fn lookup_marks_skipped_admitted_documents_without_counting_out_of_scope_paths() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("notes");
    fs::create_dir(&root).unwrap();
    let (fixture, target) = crate::knot_saved_citations::tests::fixture();
    let saved = root.join("saved.djot");
    let malformed = root.join("malformed.djot");
    let oversized = root.join("oversized.djot");
    let max_bytes = fixture.len();
    fs::write(&saved, &fixture).unwrap();
    fs::write(&malformed, "```knot.clip.provenance\n{").unwrap();
    fs::write(&oversized, vec![b'x'; max_bytes + 1]).unwrap();
    let candidates = [
        saved,
        malformed,
        oversized,
        root.join("missing.djot"),
        root.join(".hidden.djot"),
        root.join("unsupported.bin"),
        directory.path().join("outside.djot"),
    ]
    .into_iter()
    .map(|path| candidate(path, &target))
    .collect();
    let result = saved_note_citations(
        &root,
        candidates,
        &target,
        uuid::Uuid::new_v4(),
        max_bytes as u64,
        &AtomicBool::new(false),
        None,
    );
    assert!(!result.interrupted);
    assert_eq!(result.skipped, 3);
    assert_eq!(result.rows.len(), 1);
}

#[test]
fn hosted_file_urls_and_sizes_are_checked_as_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("a note.djot");
    fs::write(&path, "café").unwrap();
    let address = Url::from_file_path(&path).unwrap();
    assert_eq!(local_document_path(address.as_str()), Some(path.clone()));
    assert!(local_document_path(&format!("{address}?x=1")).is_none());
    assert!(local_document_path("https://example.test/note.djot").is_none());
    let markdown = Url::from_file_path(directory.path().join("a note.md")).unwrap();
    assert_eq!(local_document_path(markdown.as_str()), Some(directory.path().join("a note.md")));
    let retired = Url::from_file_path(directory.path().join("a note.knot")).unwrap();
    assert!(local_document_path(retired.as_str()).is_none());
    assert!(read_note(&path, 4).is_none());
    assert_eq!(read_note(&path, 5).as_deref(), Some("café"));
}
