pub use comms::CommsPane;
use comms::misfin_correspondent;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommsOpen {
    Tile,
    Conversation,
    NoConversation(String),
}

pub fn open_node(pane: &mut CommsPane, address: &str) -> CommsOpen {
    let Some(correspondent) = misfin_correspondent(address) else {
        return CommsOpen::Tile;
    };
    pane.open();
    match pane.misfin_conversation(correspondent) {
        Some(id) => {
            pane.select(id);
            CommsOpen::Conversation
        },
        None => CommsOpen::NoConversation(correspondent.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use comms::{Conversation, ConversationId, Inbox, ProtocolKind};

    fn conversation(id: ConversationId) -> Conversation {
        Conversation {
            title: id.key.clone(),
            id,
            participants: Vec::new(),
            last_activity_ms: Some(1),
            unread: 0,
        }
    }

    fn pane_with(ids: &[ConversationId]) -> CommsPane {
        let mut pane = CommsPane::new();
        pane.set_inbox(Inbox {
            conversations: ids.iter().cloned().map(conversation).collect(),
            failures: Vec::new(),
        });
        pane
    }

    #[test]
    fn a_misfin_node_opens_the_closed_pane_on_its_conversation() {
        let ana = ConversationId::for_account(ProtocolKind::Misfin, "primary", "ana@example.test");
        let bob = ConversationId::for_account(ProtocolKind::Misfin, "primary", "bob@example.test");
        let mut pane = pane_with(&[bob.clone(), ana.clone()]);
        assert!(!pane.is_open());

        assert_eq!(
            open_node(&mut pane, "misfin://ana@example.test"),
            CommsOpen::Conversation
        );
        assert!(pane.is_open() && pane.dock.focused);
        assert_eq!(pane.selected(), Some(&ana));

        assert_eq!(
            open_node(&mut pane, "misfin://bob@example.test"),
            CommsOpen::Conversation
        );
        assert_eq!(pane.selected(), Some(&bob));
    }

    #[test]
    fn a_correspondent_with_no_loaded_conversation_opens_the_pane_alone() {
        let ana = ConversationId::new(ProtocolKind::Misfin, "ana@example.test");
        let mut pane = pane_with(&[ana.clone()]);
        pane.select(ana.clone());

        assert_eq!(
            open_node(&mut pane, "misfin://zed@example.test"),
            CommsOpen::NoConversation("zed@example.test".into())
        );
        assert!(pane.is_open());
        assert_eq!(pane.selected(), Some(&ana), "the prior selection stays");
    }

    #[test]
    fn any_other_address_leaves_the_pane_untouched_and_opens_a_tile() {
        let ana = ConversationId::new(ProtocolKind::Misfin, "ana@example.test");
        let mut pane = pane_with(&[ana]);
        for address in [
            "https://example.test/ana@example.test",
            "gemini://ana@example.test",
            "misfin://example.test",
        ] {
            assert_eq!(open_node(&mut pane, address), CommsOpen::Tile, "{address}");
        }
        assert!(!pane.is_open());
        assert!(pane.selected().is_none());
    }
}
