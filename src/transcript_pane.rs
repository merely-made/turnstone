use std::cell::RefCell;
use std::rc::Rc;

use cambium::{
    AnyView, DomHandle, GenetAppRunner, GenetCtx, GenetElement, ListRow, ListSection, PointerClick,
    el, sectioned_list,
};
use genet_scripted_dom::ScriptedDom;
use layout_dom_api::LayoutDom;

use crate::shell_services::{
    EntryPrivacy, ShellEntry, ShellEntryId, ShellInput, ShellIntent, ShellOutcome, ShellTranscript,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranscriptPaneAction {
    Repeat(ShellEntryId),
}

impl cambium::Action for TranscriptPaneAction {}

#[derive(Clone, Debug, PartialEq)]
struct TranscriptRow {
    id: ShellEntryId,
    input: String,
    outcome: String,
    repeatable: bool,
}

struct TranscriptState {
    rows: Vec<TranscriptRow>,
}

type TranscriptView =
    Box<dyn AnyView<TranscriptState, TranscriptPaneAction, GenetCtx, GenetElement>>;
type TranscriptRunner = GenetAppRunner<
    TranscriptState,
    fn(&TranscriptState) -> TranscriptView,
    TranscriptView,
    TranscriptPaneAction,
>;

fn input_text(entry: &ShellEntry) -> String {
    match &entry.input {
        ShellInput::Redacted { label } => format!("{label} (redacted)"),
        ShellInput::Omnibar(text) => match entry.privacy {
            EntryPrivacy::Redacted => "(redacted)".to_string(),
            EntryPrivacy::Ordinary => text.clone(),
        },
    }
}

fn outcome_text(entry: &ShellEntry) -> String {
    describe_outcome(&entry.outcome)
}

fn describe_outcome(outcome: &ShellOutcome) -> String {
    match outcome {
        #[cfg(feature = "authoring")]
        ShellOutcome::Compound { note, link } => {
            use authoring_host::Outcome;
            let link = match link {
                Outcome::Applied(_) | Outcome::Durable(_) => "linked".to_string(),
                Outcome::Unattempted => "not attempted".into(),
                Outcome::Stale => "Map changed".into(),
                Outcome::Refused(reason) => format!("refused: {reason}"),
                Outcome::Submitted | Outcome::Accepted => "awaiting confirmation".into(),
            };
            format!("Note: {} · Link: {link}", describe_outcome(note))
        },
        #[cfg(feature = "authoring")]
        ShellOutcome::Unattempted => "not attempted".into(),
        ShellOutcome::Pending => "running".to_string(),
        #[cfg(feature = "authoring")]
        ShellOutcome::AppendPresent { .. } => {
            crate::knot_authoring::KnotClipStatus::UNCORRELATED.into()
        },
        #[cfg(feature = "authoring")]
        ShellOutcome::SavedWithoutContinuity { .. } => {
            "Passage and citation saved. Earlier passage tracking failed.".into()
        },
        #[cfg(feature = "authoring")]
        ShellOutcome::SavedWithoutCitation { .. } => {
            crate::knot_authoring::KnotClipStatus::MISSING_CITATION.into()
        },
        #[cfg(feature = "authoring")]
        ShellOutcome::Unconfirmed => crate::knot_authoring::KnotClipStatus::Unconfirmed.label(),
        #[cfg(feature = "authoring")]
        ShellOutcome::Cancelled => "cancelled".into(),
        ShellOutcome::Completed { summary } => summary.clone(),
        ShellOutcome::Rejected { message } => format!("refused: {message}"),
    }
}

fn intent_text(entry: &ShellEntry) -> String {
    match &entry.resolved_intent {
        ShellIntent::SelectNode { url } => format!("select {url}"),
        ShellIntent::Navigate { url } => format!("go {url}"),
        ShellIntent::Command { label, .. } => label.clone(),
    }
}

fn row_input(entry: &ShellEntry) -> String {
    #[cfg(feature = "authoring")]
    if matches!(
        &entry.resolved_intent,
        ShellIntent::Command {
            action: crate::action::Action::ClipAndLink,
            ..
        }
    ) {
        return crate::app::notebook::LINK.label.into();
    }
    #[cfg(feature = "authoring")]
    if matches!(
        &entry.resolved_intent,
        ShellIntent::Command {
            action: crate::action::Action::ClipToNotebook { .. },
            ..
        }
    ) {
        // Show the result before a long command label pushes it off screen.
        return crate::app::notebook::operation(false).label.into();
    }
    format!("{} - {}", input_text(entry), intent_text(entry))
}

fn rows_from(transcript: &ShellTranscript) -> Vec<TranscriptRow> {
    let mut rows: Vec<TranscriptRow> = transcript
        .entries()
        .map(|entry| TranscriptRow {
            id: entry.id,
            input: row_input(entry),
            outcome: outcome_text(entry),
            repeatable: entry.repeatable(),
        })
        .collect();
    rows.reverse();
    rows
}

fn transcript_pane_view(state: &TranscriptState) -> TranscriptView {
    let rows: Vec<ListRow> = state
        .rows
        .iter()
        .map(|row| {
            let text = format!("{} - {}", row.input, row.outcome);
            if !row.repeatable {
                ListRow::muted(text)
            } else {
                ListRow::action(text)
            }
        })
        .collect();

    let title = if state.rows.is_empty() {
        "No commands yet"
    } else {
        "Recent commands"
    };
    let sections = vec![ListSection::new(title, rows)];
    let list = sectioned_list(
        &sections,
        |state: &mut TranscriptState, _si: usize, ri: usize| -> Option<TranscriptPaneAction> {
            let row = state.rows.get(ri)?;
            row.repeatable
                .then_some(TranscriptPaneAction::Repeat(row.id))
        },
    );

    Box::new(
        el::<_, TranscriptState, TranscriptPaneAction>("div", list)
            .attr("class", "pane command-transcript")
            .attr("style", crate::panes::WHOLE_SLOT),
    )
}

pub struct TranscriptPane {
    dom: DomHandle,
    runner: TranscriptRunner,
    scroll: crate::ui::PaneScroll,
    layout: crate::ui::RetainedLayout,
    mount: Option<cambium::RetainedMount>,
}

impl TranscriptPane {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::new_in(None)
    }

    pub(crate) fn new_in(mount: Option<cambium::RetainedMount>) -> Self {
        let dom: DomHandle = mount
            .as_ref()
            .map(cambium::RetainedMount::dom)
            .unwrap_or_else(|| Rc::new(RefCell::new(ScriptedDom::new())));
        let state = TranscriptState { rows: Vec::new() };
        let runner = TranscriptRunner::new_at(
            dom.clone(),
            mount
                .as_ref()
                .map_or_else(|| dom.borrow().document(), cambium::RetainedMount::node),
            transcript_pane_view as fn(&TranscriptState) -> TranscriptView,
            state,
        );
        Self {
            mount: mount.clone(),
            dom,
            runner,
            scroll: crate::ui::PaneScroll::new(),
            layout: crate::ui::RetainedLayout::new_at(
                mount.as_ref().map(cambium::RetainedMount::node),
            ),
        }
    }

    pub(crate) fn inline_focus(&self) -> Option<genet_scripted_dom::NodeId> {
        self.runner.focus()
    }
    pub(crate) fn focus_inline(&mut self, node: genet_scripted_dom::NodeId) -> bool {
        let Some(mount) = &self.mount else {
            return false;
        };
        if !cambium_rootstock::WindowDom::new(&self.dom.borrow(), mount.node()).contains(node) {
            return false;
        }
        self.runner.set_focus(Some(node));
        true
    }
    pub(crate) fn inline_selector(
        &self,
        selector: &taproot::Selector,
    ) -> Result<Option<(f32, f32)>, &'static str> {
        self.layout.selector_point(&self.dom.borrow(), selector)
    }
    pub(crate) fn key_inline(&mut self, event: cambium::KeyEvent) -> Vec<TranscriptPaneAction> {
        self.runner.dispatch_key(event)
    }
    pub(crate) fn blur_inline(&mut self) {
        self.runner.set_focus(None);
    }
    pub(crate) fn reveal_focus(&mut self) {
        if let Some(node) = self.runner.focus() {
            self.layout
                .reveal(&self.dom.borrow(), node, &mut self.scroll);
        }
    }
    pub(crate) fn inline_accepts_text(&self) -> bool {
        self.layout
            .editable_focus(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_cursor_area(&self) -> Option<(f32, f32, f32, f32)> {
        self.layout
            .cursor_area(&self.dom.borrow(), self.runner.focus())
    }
    pub(crate) fn inline_mount(&self) -> Option<cambium::RetainedMount> {
        self.mount.clone()
    }
    pub(crate) fn unbind_inline(&mut self) {
        self.layout.unbind_inline();
    }
    pub(crate) fn bind_inline(&mut self, layout: &crate::ui::InlineLayoutHandle) {
        if let Some(mount) = &self.mount {
            self.layout.bind_inline(layout, mount);
        }
    }

    pub fn sync(&mut self, transcript: &ShellTranscript) {
        let rows = rows_from(transcript);
        self.runner.update(|state| {
            state.rows = rows;
        });
    }

    pub fn scene(&mut self, w: u32, h: u32, scale: f32) -> netrender::Scene {
        self.layout.set_scale(scale);
        self.layout.scene_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            &mut self.scroll,
        )
    }

    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        self.scroll.nudge(dx, dy);
    }

    pub fn bars_visible(&mut self) -> bool {
        self.scroll.bars_visible()
    }

    pub fn click(&mut self, x: f32, y: f32, w: u32, h: u32) -> Vec<TranscriptPaneAction> {
        let hit = self.layout.hit_test_scrolled(
            &mut self.dom.borrow_mut(),
            crate::ui::CAMBIUM_SHEET,
            w,
            h,
            x,
            y,
            &self.scroll,
        );
        match hit {
            Some(node) => self.runner.dispatch_click(node, PointerClick::at((x, y))),
            None => Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn resolve(&self, sel: &taproot::Selector, rect: [f32; 4]) -> Option<(f32, f32)> {
        if !sel.matches_surface("transcript") {
            return None;
        }
        let dom = self.dom.borrow();
        self.layout
            .first_selector_point(&dom, sel)
            .map(|(x, y)| (rect[0] + x, rect[1] + y))
    }

    pub fn dom_ref(&self) -> std::cell::Ref<'_, ScriptedDom> {
        self.dom.borrow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell_services::ContextSnapshot;

    const RECT: [f32; 4] = [0.0, 0.0, 512.0, 600.0];
    const W: u32 = 512;
    const H: u32 = 600;

    fn ledger() -> ShellTranscript {
        ShellTranscript::default()
    }

    fn completed(transcript: &mut ShellTranscript, url: &str) -> ShellEntryId {
        let id = transcript.record(
            ShellInput::Omnibar(url.to_string()),
            ShellIntent::Navigate {
                url: url.to_string(),
            },
            ContextSnapshot::default(),
            EntryPrivacy::Ordinary,
        );
        transcript.complete(
            id,
            ShellOutcome::Completed {
                summary: format!("opened {url}"),
            },
        );
        id
    }

    fn synced(transcript: &ShellTranscript) -> TranscriptPane {
        let mut pane = TranscriptPane::new();
        pane.sync(transcript);
        let _ = pane.scene(512, 600, 1.0);
        pane
    }

    #[test]
    fn a_recorded_command_appears_and_its_row_repeats_that_entry() {
        let mut transcript = ledger();
        let id = completed(&mut transcript, "mere://field-notes");
        let mut pane = synced(&transcript);

        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("field-notes"),
                RECT,
            )
            .expect("the entry is drawn as a row");

        assert_eq!(
            pane.click(x, y, W, H),
            vec![TranscriptPaneAction::Repeat(id)],
            "activating the row repeats that entry, by id"
        );
    }

    #[test]
    fn a_pending_entry_offers_no_repeat() {
        let mut transcript = ledger();
        transcript.record(
            ShellInput::Omnibar("mere://slow".into()),
            ShellIntent::Navigate {
                url: "mere://slow".into(),
            },
            ContextSnapshot::default(),
            EntryPrivacy::Ordinary,
        );
        let mut pane = synced(&transcript);

        let (x, y) = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("slow"),
                RECT,
            )
            .expect("a pending entry is still shown");
        assert!(
            pane.click(x, y, W, H).is_empty(),
            "a pending row is inert, not repeatable"
        );
    }

    #[cfg(feature = "authoring")]
    #[test]
    fn notebook_partial_save_is_visible_but_cannot_repeat_the_write() {
        let mut transcript = ledger();
        let entry = transcript.record(
            ShellInput::Omnibar("private passage".into()),
            ShellIntent::Command {
                label: "Clip to notebook".into(),
                action: crate::action::Action::ClipToNotebook { choose: false },
            },
            ContextSnapshot::default(),
            EntryPrivacy::Redacted,
        );
        transcript.complete(
            entry,
            ShellOutcome::SavedWithoutCitation {
                revision: "private revision".into(),
            },
        );
        let mut pane = synced(&transcript);
        let row = taproot::Selector::class("list-row");
        let (x, y) = pane
            .resolve(
                &row.clone()
                    .containing("Passage saved. Citation not retained."),
                RECT,
            )
            .unwrap();
        assert!(pane.resolve(&row.containing("private"), RECT).is_none());
        assert!(pane.click(x, y, W, H).is_empty());
        assert!(transcript.replay(entry).is_none());
    }

    #[test]
    fn a_redacted_entry_never_shows_its_input() {
        let mut transcript = ledger();
        let id = transcript.record(
            ShellInput::Omnibar("hunter2-the-secret".into()),
            ShellIntent::Command {
                label: "Unlock vault".into(),
                action: crate::action::Action::OmnibarClose,
            },
            ContextSnapshot::default(),
            EntryPrivacy::Redacted,
        );
        transcript.complete(
            id,
            ShellOutcome::Completed {
                summary: "unlocked".into(),
            },
        );
        let pane = synced(&transcript);

        assert!(
            pane.resolve(
                &taproot::Selector::class("list-row").containing("hunter2"),
                RECT
            )
            .is_none(),
            "the redacted input must not reach the pane's DOM"
        );
        assert!(
            pane.resolve(
                &taproot::Selector::class("list-row").containing("Unlock vault"),
                RECT
            )
            .is_some(),
            "but its label still identifies the row"
        );
    }

    #[test]
    fn the_most_recent_command_leads() {
        let mut transcript = ledger();
        completed(&mut transcript, "mere://first");
        completed(&mut transcript, "mere://second");
        let pane = synced(&transcript);

        let first = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("first"),
                RECT,
            )
            .expect("the older row is drawn");
        let second = pane
            .resolve(
                &taproot::Selector::class("list-row").containing("second"),
                RECT,
            )
            .expect("the newer row is drawn");
        assert!(
            second.1 < first.1,
            "the newer entry sits above the older one ({second:?} vs {first:?})"
        );
    }

    #[test]
    fn an_empty_transcript_names_itself() {
        let pane = synced(&ledger());
        assert!(
            pane.resolve(
                &taproot::Selector::class("list-section-title").containing("No commands yet"),
                RECT
            )
            .is_some()
        );
    }
}
