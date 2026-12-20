use super::*;

pub fn load_session_graph(data_root: &Path) -> Option<Graph> {
    match try_load_session_graph(data_root) {
        Ok(input) => input.map(|input| input.graph),
        Err(error) => {
            tracing::warn!(%error, "session graph load refused");
            None
        },
    }
}
