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
    Field { id: String, name: Option<String>, disabled: bool },
    Label(String),
    Button { name: Option<String>, disabled: bool },
    DisabledFieldset,
}

pub(super) fn aria_disabled(element: &ServoLayoutElement<'_>) -> bool {
    element.attribute_as_str(&ns!(), &LocalName::from("aria-disabled"))
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

fn document_title(root: &ServoLayoutNode<'_>) -> Option<String> {
    let title = [local_name!("head"), local_name!("title")]
        .into_iter()
        .try_fold(*root, |parent, tag| parent.dom_children().find(|node| {
            node.as_html_element().is_some_and(|el| el.local_name() == &tag)
        }))?;
    let mut text = String::new();
    for child in title.dom_children().filter(|node| node.is_text_node()) {
        text.push_str(&child.text_content());
    }
    let name = text.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

impl AccessibilityNode {
    pub(in crate::accessibility) fn update_document_name(
        &mut self,
        root: &ServoLayoutNode<'_>,
        update: &mut AccessibilityUpdate,
    ) {
        if self.role() == Role::RootWebArea {
            self.update_label(document_title(root).as_deref(), update);
        }
    }

    fn update_label(&mut self, label: Option<&str>, update: &mut AccessibilityUpdate) {
        self.set_label(label);
        if self.dirty_state.updated() {
            update.add(self);
        }
    }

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
        let disabled = attr("disabled").is_some() || aria_disabled(element);
        let control = match self.html_tag() {
            Some("fieldset") if disabled => Some(Control::DisabledFieldset),
            Some("button") => {
                if implicit_role {
                    role = Role::Button;
                }
                Some(Control::Button { name, disabled })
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
                    disabled,
                })
            },
            _ => None,
        };
        let mut damage = self.set_role(role);
        if self.control.as_deref() != control.as_ref() {
            self.control = control.map(Box::new);
            damage.insert(LocalAccessibilityDamage::SubtreeChanged);
        }
        if !matches!(
            self.control.as_deref(),
            Some(Control::Button { .. } | Control::Field { .. })
        ) {
            self.set_interactive(disabled, false);
        }
        damage
    }

    pub(super) fn set_interactive(&mut self, disabled: bool, clickable: bool) {
        if disabled != self.accesskit_node.is_disabled() {
            if disabled {
                self.accesskit_node.set_disabled();
            } else {
                self.accesskit_node.clear_disabled();
            }
            self.dirty_state |= DirtyState::Updated;
        }
        if clickable && !disabled {
            self.add_action(Action::Click);
        } else {
            self.remove_action(Action::Click);
        }
    }

    pub(in crate::accessibility) fn resolve_content(
        root: &ArcRefCell<Self>,
        update: &mut AccessibilityUpdate,
    ) {
        // Walk in reading order, including labels that follow their control.
        // No DOM pointers or ID associations survive a change of document.
        let mut pending = vec![(root.clone(), false, None, false)];
        let mut labels = Vec::new();
        let mut targets = FxHashMap::default();
        let mut runs = Vec::new();
        let mut fields = Vec::new();
        while let Some((current, named, implicit, inherited_disabled)) = pending.pop() {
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
                Some(Control::Button { disabled, .. }) => {
                    let disabled = *disabled || inherited_disabled;
                    node.set_interactive(disabled, true);
                },
                Some(Control::Field { id, disabled, .. }) => {
                    let disabled = *disabled || inherited_disabled;
                    if !id.is_empty() {
                        targets.entry(id.clone()).or_insert(fields.len());
                    }
                    if let Some(index) = parent_label {
                        labels[index].2.get_or_insert(fields.len());
                    }
                    fields.push((current.clone(), Vec::new()));
                    owns_text = true;
                    node.set_interactive(disabled, false);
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
            let fieldset = matches!(node.control.as_deref(), Some(Control::DisabledFieldset));
            let legend = if fieldset {
                node.children().position(|child| child.borrow().html_tag() == Some("legend"))
            } else {
                None
            };
            for (index, child) in node.child_nodes.iter().enumerate().rev() {
                let disabled = inherited_disabled || (fieldset && Some(index) != legend);
                pending.push((child.clone(), owns_text, parent_label, disabled));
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
            node.update_label(label.as_deref(), update);
        }
    }
}
