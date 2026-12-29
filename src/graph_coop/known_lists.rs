use super::guest::Visit;
use crate::key_card::{CARD_EXTENSION, KeyCard};
use graphshell_host::coop::{Card, Invitation, network};
use std::path::Path;

/// Recheck before opening a visit and while it is live, including when only
/// the retained copy is reachable. Key cards carry the same signed list as
/// an invitation. Neither the file name nor its modification time is authority.
pub(crate) fn heard_here(
    root: &Path,
    invitation: &Invitation,
    card: &Card,
    own: Option<String>,
) -> Result<(), String> {
    use std::collections::BTreeSet;
    let mut lists: BTreeSet<_> = own.into_iter().collect();
    lists.insert(card.owner.documents().0.to_owned());
    let people = root.join("people");
    for file in std::fs::read_dir(people).into_iter().flatten().flatten() {
        let path = file.path();
        if file.file_type().is_ok_and(|kind| kind.is_file())
            && path.extension().is_some_and(|ext| ext == CARD_EXTENSION)
            && let Ok(card) = KeyCard::read(&path)
        {
            lists.insert(card.documents().0.to_owned());
        }
    }
    let kept = root.join(super::guest::KEPT_FOLDER);
    for entry in std::fs::read_dir(&kept).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(graph) = entry.file_name().to_string_lossy().parse::<uuid::Uuid>() else {
            continue;
        };
        let visit = Visit::kept_in(&kept, graph);
        // An old or expired grant still carries signed news about its writer.
        if let Ok(previous) = network::read_json::<Invitation>(&visit.invitation) {
            for party in [previous.owner, previous.guest] {
                lists.insert(party.documents().0.to_owned());
            }
        }
        if let Ok(previous) = network::read_json::<Card>(&visit.contact) {
            lists.insert(previous.owner.documents().0.to_owned());
        }
    }
    invitation.heard(&lists)
}
