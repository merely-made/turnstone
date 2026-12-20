use super::*;

pub fn place_record(app: &App) -> serde_json::Value {
    let contract = crate::place::contract::lifecycle_report(&app.place, crate::denizen::now_ms());
    serde_json::json!({
        "status": app.place.status_lines(),
        "place": place_facts(app),
        "contract": contract,
        "knot_documents": app.knot_documents(),
    })
}
