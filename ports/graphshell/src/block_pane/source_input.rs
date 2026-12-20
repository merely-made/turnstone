use super::*;
use cambium::BlockEditor;

impl Pane {
    pub(super) fn source(&self) -> &str {
        self.source_input.text()
    }
    pub(super) fn dirty(&self) -> bool {
        self.source() != self.document.editor.source() || self.document.editor.is_dirty()
    }
    pub(super) fn fresh_input(editor: &dyn BlockEditor) -> TextInput {
        let mut input = TextInput::new(editor.source().to_owned());
        input.set_caret_selection(editor.selection());
        input.record_commands(true);
        input
    }
    pub(super) fn reset_input(&mut self) {
        self.source_input = Self::fresh_input(self.document.editor.as_ref());
    }
    pub(super) fn has_pending_input(&self) -> bool {
        self.source_input.has_commands()
    }
    pub(super) fn push_input(&mut self) {
        for command in self.source_input.take_commands() {
            self.document.editor.apply(command);
        }
    }
    pub(super) fn pull_input(&mut self) {
        if self.source() != self.document.editor.source() {
            self.reset_input();
        }
    }
    pub(super) fn sync_input(&mut self) {
        self.push_input();
        self.pull_input();
    }
    pub(super) fn edit<R>(&mut self, change: impl FnOnce(&mut Document) -> R) -> R {
        self.push_input();
        let result = change(&mut self.document);
        self.pull_input();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::super::editor_tests::pane;
    use super::*;

    fn type_text(pane: &mut Pane, text: &str) {
        for c in text.chars() {
            pane.source_input.apply(TextCommand::Insert(c.to_string()));
        }
    }

    #[test]
    fn widget_undo_runs_through_the_editors_one_journal_at_typing_granularity() {
        let mut pane = pane(None);
        let before = pane.source().to_owned();
        type_text(&mut pane, "abc");
        assert!(pane.dirty());
        pane.source_input.apply(TextCommand::Undo);
        assert!(pane.has_pending_input());
        pane.sync_input();
        assert_eq!(pane.source(), before, "one Ctrl+Z took back the whole run");
        assert_eq!(pane.document.editor.source(), before);
        assert!(!pane.dirty(), "back at the saved text reads clean");
        pane.source_input.apply(TextCommand::Redo);
        pane.sync_input();
        assert!(pane.source().contains("abc"));
        pane.source_input.apply(TextCommand::Move {
            movement: cambium::CaretMove::BufferHome,
            extend: false,
        });
        type_text(&mut pane, "xy");
        pane.source_input.apply(TextCommand::Undo);
        pane.sync_input();
        assert!(pane.source().contains("abc") && !pane.source().contains("xy"));
    }

    #[test]
    fn a_structural_edit_then_widget_undo_is_one_history() {
        let mut pane = pane(None);
        let before = pane.source().to_owned();
        type_text(&mut pane, "!");
        pane.edit(|d| {
            let start = CaretPosition { byte: 0, affinity: CaretAffinity::Downstream };
            d.editor.apply(TextCommand::SetSelection(CaretSelection { anchor: start, focus: start }));
            d.editor.apply(TextCommand::Insert("?".into()))
        });
        assert!(pane.source().contains('?') && pane.source().contains('!'));
        pane.source_input.apply(TextCommand::Undo);
        pane.sync_input();
        assert!(!pane.source().contains('?'), "the edit made through the editor is undone first");
        assert!(pane.source().contains('!'));
        pane.source_input.apply(TextCommand::Undo);
        pane.sync_input();
        assert_eq!(pane.source(), before);
    }
}
