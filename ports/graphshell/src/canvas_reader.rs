use cambium_rootstock::{ProducerAction, ProducerNode, ProducerRole, ProducerSemantics};
use cartography::canvas::{
    ArrangementAction, Canvas, CanvasDescription, DESCRIBED_ITEMS, DRAG_INTENT, PIN_INTENT,
    CardMotion, Role,
};
use chirograph::AdvertisedAction;
use graphshell_client::{LocalActionTarget, LocalActions};

pub const GRAPH_SOURCE: &str = "mere.graph";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plant {
    #[default]
    None,
    MissingItem,
    MissingAction,
    DeadAction,
}

impl Plant {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "missing_item" => Self::MissingItem,
            "missing_action" => Self::MissingAction,
            "dead_action" => Self::DeadAction,
            _ => return None,
        })
    }
}

pub fn producer_action(action: &AdvertisedAction) -> ProducerAction {
    ProducerAction {
        id: action.intent.0.clone(),
        label: action.label.clone(),
        description: action.explanation.clone(),
    }
}

pub fn canvas_semantics(description: &CanvasDescription, plant: Plant) -> ProducerSemantics {
    let skip = usize::from(plant == Plant::MissingItem);
    let children = description
        .items
        .iter()
        .skip(skip)
        .map(|item| ProducerNode {
            domain_ref: Some(cambium_rootstock::SourceRef::new(
                GRAPH_SOURCE,
                item.member.to_string(),
            )),
            key: item.key,
            role: ProducerRole::Group,
            name: item.name.clone(),
            rect: item.rect,
            actions: item
                .actions
                .iter()
                .filter(|action| plant != Plant::MissingAction || action.intent.0 != PIN_INTENT)
                .map(producer_action)
                .collect(),
        })
        .collect();
    ProducerSemantics {
        role: Some(ProducerRole::Group),
        name: Some(description.name()),
        children,
    }
}

/// The same remote item and fold keys on native and web.
pub fn board_children(
    board: &graphshell_host::board::RemoteBoard,
    width: u32,
    height: u32,
    fit: cartography::canvas::BoardFit,
) -> Vec<ProducerNode> {
    board
        .semantic_cards(width, height, fit)
        .into_iter()
        .map(|(key, name, rect)| ProducerNode {
            domain_ref: None,
            key,
            role: ProducerRole::ListItem,
            name,
            rect,
            actions: Vec::new(),
        })
        .collect()
}

pub fn describe_canvas(canvas: &Canvas, plant: Plant) -> ProducerSemantics {
    canvas_semantics(&canvas.describe_items(DESCRIBED_ITEMS), plant)
}

pub fn canvas_act(canvas: &mut Canvas, key: u64, id: &str, plant: Plant) -> bool {
    if plant == Plant::DeadAction {
        return false;
    }
    let Some(member) = canvas.member_of_described(key) else {
        return false;
    };
    match id {
        PIN_INTENT => canvas.pin_member(member),
        DRAG_INTENT => canvas.begin_described_move(key),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKey {
    Left,
    Right,
    Up,
    Down,
    Drop,
    Back,
}

pub fn key_move(canvas: &mut Canvas, key: MoveKey, step: f32) -> bool {
    if canvas.key_moving().is_none() {
        return false;
    }
    match key {
        MoveKey::Left => canvas.key_move_by(-step, 0.0),
        MoveKey::Right => canvas.key_move_by(step, 0.0),
        MoveKey::Up => canvas.key_move_by(0.0, -step),
        MoveKey::Down => canvas.key_move_by(0.0, step),
        MoveKey::Drop => canvas.end_key_move(true),
        MoveKey::Back => canvas.end_key_move(false),
    }
}

fn member_of(item: &LocalActionTarget<'_>) -> Option<uuid::Uuid> {
    let source = item.source?;
    (source.adapter == GRAPH_SOURCE)
        .then(|| uuid::Uuid::parse_str(&source.id).ok())
        .flatten()
}

pub struct CanvasLocalActions<'a>(pub &'a mut Canvas);

impl LocalActions for CanvasLocalActions<'_> {
    fn actions(&self, item: &LocalActionTarget<'_>) -> Vec<AdvertisedAction> {
        member_of(item)
            .map(|member| self.0.advertised_actions(member))
            .unwrap_or_default()
    }

    fn invoke(&mut self, item: &LocalActionTarget<'_>, action: &AdvertisedAction) -> bool {
        let Some(member) = member_of(item) else {
            return false;
        };
        match action.intent.0.as_str() {
            PIN_INTENT => self.0.pin_member(member),
            DRAG_INTENT => self.0.begin_key_move(member),
            _ => false,
        }
    }
}

pub struct BoardLocalActions<'a>(pub &'a mut CardMotion);

impl LocalActions for BoardLocalActions<'_> {
    fn actions(&self, item: &LocalActionTarget<'_>) -> Vec<AdvertisedAction> {
        self.0.advertised_actions(&item.instance.0.to_string())
    }

    fn invoke(&mut self, item: &LocalActionTarget<'_>, action: &AdvertisedAction) -> bool {
        let id = item.instance.0.to_string();
        match ArrangementAction::ALL
            .into_iter()
            .find(|candidate| candidate.intent() == action.intent.0)
        {
            Some(ArrangementAction::Pin) => self.0.set_item_role(&id, Some(Role::Pinned)),
            Some(ArrangementAction::Drag) => self.0.begin_key_move(&id),
            None => false,
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
