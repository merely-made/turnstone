use super::*;

impl Choice {
    pub(super) fn of(app: &App) -> Self {
        Self::for_graph(
            app,
            app.scene_command_pane()
                .and_then(|pane| app.graph_for_pane(pane)),
        )
    }

    pub(super) fn for_graph(app: &App, graph: Option<crate::panes::GraphId>) -> Self {
        let canvas = graph
            .and_then(|graph| app.graph_runtimes.canvas(graph))
            .unwrap_or(&app.graph_runtimes);
        let readback = Readback::of(canvas);
        let fields = graphshell_host::field_inspection::field_roster(canvas.graph());
        let active_fields = fields.iter().filter(|f| f.is_active()).count();
        let field_summary = if fields.is_empty() {
            "No fields".to_string()
        } else {
            let names: Vec<String> = fields
                .iter()
                .take(3)
                .map(|f| {
                    f.name
                        .clone()
                        .unwrap_or_else(|| format!("Field {}", &f.id.as_uuid().to_string()[..6]))
                })
                .collect();
            let more = if fields.len() > 3 {
                format!(" +{}", fields.len() - 3)
            } else {
                String::new()
            };
            format!(
                "{active_fields}/{} active · {}{more}",
                fields.len(),
                names.join(", ")
            )
        };
        Self {
            named: app.reading.named.controls(&app.project),
            minimums: app.project.minimum_controls(),
            layout: canvas
                .layout_strategy()
                .map(str::to_string)
                .unwrap_or_else(|| FREE_LAYOUT_ID.to_string()),
            readback,
            status: graph
                .and_then(|graph| app.graph_runtimes.get(graph))
                .and_then(|runtime| runtime.physics_status.clone()),
            saved_seed: canvas.has_saved_seed(),
            regions: canvas.strategy_regions().len(),
            refusal: app.physics_refusal().map(ToString::to_string),
            field_summary,
        }
    }
}
