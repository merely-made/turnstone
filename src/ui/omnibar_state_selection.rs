use super::*;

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

    pub fn presented_text(&self) -> String {
        if self.sensitive() {
            "\u{2022}".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }

    pub fn presented_cursor(&self) -> usize {
        if self.sensitive() {
            self.text[..self.cursor].chars().count() * '\u{2022}'.len_utf8()
        } else {
            self.cursor
        }
    }

    pub fn presented_preedit(&self) -> Option<String> {
        self.preedit.as_ref().map(|preedit| {
            if self.sensitive() {
                "\u{2022}".repeat(preedit.chars().count())
            } else {
                preedit.clone()
            }
        })
    }

    fn take_selection(&mut self) -> bool {
        let selected = std::mem::take(&mut self.all_selected) && !self.text.is_empty();
        if selected {
            self.text.clear();
            self.cursor = 0;
        }
        selected
    }

    pub fn insert_str(&mut self, s: &str) {
        self.take_selection();
        self.text.insert_str(self.cursor, s);
        self.cursor += s.len();
    }

    pub fn backspace(&mut self) -> bool {
        if self.take_selection() {
            return true;
        }
        match self.text[..self.cursor].char_indices().last() {
            Some((i, _)) => {
                self.text.remove(i);
                self.cursor = i;
                true
            },
            None => false,
        }
    }

    pub fn delete_forward(&mut self) -> bool {
        if self.take_selection() {
            return true;
        }
        if self.cursor < self.text.len() {
            self.text.remove(self.cursor);
            true
        } else {
            false
        }
    }

    pub fn move_caret(&mut self, m: crate::action::CaretMove) {
        use crate::action::CaretMove;
        if std::mem::take(&mut self.all_selected) {
            self.cursor = match m {
                CaretMove::Home | CaretMove::Left => 0,
                CaretMove::End | CaretMove::Right => self.text.len(),
            };
            return;
        }
        self.cursor = match m {
            CaretMove::Home => 0,
            CaretMove::End => self.text.len(),
            CaretMove::Left => self.text[..self.cursor]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0),
            CaretMove::Right => self.text[self.cursor..]
                .chars()
                .next()
                .map(|c| self.cursor + c.len_utf8())
                .unwrap_or(self.cursor),
        };
    }
}
