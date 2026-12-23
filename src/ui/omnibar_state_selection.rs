use super::*;

const BULLET: char = '\u{2022}';

impl OmnibarState {
    pub fn selection(&self) -> Option<&Suggestion> {
        self.suggestions
            .get(self.selected)
            .filter(|s| !matches!(s, Suggestion::Hint(_) | Suggestion::Prompt(_)))
    }

    pub fn sensitive(&self) -> bool {
        match &self.mode {
            OmnibarMode::SmolwebInput(SmolwebInputPrompt {
                sensitive: true, ..
            })
            | OmnibarMode::SmolwebSubmission(SmolwebSubmissionPrompt {
                stage: SmolwebSubmissionStage::Token,
                ..
            }) => true,
            OmnibarMode::MicronForm(MicronFormPrompt {
                stage: MicronFormStage::Field(index),
                form,
                ..
            }) => form
                .fields()
                .get(*index)
                .is_some_and(|field| field.masked()),
            _ => false,
        }
    }

    pub fn holds_lines(&self) -> bool {
        match &self.mode {
            OmnibarMode::SmolwebInput(prompt) => !prompt.sensitive,
            OmnibarMode::SmolwebSubmission(prompt) => prompt.stage == SmolwebSubmissionStage::Body,
            OmnibarMode::MicronForm(MicronFormPrompt {
                stage: MicronFormStage::Field(index),
                form,
                ..
            }) => form.fields().get(*index).is_some_and(|field| {
                matches!(field.kind, nematic::micron::syntax::FieldKind::Text { rows: Some(rows), .. } if rows > 1)
            }),
            _ => false,
        }
    }

    pub fn shown(&self) -> cambium::TextInput {
        let masked = self.sensitive();
        let show = |text: &str| match masked {
            true => BULLET.to_string().repeat(text.chars().count()),
            false => text.to_owned(),
        };
        let place = |text: &str, byte: usize| match masked {
            true => text[..byte].chars().count() * BULLET.len_utf8(),
            false => byte,
        };
        let text = self.text();
        let mut shown = cambium::TextInput::new(show(text));
        let held = self.input.caret_selection();
        let end = |at: cambium::CaretPosition| cambium::CaretPosition {
            byte: place(text, at.byte),
            affinity: at.affinity,
        };
        shown.set_caret_selection(cambium::CaretSelection {
            anchor: end(held.anchor),
            focus: end(held.focus),
        });
        if let Some(composition) = self.input.composition() {
            let typed = composition.text.as_str();
            shown.set_composition(
                show(typed),
                composition
                    .selection
                    .map(|(from, to)| (place(typed, from), place(typed, to))),
            );
        }
        shown
    }
}
