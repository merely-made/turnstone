//! Exercise the actual custody-backed place keys, including the absence of
//! the persona signing key at the second door.
use super::*;
use mere_resident::test_custody::PairedApps;
use stickleback::WriterKey;

#[test]
fn a_listed_machine_founds_writes_and_reopens_then_loses_its_seat() {
    open_file_room();
    let pair = PairedApps::new(43);
    let (main, peer) = pair.connect(
        crate::identity::CUSTODY_APP,
        crate::identity::app_declaration(),
    );
    let main = Arc::new(RootIdentity::Custody(main));
    let peer = Arc::new(RootIdentity::Custody(peer));
    let root = tempfile::tempdir().unwrap();
    let settings = PlaceWorkerSettings::default();
    let binding = found_place(root.path(), &shared(&peer), "Hearth", &settings).unwrap();
    let moot = binding.moot.0;
    assert_eq!(pair.pass_keys(true).unwrap(), 1);
    assert_eq!(
        founding_key(&*main, moot).unwrap().public_key(),
        founding_key(&*peer, moot).unwrap().public_key(),
    );
    let (mut open, _) =
        open_cached_place(root.path(), &binding, &shared(&peer), &settings).unwrap();
    let main_writer = crate::place::lanes::present(&open.moot, &shared(&main)).unwrap();
    assert_ne!(open.writer.public_key(), main_writer.public_key());
    assert_eq!(open.subject, main.persona_public_key().to_bytes());
    let message = PlaceCommand::SendMessage {
        channel: binding.default_channel.clone(),
        body: "From a listed machine".into(),
    };
    let node = PlaceCommand::ShareNode {
        address: "https://shared.example/page".into(),
    };
    for command in [&node, &message] {
        author_into_place(&mut open, &binding, &*peer, command, &settings).unwrap();
    }
    drop(open);
    let (mut reopened, snapshot) =
        open_cached_place(root.path(), &binding, &shared(&peer), &settings).unwrap();
    assert_eq!((snapshot.graph.nodes, snapshot.chat.messages), (1, 1));
    pair.remove_joiner();
    crate::place::lanes::present(&reopened.moot, &shared(&main)).unwrap();
    let known = pollster::block_on(reopened.moot.machine_directory().snapshot()).unwrap();
    assert!(
        known
            .author(reopened.subject, reopened.writer.public_key())
            .is_err()
    );
    assert!(
        known
            .author(reopened.subject, main_writer.public_key())
            .is_ok()
    );
    for command in [&node, &message] {
        assert!(author_into_place(&mut reopened, &binding, &*peer, command, &settings).is_err());
    }
    drop(reopened);
    assert!(open_cached_place(root.path(), &binding, &shared(&peer), &settings).is_err());
}
