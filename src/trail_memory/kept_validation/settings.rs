use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Query {
    rows: Option<usize>,
    time: Option<std::time::Duration>,
    memory: Option<usize>,
}

impl From<mere::query::QueryLimits> for Query {
    fn from(l: mere::query::QueryLimits) -> Self {
        Self {
            rows: l.rows,
            time: l.time,
            memory: l.memory,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Settings {
    ShEx {
        reasons: usize,
        query: Query,
    },
    Shacl {
        edition: mere_shacl::Edition,
        disallows: Option<Vec<String>>,
        as_rdf: bool,
        query: Query,
        work: mere_shacl::ValidationLimits,
        rule_passes: Option<usize>,
        rule_statements: Option<usize>,
    },
}

impl Settings {
    pub(super) fn shacl(
        options: &mere_shacl::ValidationOptions,
        run: &mere_shacl::ValidationRun,
        eval: Option<&mere::rules::EvalOptions>,
    ) -> Self {
        Self::Shacl {
            edition: options.edition,
            disallows: options
                .conformance_disallows
                .as_ref()
                .map(|list| list.iter().map(|i| i.as_str().to_owned()).collect()),
            as_rdf: options.as_rdf,
            query: options.limits.into(),
            work: run.limits(),
            rule_passes: eval.map(|e| e.max_passes_per_stratum),
            rule_statements: eval.and_then(|e| e.max_statements),
        }
    }
}
