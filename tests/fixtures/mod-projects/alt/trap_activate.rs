wit_bindgen::generate!({
    path: "wit",
    world: "document-core",
});

struct Component;

impl Guest for Component {
    fn activate() {
        panic!("trap_activate: activate refuses");
    }

    fn deactivate() {}

    async fn handle_event(_ev: Event) -> Result<ApplyBatch, TurnError> {
        Ok(ApplyBatch { expected_revision: 0, changes: Vec::new() })
    }
}

export!(Component);
