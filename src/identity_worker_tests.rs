use super::*;
use crate::identity_inspection::parse_profile;

    use super::*;

    const DID: &str = "did:web:identity.example";
    const WEBID: &str = "https://profile.example/id#me";

    fn evidence(
        kind: DocumentKind,
        subject: &str,
        body: &str,
        content_type: &str,
    ) -> AcquiredDocument {
        let requested_url = match kind {
            DocumentKind::DidController => {
                crate::identity_inspection::did_web_controller_url(subject)
                    .unwrap()
                    .to_string()
            },
            DocumentKind::WebIdProfile => crate::identity_inspection::webid_profile_url(subject)
                .unwrap()
                .to_string(),
        };
        AcquiredDocument {
            source_capture_hash: "capture-hash".into(),
            kind,
            subject: subject.into(),
            response_url: requested_url.clone(),
            requested_url,
            content_type: Some(content_type.into()),
            acquired_at_ms: 1,
            body_hash: blake3::hash(body.as_bytes()).to_hex().to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn webid_fragment_is_only_removed_from_the_retrieval_url() {
        assert_eq!(
            crate::identity_inspection::webid_profile_url(WEBID)
                .unwrap()
                .as_str(),
            "https://profile.example/id"
        );
        assert_eq!(WEBID, "https://profile.example/id#me");
        assert!(
            crate::identity_inspection::webid_profile_url("http://profile.example/id#me").is_err()
        );
    }

    #[test]
    fn copied_page_claim_does_not_replace_a_missing_profile_assertion() {
        let profile = evidence(
            DocumentKind::WebIdProfile,
            WEBID,
            "@prefix schema: <https://schema.org/> .\n<https://profile.example/id#me> schema:name \"Profile\" .\n<https://elsewhere.example/#me> <https://www.w3.org/ns/activitystreams#alsoKnownAs> <did:web:identity.example> .",
            "text/turtle",
        );
        let (profile_dataset, profile_graph) = parse_profile(
            &profile,
            &Pair {
                did: DID.into(),
                webid: WEBID.into(),
            },
        )
        .unwrap();
        let controller: serde_json::Value = serde_json::json!({
            "@context": "https://www.w3.org/ns/did/v1",
            "id": DID,
            "verificationMethod": [{
                "id": format!("{DID}#fixture-key"),
                "type": "Multikey",
                "controller": DID,
                "publicKeyMultibase": "z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2"
            }],
            "assertionMethod": [format!("{DID}#fixture-key")],
            "alsoKnownAs": [WEBID]
        });
        let result = mere::identity::verify_reciprocal_also_known_as(
            &controller,
            &profile_dataset,
            &profile_graph,
            DID,
            WEBID,
        );
        assert!(
            matches!(
                result,
                Err(mere::identity::IdentityError::WebIdSubjectMismatch)
            ),
            "an assertion copied under an unrelated profile subject must not satisfy the WebID: {result:?}"
        );
    }

    #[test]
    fn profile_assertion_for_the_exact_webid_subject_is_accepted_by_the_parser() {
        let profile = evidence(
            DocumentKind::WebIdProfile,
            WEBID,
            "@prefix as: <https://www.w3.org/ns/activitystreams#> .\n<https://profile.example/id#me> as:alsoKnownAs <did:web:identity.example> .",
            "text/turtle",
        );
        let (dataset, graph) = parse_profile(
            &profile,
            &Pair {
                did: DID.into(),
                webid: WEBID.into(),
            },
        )
        .unwrap();
        assert!(
            dataset
                .quads_matching(
                    mere::dataset::View::Live,
                    Some(&oxrdf::NamedOrBlankNode::from(
                        oxrdf::NamedNode::new_unchecked(WEBID)
                    )),
                    Some(&oxrdf::NamedNode::new_unchecked(
                        crate::identity_inspection::ALSO_KNOWN_AS_IRI
                    )),
                    Some(&oxrdf::Term::NamedNode(oxrdf::NamedNode::new_unchecked(
                        DID
                    ))),
                    Some(&graph),
                )
                .next()
                .is_some()
        );
    }
