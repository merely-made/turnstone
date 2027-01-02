use super::*;

fn passage() -> inker::DocumentClip {
    let url = "https://example.test/field";
    let text = "Only one 雪 passage.";
    inker::DocumentClip {
        source_url: url.into(),
        title: Some("Field".into()),
        text: text.into(),
        selector: None,
        links: vec![],
        artifacts: vec![inker::DocumentClipArtifact {
            role: inker::DocumentClipArtifactRole::ObservedRepresentation,
            media_type: "text/plain".into(),
            canonical_uri: url.into(),
            bytes: text.as_bytes().to_vec(),
        }],
    }
}

#[test]
fn the_owner_reply_distinguishes_saved_with_and_without_a_citation() {
    check_owner_reply(None);
}

#[cfg(feature = "endpoint-process")]
#[test]
#[ignore = "requires the real knot_endpoint executable in KNOT_ENDPOINT_TEST_BIN"]
fn notebook_completion_across_a_process_boundary() {
    let program = std::env::var_os("KNOT_ENDPOINT_TEST_BIN").unwrap();
    check_owner_reply(Some(program.into()));
}

fn check_owner_reply(program: Option<PathBuf>) {
    for fail_index in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("notes");
        let evidence = dir.path().join("evidence");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&evidence).unwrap();
        if fail_index {
            fs::write(evidence.join("citation-context-v1"), b"not a directory").unwrap();
        }
        let path = root.join("Field 雪.djot");
        fs::write(&path, "# Notes\n").unwrap();
        let pinned_path = root.join("pinned.djot");
        fs::write(&pinned_path, "# Pinned\n").unwrap();
        let address = file_address(&path);
        let hub = if let Some(executable) = &program {
            KnotAuthoringEngine::connect_directory_evidence(
                executable, &root, 65536, &evidence, 65536,
            )
            .unwrap()
            .hub
            .unwrap()
        } else {
            KnotHub::host(
                HostedKnot::Directory { root },
                None,
                Some(HostedEvidence {
                    root: evidence.clone(),
                    max_artifact_bytes: 65536,
                }),
                65536,
                Arc::new(|| {}),
            )
            .unwrap()
            .0
        };
        let note = KnotDocumentSession::new(
            hub.clone(),
            hub.open(&address).unwrap(),
            (900, 600),
            false,
            false,
            false,
        );
        let handle = note.research_clip_handle().unwrap();
        let pinned = KnotDocumentSession::new(
            hub.clone(),
            hub.open(&file_address(&pinned_path)).unwrap(),
            (900, 600),
            false,
            false,
            false,
        );
        let pinned_handle = pinned.research_clip_handle().unwrap();
        let offer = crate::app::notebook::operation(true).offer(4, 1).unwrap();
        let activation = offer.invocation().clone();
        let pending = offer.activate(&activation, 1).unwrap();
        let ticket = pending.ticket().clone();
        let reply = handle.insert_command(passage(), ticket.clone()).unwrap();
        let (received, status) = reply.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(received, ticket);
        assert_eq!(handle.status(), status);
        let saved = fs::read_to_string(&path).unwrap();
        assert_eq!(saved.matches(&passage().text).count(), 1);
        if fail_index {
            assert_eq!(
                status,
                KnotClipStatus::SavedWithoutCitation {
                    revision: blake3::hash(saved.as_bytes()).to_hex().to_string(),
                }
            );
            assert!(status.label().contains("Citation not retained"));
        } else {
            assert_eq!(status, KnotClipStatus::Saved);
            // Standalone Knot must recover the very same occurrence even
            // for non-ASCII filenames, without a second evidence index.
            let reopened = knot_document::KnotDocumentSession::open(&path).unwrap();
            let snapshot = reopened.source_snapshot();
            assert_eq!(snapshot.stamp().document, address);
            assert_eq!(snapshot.source(), saved);
            let citations = knot::KnotClipCitationIndex::new(evidence)
                .citations(&snapshot.stamp().document, snapshot.source())
                .unwrap();
            assert!(citations[0].range.is_some());
            assert_eq!(citations.len(), 1);
            assert_eq!(citations[0].citation.source_url, passage().source_url);
        }
        // A second call with the old admission cannot append the passage again.
        let stale = handle.insert_command(passage(), ticket).unwrap();
        let (_, outcome) = stale.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(
            outcome,
            KnotClipStatus::Stale | KnotClipStatus::Rejected(_)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
        assert_eq!(fs::read_to_string(&pinned_path).unwrap(), "# Pinned\n");

        // The first save may reorder instance numbers. The still-authorized
        // pinned handle must send to the second note, not the old slot.
        let offer = crate::app::notebook::operation(false).offer(4, 1).unwrap();
        let invocation = offer.invocation().clone();
        let call = offer.activate(&invocation, 1).unwrap();
        let reply = pinned_handle
            .insert_command(passage(), call.ticket().clone())
            .unwrap();
        let (returned, status) = reply.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(returned, *call.ticket());
        let other = fs::read_to_string(&pinned_path).unwrap();
        assert_eq!(other.matches(&passage().text).count(), 1);
        assert!(other.starts_with("# Pinned\n"));
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
        let expected = if fail_index {
            KnotClipStatus::SavedWithoutCitation {
                revision: blake3::hash(other.as_bytes()).to_hex().to_string(),
            }
        } else {
            KnotClipStatus::Saved
        };
        assert_eq!(status, expected);
    }
}
