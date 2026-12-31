/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// Resolve HTML names on the retained, laid-out tree. A raw TextRun is not
// an independently exposed object in AccessKit's platform adapters.
use super::*;

pub(super) fn character_lengths(text: &str) -> Vec<u8> {
    let mut lengths = Vec::new();
    let mut start = 0;
    for end in icu_segmenter::GraphemeClusterSegmenter::new()
        .segment_str(text)
        .skip(1)
    {
        // AccessKit counts UTF-8 bytes in a u8 per character. Split only
        // pathological clusters that cannot fit, always at scalar boundaries.
        if let Ok(len) = u8::try_from(end - start) {
            lengths.push(len);
        } else {
            lengths.extend(text[start..end].chars().map(|c| c.len_utf8() as u8));
        }
        start = end;
    }
    lengths
}

#[derive(PartialEq)]
pub(super) enum Control {
    Field { id: String, name: Option<String> },
    Label(String),
    Button(Option<String>),
}

impl AccessibilityNode {
    pub(super) fn set_control(
        &mut self,
        element: &ServoLayoutElement<'_>,
        role: Option<Role>,
    ) -> LocalAccessibilityDamage {
        let attr = |name: &str| element.attribute_as_str(&ns!(), &LocalName::from(name));
        let name = attr("aria-label")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let implicit_role = role.is_none();
        let mut role = role.unwrap_or(Role::GenericContainer);
        let control = match self.html_tag() {
            Some("button") => {
                if implicit_role {
                    role = Role::Button;
                }
                Some(Control::Button(name))
            },
            Some("label") => Some(Control::Label(attr("for").unwrap_or_default().into())),
            Some("input") => {
                let kind = attr("type").unwrap_or_default().to_ascii_lowercase();
                if implicit_role {
                    role = match kind.as_str() {
                        "" | "text" | "url" | "email" | "tel" => Role::TextInput,
                        "search" => Role::SearchInput,
                        "password" => Role::PasswordInput,
                        _ => Role::GenericContainer,
                    };
                }
                matches!(
                    role,
                    Role::TextInput | Role::PasswordInput | Role::SearchInput
                )
                .then(|| Control::Field {
                    id: attr("id").unwrap_or_default().into(),
                    name,
                })
            },
            _ => None,
        };
        let mut damage = self.set_role(role);
        if self.control.as_deref() != control.as_ref() {
            self.control = control.map(Box::new);
            damage.insert(LocalAccessibilityDamage::SubtreeChanged);
        }
        let disabled = attr("disabled").is_some();
        if disabled != self.accesskit_node.is_disabled() {
            if disabled {
                self.accesskit_node.set_disabled();
            } else {
                self.accesskit_node.clear_disabled();
            }
            self.dirty_state |= DirtyState::Updated;
        }
        // These controls are readable. Do not offer Click, Focus or SetValue:
        // the current ServoGraftSurface refuses accessibility requests.
        damage
    }

    pub(in crate::accessibility) fn resolve_content(
        root: &ArcRefCell<Self>,
        update: &mut AccessibilityUpdate,
    ) {
        // Walk in reading order, including labels that follow their control.
        // No DOM pointers or ID associations survive a change of document.
        let mut pending = vec![(root.clone(), false, None)];
        let mut labels = Vec::new();
        let mut targets = FxHashMap::default();
        let mut runs = Vec::new();
        let mut fields = Vec::new();
        while let Some((current, named, implicit)) = pending.pop() {
            let mut node = current.borrow_mut();
            if node.is_hidden() {
                continue;
            }
            let mut parent_label = implicit;
            let mut owns_text = named || NAME_FROM_CONTENTS_ROLES.contains(&node.role());
            match node.control.as_deref() {
                Some(Control::Label(target)) => {
                    parent_label = Some(labels.len());
                    labels.push((target.clone(), node.rendered_descendants(), None));
                },
                Some(Control::Field { id, .. }) => {
                    if !id.is_empty() {
                        targets.entry(id.clone()).or_insert(fields.len());
                    }
                    if let Some(index) = parent_label {
                        labels[index].2.get_or_insert(fields.len());
                    }
                    fields.push((current.clone(), Vec::new()));
                    owns_text = true;
                },
                _ => {},
            }
            if matches!(node.role(), Role::TextRun | Role::Label) && node.html_tag().is_none() {
                if !owns_text && let Some(index) = parent_label {
                    runs.push((current.clone(), index));
                } else {
                    node.set_role(if owns_text {
                        Role::TextRun
                    } else {
                        Role::Label
                    });
                }
            }
            if node.dirty_state.updated() {
                update.add(&mut node);
            }
            for child in node.children().rev() {
                pending.push((child.clone(), owns_text, parent_label));
            }
        }
        // Only a label actually used as a field name loses its separate
        // static-text stop. Unmatched labels remain readable in place.
        for (target, text, owner) in &mut labels {
            if !target.is_empty() {
                *owner = targets.get(target).copied();
            }
            if let Some(index) = *owner
                && !text.is_empty()
            {
                fields[index].1.push(std::mem::take(text));
            }
        }
        for (run, index) in runs {
            let mut node = run.borrow_mut();
            node.set_role(if labels[index].2.is_some() {
                Role::TextRun
            } else {
                Role::Label
            });
            if node.dirty_state.updated() {
                update.add(&mut node);
            }
        }
        for (current, texts) in fields {
            let mut node = current.borrow_mut();
            let Some(Control::Field { name, .. }) = node.control.as_deref() else {
                continue;
            };
            let label = name
                .clone()
                .or_else(|| (!texts.is_empty()).then(|| texts.join(" ")));
            if let Some(label) = label {
                node.set_label(&label);
            } else {
                node.clear_label();
            }
            if node.dirty_state.updated() {
                update.add(&mut node);
            }
        }
    }
}
