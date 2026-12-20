use graphshell_host::goal_surface::{
    CONTEXT_CHARS, GraphFacts, RetainedPages, Snippet, resource_of, snippet, source_id,
};
use crate::app::GraphshellApp;
use eidetic::Hash;
use eidetic::models::recall::{RecallSourceId, RetainedSourceText};
use eidetic::records::{
    KeepingTier, ReviewState, SuggestionProducerKind, SuggestionLedger, TagIdentity,
    TagSuggestionReviewV1, TagSuggestionV1, accept, reject, review_state,
};
use eidetic_search::{TagConcept, TagSuggestSettings, suggest_tags};
use kernel::graph::resource_tag_admission::{AcceptedTagSuggestion, TagAdmission};
use muniment::Backend;
use std::collections::BTreeSet;
use uuid::Uuid;

pub const MAX_PER_RUN: usize = 200;

#[derive(Clone, Debug, PartialEq)]
pub struct Produced {
    pub run: String,
    pub suggestions: Vec<TagSuggestionV1>,
    pub sources: usize,
    pub concepts: usize,
}

pub fn produce(
    pages: &RetainedPages,
    facts: &GraphFacts,
    scope: Option<&BTreeSet<RecallSourceId>>,
    run: &str,
) -> Result<Produced, String> {
    let owner = pages.owner();
    let sources: Vec<RetainedSourceText> = pages
        .sources()
        .into_iter()
        .filter(|(source, _)| scope.is_none_or(|wanted| wanted.contains(source)))
        .filter_map(|(source, page)| {
            Some(RetainedSourceText {
                text: page.versions.get(&page.current)?.clone(),
                version: page.current.clone(),
                title: page.title.clone(),
                source,
            })
        })
        .collect();
    let concepts: Vec<TagConcept> = facts
        .concepts()
        .iter()
        .map(|c| TagConcept {
            tag: TagIdentity {
                owner: c.owner.clone(),
                concept: c.iri.clone(),
            },
            label: c.label.clone(),
        })
        .collect();
    let existing: Vec<(RecallSourceId, TagIdentity)> = facts
        .tagged()
        .iter()
        .filter_map(|(resource, iri)| {
            let concept = facts.concepts().iter().find(|c| &c.iri == iri)?;
            Some((
                source_id(owner, *resource),
                TagIdentity {
                    owner: concept.owner.clone(),
                    concept: iri.clone(),
                },
            ))
        })
        .collect();
    let mut suggestions = suggest_tags(&sources, &concepts, &existing, run, &TagSuggestSettings::default())
        .map_err(|e| format!("{e:?}"))?;
    suggestions.truncate(MAX_PER_RUN);
    Ok(Produced {
        run: run.to_owned(),
        suggestions,
        sources: sources.len(),
        concepts: concepts.len(),
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub suggestions: Vec<TagSuggestionV1>,
    pub reviews: Vec<TagSuggestionReviewV1>,
}

pub async fn read<B: Backend>(backend: B) -> Result<Held, String> {
    let ledger = SuggestionLedger::open(backend).await.map_err(|e| format!("{e:?}"))?;
    Ok(Held {
        suggestions: ledger.suggestions().to_vec(),
        reviews: ledger.reviews().to_vec(),
    })
}

pub async fn record<B: Backend>(backend: B, batch: Vec<TagSuggestionV1>) -> Result<usize, String> {
    let mut ledger = SuggestionLedger::open(backend).await.map_err(|e| format!("{e:?}"))?;
    let mut new = 0;
    for suggestion in batch {
        let (_, recorded) = ledger.record_suggestion(suggestion).await.map_err(|e| format!("{e:?}"))?;
        new += usize::from(recorded == eidetic::records::Recorded::New);
    }
    Ok(new)
}

pub fn reviewer<B: Backend>(app: &GraphshellApp<B>) -> String {
    app.host.graph().write_author().asserter_iri()
}

pub async fn reject_one<B: Backend>(
    backend: B,
    id: &str,
    reviewer: &str,
    at_unix_micros: i64,
) -> Result<(), String> {
    let id = Hash::parse(id).map_err(|e| format!("{e:?}"))?;
    let mut ledger = SuggestionLedger::open(backend).await.map_err(|e| format!("{e:?}"))?;
    let held = ledger.get(&id).ok_or("that suggestion is not in the ledger")?.clone();
    let review = reject(&held, reviewer, at_unix_micros, None);
    ledger.record_review(review).await.map_err(|e| format!("{e:?}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepted {
    Added,
    AlreadyHeld,
}

pub async fn accept_one<B: pandect::graph_session::LegacyTransactionBackend>(
    app: &mut GraphshellApp<B>,
    ledger_backend: B,
    owner: &str,
    id: &str,
    at_unix_micros: i64,
    saved_at_secs: u64,
) -> Result<(Accepted, Uuid), String> {
    let id = Hash::parse(id).map_err(|e| format!("{e:?}"))?;
    let mut ledger = SuggestionLedger::open(ledger_backend).await.map_err(|e| format!("{e:?}"))?;
    let held = ledger.get(&id).ok_or("that suggestion is not in the ledger")?.clone();
    let reviewer = reviewer(app);
    let (review, draft) = accept(&held, &reviewer, at_unix_micros);
    let resource = resource_of(owner, &draft.subject).ok_or("the suggestion names a page from another owner")?;
    let facts = GraphFacts::read(app.host.graph());
    let concept = facts
        .concept(&draft.concept.owner, &draft.concept.concept)
        .ok_or("the tag concept is no longer in the graph")?
        .clone();
    let admission = app
        .host
        .mutate_product_graph(|graph| {
            graph.admit_accepted_tag_suggestion(
                resource,
                &AcceptedTagSuggestion {
                    concept_owner_iri: concept.owner,
                    concept_iri: concept.iri,
                    concept_label: Some(concept.label),
                    asserter_iri: draft.asserter.clone(),
                    suggestion_hash_hex: draft.cites_suggestion.to_hex(),
                },
            )
        })
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:?}"))?;
    app.mount_local().map_err(|e| e.to_string())?;
    app.host.persist(saved_at_secs).await.map_err(|e| e.to_string())?;
    ledger.record_review(review).await.map_err(|e| format!("{e:?}"))?;
    let member = app
        .host
        .graph()
        .surface_ids_showing_resource(resource)
        .first()
        .copied()
        .ok_or("no object shows the tagged page")?;
    Ok((
        match admission {
            TagAdmission::Added => Accepted::Added,
            TagAdmission::AlreadyHeld => Accepted::AlreadyHeld,
        },
        member,
    ))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SuggestionRow {
    pub id: String,
    pub address: String,
    pub title: Option<String>,
    pub concept: String,
    pub producer: String,
    pub run: String,
    pub version: String,
    pub keeping: &'static str,
    pub score_permille: Option<u16>,
    pub evidence: Vec<Snippet>,
    pub review: Review,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Review {
    Unreviewed,
    Accepted { by: String },
    Rejected { by: String },
}

impl Review {
    pub fn label(&self) -> String {
        match self {
            Self::Unreviewed => "Not reviewed".into(),
            Self::Accepted { by } => format!("Accepted by {by}"),
            Self::Rejected { by } => format!("Rejected by {by}"),
        }
    }
}

fn keeping_label(tier: KeepingTier) -> &'static str {
    match tier {
        KeepingTier::Runtime => "runtime",
        KeepingTier::Rebuildable => "rebuildable",
        KeepingTier::Retained => "retained",
    }
}

pub fn rows(held: &Held, pages: &RetainedPages, facts: &GraphFacts) -> Vec<SuggestionRow> {
    held.suggestions
        .iter()
        .map(|s| {
            let described = pages.describe(&s.subject);
            let text = pages.text_of(&s.subject, &s.subject_version);
            let label = facts
                .concepts()
                .iter()
                .find(|c| c.iri == s.concept.concept && c.owner == s.concept.owner)
                .map_or_else(|| s.concept.concept.clone(), |c| c.label.clone());
            let id = s.id();
            SuggestionRow {
                id: id.to_hex(),
                address: described.as_ref().map_or_else(|| "unknown page".into(), |d| d.0.clone()),
                title: described.and_then(|d| d.1),
                concept: label,
                producer: match &s.producer.kind {
                    SuggestionProducerKind::Rule { name } => format!("{name} {}", s.producer.operation_version),
                    SuggestionProducerKind::Lexical => format!("lexical {}", s.producer.operation_version),
                    SuggestionProducerKind::Model { model, revision } => format!("{model}@{revision}"),
                },
                run: s.run.clone(),
                version: s.subject_version.chars().take(12).collect(),
                keeping: keeping_label(s.keeping),
                score_permille: s.score.map(|score| (score * 1000.0).round() as u16),
                evidence: text
                    .map(|text| {
                        s.evidence
                            .iter()
                            .filter_map(|e| snippet(text, e.start, e.end, CONTEXT_CHARS))
                            .collect()
                    })
                    .unwrap_or_default(),
                review: match review_state(&id, &held.reviews) {
                    ReviewState::Unreviewed => Review::Unreviewed,
                    ReviewState::Accepted { reviewer, .. } => Review::Accepted { by: reviewer },
                    ReviewState::Rejected { reviewer, .. } => Review::Rejected { by: reviewer },
                },
            }
        })
        .collect()
}
