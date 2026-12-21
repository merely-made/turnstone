use super::*;

pub fn workbench_cells(app: &App) -> Vec<String> {
    let label_of = |member: uuid::Uuid| -> String {
        let member = app.workbench_owner_pane().map_or(member, |pane| {
            app.live_document(app.read_target(pane, member))
        });
        app.graph_runtimes
            .graph()
            .nodes()
            .find(|(_, n)| n.id == member)
            .map(|(_, n)| {
                if n.title.trim().is_empty() {
                    n.url().to_string()
                } else {
                    n.title.clone()
                }
            })
            .unwrap_or_else(|| member.to_string())
    };
    app.active_workbench()
        .into_iter()
        .flat_map(|workbench| workbench.slot_views())
        .map(|slot| {
            slot.members
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let label = label_of(*m);
                    if i == slot.active {
                        format!("{label}*")
                    } else {
                        label
                    }
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect()
}
