// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use crate::panes::{PaneSource, SerializedSource, SourceRef, SourceSchemaId};
use serde::Deserialize;

use super::SOURCE_SCHEMA;

#[derive(Deserialize, serde::Serialize)]
pub(super) struct ResidentSource {
    pub(super) domain: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) revision: Option<scenotime::EngineRevision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) target: Option<Destination>,
}

#[derive(Clone, Deserialize, serde::Serialize)]
pub(super) struct Destination {
    pub mere: uuid::Uuid,
    pub session: Option<uuid::Uuid>,
    pub record: Option<uuid::Uuid>,
}

impl Destination {
    /// The address identifies what to look for. Only the live app projection
    /// can confirm which mere, sessions and actions Turnstone actually sees.
    pub(super) fn attach(
        &self,
        model: &mere_view::MereViewModel,
    ) -> Result<Option<mere_view::MereViewRequest>, String> {
        use mere_view::{MereViewRequest, SessionStep};
        if model.mere_id != Some(self.mere) {
            return Err("Turnstone cannot open this mere under its current identity.".into());
        }
        let Some(id) = self.session else {
            return Ok(None);
        };
        let session = model
            .sessions
            .iter()
            .find(|s| s.id.as_uuid() == &id && !s.trashed)
            .ok_or("Turnstone cannot see the requested session.")?;
        if session.attached {
            return Ok(None);
        }
        if !session.steps.contains(&SessionStep::Switch) {
            return Err("Turnstone cannot attach the requested session.".into());
        }
        Ok(Some(MereViewRequest::Session(
            session.id,
            SessionStep::Switch,
        )))
    }
}

pub(crate) fn addressed(tail: &str) -> Result<PaneSource, String> {
    let focus =
        mere_overmap::owner_window::Focus::from_address(tail.split('#').next().unwrap_or(tail))?;
    let domain = focus.domain.ok_or("Missing mere domain.")?.to_string();
    let record = tail
        .split_once('#')
        .map(|(_, id)| id.parse::<uuid::Uuid>())
        .transpose()
        .map_err(|_| "Invalid record ID.")?;
    if record.is_some() && focus.graph.is_none() {
        return Err("A record needs a session.".into());
    }
    let target = match focus.mere_id {
        Some(mere) => Some(Destination {
            mere: mere.0,
            session: focus.graph.map(|s| *s.as_uuid()),
            record,
        }),
        None if tail == domain => None,
        None => return Err("The destination needs a verified mere ID.".into()),
    };
    Ok(encode(ResidentSource {
        domain,
        revision: None,
        target,
    }))
}

/// The domain a resident graph pane's source names; none for another kind of source.
pub(crate) fn domain_of(source: &PaneSource) -> Option<String> {
    let PaneSource::Fixed(SourceRef::External { schema, payload }) = source else {
        return None;
    };
    (schema.as_str() == SOURCE_SCHEMA)
        .then(|| serde_json::from_value::<ResidentSource>(payload.payload.clone()).ok())
        .flatten()
        .map(|source| source.domain)
}

pub(crate) fn source(domain: &str) -> PaneSource {
    source_at(domain, None)
}

pub(crate) fn source_at(domain: &str, revision: Option<scenotime::EngineRevision>) -> PaneSource {
    encode(ResidentSource {
        domain: domain.into(),
        revision,
        target: None,
    })
}

fn encode(value: ResidentSource) -> PaneSource {
    PaneSource::Fixed(SourceRef::External {
        schema: SourceSchemaId::new(SOURCE_SCHEMA),
        payload: SerializedSource {
            version: 1,
            payload: serde_json::to_value(value).expect("a resident graph source serializes"),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_never_substitutes_another_mere_or_session() {
        use mere_view::{MereViewModel, MereViewRequest, SessionEntry, SessionStep};
        let mere = uuid::Uuid::from_u128(1);
        let session = pandect::SessionId::from_uuid(uuid::Uuid::from_u128(2));
        let target = Destination {
            mere,
            session: Some(*session.as_uuid()),
            record: None,
        };
        let mut model = MereViewModel::default();
        model.sessions.push(SessionEntry {
            id: session,
            name: "notes".into(),
            detail: None,
            attached: true,
            trashed: false,
            steps: vec![],
        });
        assert!(target.attach(&model).is_err());
        model.mere_id = Some(mere);
        assert_eq!(target.attach(&model).unwrap(), None);
        model.sessions[0].attached = false;
        assert!(target.attach(&model).is_err());
        model.sessions[0].steps.push(SessionStep::Switch);
        assert_eq!(
            target.attach(&model).unwrap(),
            Some(MereViewRequest::Session(session, SessionStep::Switch))
        );
        model.sessions[0].trashed = true;
        assert!(target.attach(&model).is_err());
    }

    #[test]
    fn exact_live_source_requires_the_mere_and_session() {
        let mere = uuid::Uuid::from_u128(1);
        let session = uuid::Uuid::from_u128(2);
        let record = uuid::Uuid::from_u128(3);
        let PaneSource::Fixed(SourceRef::External { payload, .. }) =
            addressed(&format!("notes@{mere}/{session}#{record}")).unwrap()
        else {
            panic!()
        };
        let restored: ResidentSource = serde_json::from_value(payload.payload).unwrap();
        let target = restored.target.unwrap();
        assert_eq!(
            (target.mere, target.session, target.record),
            (mere, Some(session), Some(record))
        );
        assert!(addressed(&format!("notes/{session}#{record}")).is_err());
        assert!(addressed(&format!("notes@{mere}#{record}")).is_err());
    }

    #[test]
    fn a_live_pane_keeps_the_original_domain_only_source() {
        let original = serde_json::json!({ "domain": "notes" });
        let restored: ResidentSource = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(restored.domain, "notes");
        assert!(restored.revision.is_none());
        let PaneSource::Fixed(SourceRef::External { payload, .. }) = source(&restored.domain)
        else {
            panic!("resident graph sources are external");
        };
        assert_eq!(payload.version, 1);
        assert_eq!(payload.payload, original);
    }
}
