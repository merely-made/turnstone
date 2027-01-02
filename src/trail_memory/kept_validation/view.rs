use super::*;

pub(super) fn report_view(input: ReportInput<'_>, execution: original::Execution) -> Report {
    let ReportInput {
        id,
        projection,
        pack_label,
        origin,
        capture,
        page,
        historical,
        revisions,
        shapes,
        schemas,
    } = input;
    let (conforms, entries): (_, Vec<_>) = match &projection {
        Projection::Saved { .. } => unreachable!("only for a new check"),
        Projection::Shacl(validation) => {
            let report = validation.report();
            (
                report.conforms,
                report
                    .findings
                    .iter()
                    .map(|finding| {
                        (
                            &finding.focus_node,
                            Some((validation.as_ref(), finding)),
                            ValidationFinding {
                                focus_node: finding.focus_node.to_string(),
                                path: finding.path.as_ref().map(ToString::to_string),
                                severity: finding.severity.clone(),
                                message: finding.message.clone(),
                            },
                        )
                    })
                    .collect(),
            )
        },
        Projection::ShEx { report, .. } => (
            report.conforms,
            report
                .findings
                .iter()
                .map(|finding| {
                    let mut reasons: Vec<_> =
                        finding.reasons.iter().map(ToString::to_string).collect();
                    if finding.more {
                        reasons.push("Additional reasons omitted".into());
                    }
                    (
                        &finding.node,
                        None,
                        ValidationFinding {
                            focus_node: finding.node.to_string(),
                            path: None,
                            severity: "ShEx".into(),
                            message: Some(format!("{}: {}", finding.shape, reasons.join("; "))),
                        },
                    )
                })
                .collect(),
        ),
    };
    let kept = projection.kept();
    let mut sources = inference_evidence::Sources::new(&kept.claims, schemas);
    let mut orders = BTreeSet::new();
    let findings = entries
        .into_iter()
        .map(|(focus, shacl, finding)| {
            let path = shacl.and_then(|(_, item)| item.path.as_ref()?.predicate());
            let mut evidence: Vec<ValidationEvidence<u64>> = Vec::new();
            for block in kept.evidence_for(focus, path) {
                let statements = block
                    .quads
                    .iter()
                    .filter(|quad| {
                        quad.object == *focus || oxrdf::Term::from(quad.subject.clone()) == *focus
                    })
                    .take(8)
                    .map(|quad| DetailRow::new("Claim", quad.to_string()));
                if let Some(item) = evidence.iter_mut().find(|item| item.id == block.order) {
                    let rows = &mut item.detail.rows;
                    for row in statements.collect::<Vec<_>>() {
                        if !rows.contains(&row) {
                            rows.push(row);
                        }
                    }
                    continue;
                }
                let mut rows = vec![
                    DetailRow::new("Source", origin),
                    DetailRow::new("Capture", capture),
                ];
                rows.extend(statements);
                evidence.push(ValidationEvidence {
                    id: block.order,
                    detail: DetailSection::new(name_at(&kept.claims, block.order), rows),
                });
            }
            let mut proofs = Vec::new();
            if let Some((validation, item)) = shacl {
                inference_evidence::attach(
                    &mut evidence,
                    validation,
                    item,
                    shapes,
                    &mut sources,
                    &mut proofs,
                );
            }
            orders.extend(evidence.iter().map(|item| item.id));
            FindingView {
                finding,
                evidence,
                proofs,
                fields: Vec::new(),
            }
        })
        .collect();
    let claims = claim_preview(&kept.claims);
    let diagnostics = kept.claims.diagnostics.iter().map(diagnostic).collect();
    let blocks = source_blocks(page, &kept.claims, &sources.on_the_page(orders));
    let (schema_blocks, schema_files) = sources.finish();
    Report {
        id,
        entry: execution.id,
        execution: Some(execution),
        retry: None,
        save_error: None,
        origin: origin.into(),
        blocks,
        conforms,
        projection,
        historical,
        revisions,
        pack_label,
        claims,
        diagnostics,
        findings,
        schema_blocks,
        schema_files,
    }
}
