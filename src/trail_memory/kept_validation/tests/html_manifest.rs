// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! Consumer scoring for the W3C JSON-LD HTML Content Algorithms manifest.
//! The suite stays external; set `W3C_JSONLD_HTML_SUITE` to its checkout.

use std::path::PathBuf;

use mere::{
    CanonOptions, ContextCache, JsonLdOptions, ProcessingMode, canonicalize_quads, dataset::View,
    parse_jsonld, parse_nquads,
};
use oxrdf::Quad;
use serde_json::Value;
use url::Url;

use crate::swatch_pane::{
    JsonLdHtmlError, JsonLdProcessingStrictness, JsonLdScriptSelection, document_base,
    extract_json_ld_blocks, process_html_json_ld,
};

const SUITE_ENV: &str = "W3C_JSONLD_HTML_SUITE";
const SUITE_COMMIT: &str = "fd4f7eb41f679fb73a54923143c473c3a1d06093";

#[test]
#[ignore = "requires the checked-out W3C json-ld-api suite"]
fn html_manifest_50_cases_through_fleece_and_mere() {
    let suite = PathBuf::from(std::env::var_os(SUITE_ENV).expect(SUITE_ENV));
    verify_suite(&suite);
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(suite.join("tests/html-manifest.jsonld")).unwrap())
            .unwrap();
    let base_iri = manifest["baseIri"].as_str().unwrap();
    let cases = manifest["sequence"].as_array().unwrap();
    assert_eq!(cases.len(), 50);

    let mut rows = Vec::with_capacity(cases.len());
    let mut exact_operation = 0usize;
    let mut graph_equal = 0usize;
    let mut html_comparable = 0usize;
    let mut expected_errors = 0usize;
    let mut ungraded_errors = 0usize;
    let mut unsupported_content_types = 0usize;
    for case in cases {
        let id = case["@id"].as_str().unwrap();
        let types = case["@type"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        let operation = types
            .iter()
            .find(|kind| {
                kind.ends_with("ExpandTest")
                    || kind.ends_with("CompactTest")
                    || kind.ends_with("FlattenTest")
                    || kind.ends_with("ToRDFTest")
            })
            .copied()
            .unwrap_or("unknown");
        let input_ref = case["input"].as_str().unwrap();
        let (input_path, target) = input_ref
            .split_once('#')
            .map_or((input_ref, None), |(path, fragment)| (path, Some(fragment)));
        let input_url = Url::parse(base_iri).unwrap().join(input_path).unwrap();
        let input_path = suite.join("tests").join(input_path);
        let html = std::fs::read_to_string(&input_path).unwrap();
        let dom = genet_static_dom::StaticDocument::parse(&html);
        let all = extract_json_ld_blocks(&dom, &JsonLdScriptSelection::All).unwrap();
        let extract_all_scripts = case["option"]["extractAllScripts"]
            .as_bool()
            .unwrap_or_else(|| operation.ends_with("ToRDFTest"));
        let selection = JsonLdScriptSelection::for_html_options(target, extract_all_scripts);
        let effective_url = Url::parse(input_url.as_str()).unwrap();
        let fallback_base = case["option"]["base"]
            .as_str()
            .map(Url::parse)
            .transpose()
            .unwrap()
            .unwrap_or(effective_url);
        let base = document_base(&dom, &fallback_base);
        let processed = match process_html_json_ld(
            &dom,
            &base,
            &selection,
            JsonLdProcessingStrictness::Strict,
        ) {
            Ok(result) => result,
            Err(JsonLdHtmlError::NoMatchingScript) => {
                assert_eq!(expected_error(case, id), "loading document failed", "{id}");
                expected_errors += 1;
                rows.push(format!(
                    "{id}\t{operation}\tall={}\tselected=0\t{}\tloading-document-failed:strict-selection-match\tpass",
                    all.len(),
                    selection_name(&selection),
                ));
                continue;
            },
            Err(JsonLdHtmlError::InvalidScriptElement { order }) => {
                assert_eq!(expected_error(case, id), "invalid script element", "{id}");
                expected_errors += 1;
                rows.push(format!(
                    "{id}\t{operation}\tall={}\tselected=1\t{}\tinvalid-script-element:extraction-diagnostic-match(order={order})\tpass",
                    all.len(),
                    selection_name(&selection),
                ));
                continue;
            },
            Err(JsonLdHtmlError::Processing { order, message }) => {
                assert_eq!(
                    expected_error(case, id),
                    "invalid script element",
                    "{id}: {message}"
                );
                ungraded_errors += 1;
                rows.push(format!(
                    "{id}\t{operation}\tall={}\tselected=1\t{}\tprocessor-error-ungraded(order={order};message={})",
                    all.len(),
                    selection_name(&selection),
                    message.replace(['\t', '\r', '\n'], " "),
                ));
                continue;
            },
        };
        let actual = processed
            .claims
            .blocks
            .iter()
            .flat_map(|block| block.quads.iter().cloned())
            .collect::<Vec<_>>();

        let expected_ref = case["expect"].as_str().unwrap();
        let expected_path = suite.join("tests").join(expected_ref);
        let expected_bytes = std::fs::read(expected_path).unwrap();
        let expected = if expected_ref.ends_with(".nq") {
            parse_nquads(std::str::from_utf8(&expected_bytes).unwrap(), None)
                .unwrap()
                .quads(View::Live)
                .collect::<Vec<_>>()
        } else {
            parse_jsonld(
                &expected_bytes,
                ContextCache::full(),
                Some(base.as_str()),
                JsonLdOptions {
                    processing_mode: ProcessingMode::JsonLd1_1,
                },
            )
            .unwrap()
            .quads(View::Live)
            .collect::<Vec<_>>()
        };
        assert_graph_equal(id, &actual, &expected);
        let exact = operation.ends_with("ToRDFTest");
        let content_type = case["option"]["contentType"]
            .as_str()
            .unwrap_or("text/html");
        let is_html = content_type == "text/html";
        graph_equal += 1;
        html_comparable += usize::from(is_html);
        unsupported_content_types += usize::from(!is_html);
        exact_operation += usize::from(exact && is_html);
        rows.push(format!(
            "{id}\t{operation}\tall={}\tselected={}\t{}\tgraph-equal\t{}\tcontent-type={content_type}",
            all.len(),
            processed.blocks.len(),
            selection_name(&selection),
            if !is_html {
                "xhtml-unscored-html-parser-graph-equal-diagnostic"
            } else if exact {
                "exact-operation"
            } else {
                "rdf-equivalence-only"
            },
        ));
    }

    assert_eq!(graph_equal + expected_errors + ungraded_errors, 50);
    assert_eq!(exact_operation, 13);
    assert_eq!(graph_equal, 35);
    assert_eq!(html_comparable, 34);
    assert_eq!(expected_errors, 15);
    assert_eq!(unsupported_content_types, 1);
    println!(
        "JSONLD_HTML_SUMMARY suite={SUITE_COMMIT} cases=50 graph_equal={graph_equal} html_comparable={html_comparable} expected_errors={expected_errors} ungraded_errors={ungraded_errors} unsupported_content_type={unsupported_content_types} exact_to_rdf={exact_operation} expand_compact_flatten=RDF_equivalence_only"
    );
    for row in rows {
        println!("JSONLD_HTML_CASE\t{row}");
    }
}

#[test]
fn html_target_fragment_precedes_all_and_percent_decodes() {
    let html = r#"
      <script type="application/ld+json" id="a b">{"@id":"https://example.test/target"}</script>
      <script type="application/ld+json" id="second">{"@id":"https://example.test/second"}</script>
    "#;
    let dom = genet_static_dom::StaticDocument::parse(html);
    let selection = JsonLdScriptSelection::for_html_options(Some("a%20b"), true);
    let selected = extract_json_ld_blocks(&dom, &selection).unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].element_id.as_deref(), Some("a b"));
}

#[test]
#[ignore = "requires the checked-out W3C json-ld-api suite"]
fn html_manifest_base_override_has_a_loss_control() {
    let suite = PathBuf::from(std::env::var_os(SUITE_ENV).expect(SUITE_ENV));
    verify_suite(&suite);
    let html = std::fs::read_to_string(suite.join("tests/html/e019-in.html")).unwrap();
    let dom = genet_static_dom::StaticDocument::parse(&html);
    let selected = extract_json_ld_blocks(&dom, &JsonLdScriptSelection::First).unwrap();
    let address = Url::parse("https://w3c.github.io/json-ld-api/tests/html/e019-in.html").unwrap();
    let claims = process_html_json_ld(
        &dom,
        &Url::parse("http://a.example.com/doc").unwrap(),
        &JsonLdScriptSelection::First,
        JsonLdProcessingStrictness::Strict,
    )
    .unwrap();
    let wrong = process_html_json_ld(
        &dom,
        &Url::parse("https://wrong.invalid/base").unwrap(),
        &JsonLdScriptSelection::First,
        JsonLdProcessingStrictness::Strict,
    )
    .unwrap();
    let expected = parse_jsonld(
        &std::fs::read(suite.join("tests/html/e019-out.jsonld")).unwrap(),
        ContextCache::full(),
        Some(address.as_str()),
        JsonLdOptions::default(),
    )
    .unwrap();
    let expected = expected.quads(View::Live).collect::<Vec<_>>();
    let correct = claims
        .claims
        .blocks
        .iter()
        .flat_map(|block| block.quads.iter().cloned())
        .collect::<Vec<_>>();
    let wrong = wrong
        .claims
        .blocks
        .iter()
        .flat_map(|block| block.quads.iter().cloned())
        .collect::<Vec<_>>();
    assert_graph_equal("te019-base", &correct, &expected);
    assert_ne!(
        canonical(&correct),
        canonical(&wrong),
        "wrong-base control must fail graph comparison"
    );
    println!(
        "JSONLD_HTML_CONTROL\tte019\tcorrect-base=graph-equal\twrong-base=graph-different\tselected={}",
        selected.len()
    );
}

fn assert_graph_equal(id: &str, actual: &[Quad], expected: &[Quad]) {
    assert_eq!(canonical(actual), canonical(expected), "{id}");
}

fn canonical(quads: &[Quad]) -> String {
    canonicalize_quads(quads, &CanonOptions::default())
        .expect("W3C fixture graph is canonicalizable")
        .nquads
}

fn selection_name(selection: &JsonLdScriptSelection) -> String {
    match selection {
        JsonLdScriptSelection::First => "first".into(),
        JsonLdScriptSelection::All => "all".into(),
        JsonLdScriptSelection::Targeted(id) => format!("target:{id}"),
    }
}

fn expected_error<'a>(case: &'a Value, id: &str) -> &'a str {
    case["expectErrorCode"].as_str().unwrap_or_else(|| {
        panic!("{id}: strict processor returned an error but manifest has no expectErrorCode")
    })
}

fn verify_suite(suite: &std::path::Path) {
    let output = std::process::Command::new("git")
        .args(["-C", suite.to_str().unwrap(), "rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(output.status.success(), "could not read W3C suite revision");
    let commit = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    assert_eq!(commit, SUITE_COMMIT, "W3C fixture checkout moved");
    let output = std::process::Command::new("git")
        .args([
            "-C",
            suite.to_str().unwrap(),
            "status",
            "--porcelain",
            "--",
            "tests/html-manifest.jsonld",
            "tests/html",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "could not inspect W3C fixtures");
    assert!(
        output.stdout.is_empty(),
        "W3C manifest or HTML fixtures are dirty"
    );
}
