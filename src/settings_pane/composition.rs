use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use cambium::composition::ComponentDescriptor;
#[cfg(test)]
use cambium::composition::ComponentKey;
use cambium::composition_scheduler::{
    CompositionCauseRef, CompositionInputError, CompositionInputSnapshot, CompositionInputs,
    DependencyStamp, InputVector, LocalInputStamp,
};
use cambium::{RetainedComposition, el};
use surface_api::settings::SettingSpec;

use super::{SettingsState, SettingsView};

#[cfg(test)]
pub(super) fn component_key(setting_id: &str) -> ComponentKey {
    ComponentKey(format!("turnstone.setting:{setting_id}"))
}

pub(super) fn managed_rows(state: &SettingsState) -> SettingsView {
    let mut inputs_by_key = BTreeMap::new();
    let mut row_props = BTreeMap::new();
    let mut input_error = None;
    let mut cache = state.presentation_cache.borrow_mut();
    for (key, row) in &state.rows {
        let snapshot = row.session.snapshot();
        let generation = match cache.get(key) {
            Some((previous, generation)) if previous == &snapshot => *generation,
            Some((_, generation)) => match generation.checked_add(1) {
                Some(next) => next,
                None => {
                    input_error.get_or_insert(CompositionInputError::GenerationExhausted);
                    0
                },
            },
            None => 1,
        };
        cache.insert(key.clone(), (snapshot.clone(), generation));
        let label = row_label(&snapshot.observed_spec);
        let vector = match input_vector(state, row, generation) {
            Ok(vector) => vector,
            Err(error) => {
                input_error.get_or_insert(error);
                local_only_input(generation)
            },
        };
        inputs_by_key.insert(key.clone(), vector);
        row_props.insert(key.clone(), (row.session.clone(), label,row.setting_id.clone()));
    }
    cache.retain(|key, _| state.rows.contains_key(key));
    drop(cache);

    let inputs = match CompositionInputs::new(inputs_by_key) {
        Ok(inputs) => inputs,
        Err(error) => {
            input_error = Some(error);
            CompositionInputs::default()
        },
    };
    let previous = state.published_inputs.borrow().clone();
    let input_snapshot = if let Some(queue) = &state.input_queue {
        match publish_inputs(state, queue, &previous, &inputs) {
            Ok(()) => queue.capture(),
            Err(error) => {
                input_error.get_or_insert(error);
                CompositionInputSnapshot::detached(inputs.clone())
            },
        }
    } else {
        CompositionInputSnapshot::detached(inputs.clone())
    };
    *state.input_queue_error.borrow_mut() = input_error;
    *state.published_inputs.borrow_mut() = inputs;
    let attach_inputs = state.input_queue.is_some() && state.input_queue_error.borrow().is_none();

    let rows = Rc::new(row_props);
    let factory = Rc::new(move |descriptor: &ComponentDescriptor| -> SettingsView {
        let key = descriptor.key.clone();
        if let Some((session, label,id)) = rows.get(&key) {
            let callback_key = key.clone();
            Box::new(
                el::<_, SettingsState, ()>(
                    "div",
                    ((id=="omnibar.enter.page").then(||el("div",(
                        super::controls_ui::title("Omnibar"),
                        super::controls_ui::note("Choose where Enter sends plain text. The provider handles web searches.")
                    ))),
                    cambium::setting_row_managed(
                        session,
                        label.clone(),
                        move |state: &mut SettingsState, event| {
                            super::row_commands::row_event(state, &callback_key, event);
                        },
                    )),
                )
                .attr("class", "settings-owned-row")
                .attr("data-setting-instance", key.0),
            )
        } else {
            Box::new(
                el::<_, SettingsState, ()>(
                    "div",
                    format!("Unavailable saved component: {}", descriptor.kind.0),
                )
                .attr("class", "setting-unavailable")
                .attr("role", "status")
                .attr("data-setting-instance", key.0),
            )
        }
    });
    let retained =
        RetainedComposition::<SettingsState, ()>::new(state.arrangement.transaction(), factory)
            .with_collapsed(state.collapsed.clone())
            .with_lifecycle_sink(state.composition_lifecycle.clone());
    if attach_inputs {
        Box::new(retained.with_inputs(input_snapshot))
    } else {
        Box::new(retained)
    }
}

fn row_label(spec: &SettingSpec) -> String {
    super::blocks::label(spec)
}

fn input_vector(
    state: &SettingsState,
    row: &super::RowState,
    generation: u64,
) -> Result<InputVector, CompositionInputError> {
    let mut dependencies = Vec::new();
    if let Some(source) = state.snapshots.get(&row.reference.0) {
        let source_id = state
            .source_ids
            .get(&row.reference.0)
            .ok_or(CompositionInputError::InvalidName)?;
        let owner = owner_token(state, *source_id, &source.owner.0)?;
        for revision in source.revisions.iter().filter(|revision| {
            setting_domains(&row.setting_id).contains(&revision.domain.0.as_str())
        }) {
            let stamp = DependencyStamp::new(
                *source_id,
                owner,
                revision.domain.0.clone(),
                revision.revision,
            )?;
            dependencies.push(stamp);
        }
    }
    let local = LocalInputStamp::new("row-session", generation)?;
    InputVector::new(dependencies, vec![local])
}

fn local_only_input(generation: u64) -> InputVector {
    InputVector::new(
        Vec::new(),
        vec![
            LocalInputStamp::new("row-session", generation)
                .expect("static local input name is valid"),
        ],
    )
    .expect("one local input is valid")
}

pub(super) fn owner_token(
    state: &SettingsState,
    source_id: u64,
    incarnation: &str,
) -> Result<u128, CompositionInputError> {
    let mut owners = state.owner_tokens.borrow_mut();
    if let Some((known_incarnation, token)) = owners.get(&source_id)
        && known_incarnation == incarnation
    {
        return Ok(*token);
    }
    let token = state
        .next_owner_token
        .get()
        .ok_or(CompositionInputError::GenerationExhausted)?;
    state.next_owner_token.set(token.checked_add(1));
    owners.insert(source_id, (incarnation.to_owned(), token));
    Ok(token)
}

fn setting_domains(setting_id: &str) -> &'static [&'static str] {
    if setting_id.starts_with("theme.") {
        &["appearance-choice", "theme-catalog"]
    } else if setting_id.starts_with("appearance.") || setting_id.starts_with("preferences.") {
        &["appearance-choice"]
    } else if setting_id == "ui.zoom"
        || setting_id.starts_with("chrome.")
        || setting_id.starts_with("omnibar.")
        || setting_id.starts_with("chords.")
        || setting_id.starts_with("history_page.")
    {
        &["shell-chrome"]
    } else if setting_id.starts_with("behaviors.") {
        &["behaviors"]
    } else if setting_id.starts_with("history.") {
        &["document-history"]
    } else if setting_id.starts_with("device.") {
        &["device"]
    } else if setting_id.starts_with("cache.") {
        &["site-data"]
    } else {
        &[]
    }
}

pub(super) fn changed_input_cause(
    state: &SettingsState,
    previous: &InputVector,
    next: &InputVector,
) -> Vec<(CompositionCauseRef, DependencyStamp)> {
    next.changed_since(previous)
        .filter_map(|dependency| {
            let cause = state.revision_causes.get(&(
                dependency.source_id(),
                dependency.owner_incarnation(),
                dependency.domain().to_owned(),
                dependency.revision(),
            ))?;
            Some((*cause, dependency.clone()))
        })
        .collect()
}

fn publish_inputs(
    state: &SettingsState,
    queue: &cambium::composition_scheduler::CompositionInputQueue,
    previous: &CompositionInputs,
    next: &CompositionInputs,
) -> Result<(), CompositionInputError> {
    let mut by_component = BTreeMap::new();
    for (key, vector) in next.components() {
        let Some(old) = previous.vector(key) else {
            continue;
        };
        let causes = changed_input_cause(state, old, vector)
            .into_iter()
            .map(|(cause, _)| cause)
            .collect::<BTreeSet<_>>();
        if !causes.is_empty() {
            by_component.insert(key.clone(), causes.into_iter().collect());
        }
    }
    queue.set_cause_limit(next.components().count().saturating_add(1));
    queue.publish_with_causes(next.clone(), by_component)
}
