use uuid::Uuid;

use super::not_shown::NotShown;
use super::*;

const NAMED: &str = "Downloading ";

impl App {
    pub(crate) fn file_record(&self, node: Uuid) -> Option<&serde_json::Value> {
        let facet = periplus::FacetId::new(crate::content_classes::DOWNLOAD_FACET);
        let record = self.graph_runtimes.facets().get(&node, &facet)?;
        let address = self.content_address(node)?;
        (record.get("source_url")?.as_str()? == address).then_some(record)
    }

    pub(super) fn is_file(&self, node: Uuid) -> bool {
        self.content.get(node).is_none() && self.file_record(node).is_some()
    }

    pub(super) fn page_for_file(
        &mut self,
        page: Uuid,
        address: &str,
        name: &str,
    ) -> (Uuid, Vec<Effect>) {
        let graph = self.graph_runtimes.graph_containing_member(page);
        let canvas = graph.and_then(|graph| self.graph_runtimes.canvas(graph));
        if !canvas.is_some_and(|canvas| canvas.member_can_back(page)) {
            self.content.note_closed(page);
            return (page, Vec::new());
        }
        let effects = self.step_page(page, true);
        let canvas = graph.and_then(|graph| self.graph_runtimes.canvas_mut(graph));
        let Some(canvas) = canvas else {
            return (page, effects);
        };
        let selected = canvas.selected_members();
        let file = canvas.open_member_as_new_node(Some(page), address);
        canvas.set_selected_members(&selected);
        let notice = format!("{NAMED}{name}. It is listed in Overview, under Downloads.");
        self.reading.workbench_notice = Some(notice);
        (file, effects)
    }

    pub(super) fn drop_file_notice(&mut self) {
        let notice = &mut self.reading.workbench_notice;
        notice.take_if(|notice| notice.starts_with(NAMED));
    }

    pub(super) fn file_page(&self, node: Uuid, back: bool) -> Option<NotShown> {
        let record = self.file_record(node)?;
        let field = |name| record.get(name).and_then(serde_json::Value::as_str);
        let heading = match field("status") {
            Some("completed") => "This is a file. It is in your downloads.",
            Some("failed") => "This is a file. It could not be saved.",
            Some("storing" | "downloading") => "This is a file. It is being downloaded.",
            _ => "This is a file. Its download was interrupted.",
        };
        let facts = [
            ("Address", field("source_url")),
            ("Saved as", field("destination_path")),
            ("Reason", field("error")),
        ];
        let facts = facts.into_iter();
        let facts = facts.filter_map(|(name, value)| Some(format!("{name}: {}", value?)));
        let back = back.then_some(("Go back", Action::LeaveNotShown(node)));
        let ways = [Some(("Downloads", Action::ShowDownloads)), back];
        Some(NotShown {
            name: "File",
            heading,
            facts: facts.collect(),
            ways: ways.into_iter().flatten().collect(),
            note: None,
            dangerous: false,
        })
    }
}

#[cfg(test)]
#[path = "files/tests.rs"]
mod tests;
