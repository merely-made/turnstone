use chirograph::{PresentationCodec, PresentationOffer, ProjectionSnapshot};
use sceno::InstanceId;
use serde_json::{Value, json};

pub fn decode_content(offer: &PresentationOffer, bytes: &[u8]) -> Option<Value> {
    match offer.codec {
        PresentationCodec::PortableCardV1 => serde_json::from_slice(bytes).ok(),
        PresentationCodec::EditableTextV1 => Some(json!({"text": String::from_utf8_lossy(bytes)})),
        _ => None,
    }
}

pub fn is_readable(offer: &PresentationOffer) -> bool {
    matches!(
        offer.codec,
        PresentationCodec::PortableCardV1 | PresentationCodec::EditableTextV1
    )
}

fn offers(snapshot: &ProjectionSnapshot, index: usize) -> &[PresentationOffer] {
    snapshot
        .presentation
        .offers_for(InstanceId(index as u32))
        .unwrap_or(&[])
}

pub fn digest(
    snapshot: &ProjectionSnapshot,
    content: &mut dyn FnMut(&PresentationOffer) -> Option<Vec<u8>>,
) -> Value {
    let tables = &snapshot.scene.tables;
    let items: Vec<Value> = tables
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| {
            let item = slot.as_ref()?;
            let source = tables
                .sources
                .get(item.source.0 as usize)
                .and_then(Option::as_ref);
            let offers: Vec<Value> = offers(snapshot, index)
                .iter()
                .map(|offer| {
                    let mut body = serde_json::to_value(offer).unwrap_or(Value::Null);
                    let decoded = is_readable(offer)
                        .then(|| content(offer))
                        .flatten()
                        .and_then(|bytes| decode_content(offer, &bytes));
                    if let Some(decoded) = decoded {
                        body["content"] = decoded;
                    }
                    body
                })
                .collect();
            Some(json!({
                "instance": index,
                "source": source,
                "visible": item.visible,
                "offers": offers,
            }))
        })
        .collect();
    let relations: Vec<Value> = tables
        .relations
        .iter()
        .flatten()
        .map(
            |relation| json!({"from": relation.from.0, "to": relation.to.0, "kind": relation.kind}),
        )
        .collect();
    json!({
        "session": snapshot.session.0,
        "epoch": snapshot.scene.epoch.0,
        "revision": snapshot.scene.revision.0,
        "items": items,
        "relations": relations,
    })
}

pub fn actions(snapshot: &ProjectionSnapshot) -> Vec<Value> {
    let tables = &snapshot.scene.tables;
    let mut rows = Vec::new();
    for (index, slot) in tables.items.iter().enumerate() {
        let Some(item) = slot else { continue };
        let source = tables
            .sources
            .get(item.source.0 as usize)
            .and_then(Option::as_ref);
        for offer in offers(snapshot, index) {
            for action in &offer.semantics.actions {
                rows.push(json!({
                    "instance": index,
                    "source": source,
                    "intent": action.intent.0,
                    "label": action.label,
                    "explanation": action.explanation,
                    "payload_schema": action.payload_schema,
                    "input_form": action.input_form,
                    "effect": action.effect,
                }));
            }
        }
    }
    rows
}
