wit_bindgen::generate!({
    path: "wit",
    world: "document-core",
});

struct Component;

impl Guest for Component {
    fn activate() {}

    fn deactivate() {}

    async fn handle_event(_ev: Event) -> Result<ApplyBatch, TurnError> {
        panic!("trap_turn: handle_event refuses");
    }
}

export!(Component);
