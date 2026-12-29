use super::*;

/// The question when one capsule has more than one login (machine joining D25).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeminiLoginPrompt {
    pub persona: [u8; 32],
    pub origin: String,
    pub in_use: [u8; 32],
    pub others: Vec<[u8; 32]>,
}

impl GeminiLoginPrompt {
    pub fn rows(&self) -> Vec<Suggestion> {
        let keep = |label: String, public_key: [u8; 32]| Suggestion::Act {
            label,
            action: crate::action::Action::KeepGeminiLogin {
                origin: self.origin.clone(),
                public_key,
            },
        };
        let mut rows = vec![
            Suggestion::Prompt(format!(
                "{} has {} logins",
                self.origin,
                self.others.len() + 1
            )),
            Suggestion::Prompt(
                "Keep one everywhere. Forget the others. Esc to decide later."
                    .to_string(),
            ),
            keep(
                format!("Keep the login this machine uses \u{00b7} {}", short(&self.in_use)),
                self.in_use,
            ),
        ];
        rows.extend(self.others.iter().map(|other| {
            keep(
                format!("Keep this other login \u{00b7} {}", short(other)),
                *other,
            )
        }));
        rows
    }
}

fn short(key: &[u8; 32]) -> String {
    key[..4].iter().map(|byte| format!("{byte:02x}")).collect()
}
