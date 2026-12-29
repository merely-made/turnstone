use super::*;
use identity::IdentityProvider;
#[test]
#[ignore = "interactive native window; requires an isolated acceptance root"]
fn catalogue_native_window() {
    native_window(false);
}
#[test]
#[ignore = "interactive member-metadata native window; isolated acceptance root required"]
fn protected_catalogue_native_window() {
    native_window(true);
}
fn native_window(protected: bool) {
    use winit::{
        event_loop::pump_events::PumpStatus,
        platform::windows::EventLoopBuilderExtWindows,
    };
    let root = std::path::PathBuf::from(
        std::env::var_os("TURNSTONE_ROOT").expect("isolated TURNSTONE_ROOT required"),
    );
    assert!(root.is_absolute());
    assert!(
        root.join("PUBLIC-TEST-KEYS-NOT-A-PERSONAL-WALLET")
            .is_file()
    );
    assert_eq!(std::env::var("TURNSTONE_OFFLINE").as_deref(), Ok("1"));
    let mut event_loop = winit::event_loop::EventLoop::builder()
        .with_any_thread(true)
        .build()
        .unwrap();
    let mut shell = Shell::new(
        event_loop.create_proxy(),
        Some("https://garden.test/".into()),
    );
    if let Some((setup, _)) = shell.custody_setup.take() {
        setup.request_stop();
        drop(setup);
    }
    let identity = Arc::new(crate::identity::RootIdentity::from_seed([71; 32]));
    shell.app.identity = Some(identity.clone());
    shell
        .place_handle
        .command(crate::place::worker::PlaceWorkerCommand::AdoptIdentity(
            identity,
        ));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(900);
    loop {
        assert!(
            std::time::Instant::now() < deadline,
            "headed acceptance deadline"
        );
        if let PumpStatus::Exit(_) =
            event_loop.pump_events_ext().expect("winit pumps events here").pump_app_events(Some(std::time::Duration::from_millis(100)), &mut shell)
        {
            break;
        }
    }
    let session = shell.app.session_dir();
    let path = session.join(if protected {
        "protected-catalogue-hints.cbor"
    } else {
        "catalogue-hints.cbor"
    });
    let bytes = std::fs::read(&path).expect("advertisement journal");
    let moot = shell.app.place.binding().expect("retained place binding").moot.0;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    shell.place_handle.command(crate::place::worker::PlaceWorkerCommand::Release(tx));
    rx.recv_timeout(std::time::Duration::from_secs(10)).expect("release test place");
    let stores = crate::place::worker::place_store_dir(&session);
    let machines = gemot::moot::directory::PlaceDirectory::open(&stores.join("gemot"), moot).unwrap();
    let writers = pollster::block_on(machines.snapshot()).unwrap();
    let directory = if protected {
        let identity = crate::identity::RootIdentity::from_seed([71; 32]);
        let group = crate::place::worker::load_group_session(&session, &identity, moot).unwrap();
        let keys =
            stickleback::DataKeyring::from_bytes(&group.data_keyring_state().unwrap()).unwrap();
        gemot::moot::workflow::discovery::protected::open_cache_in(moot, &keys, &bytes, 128, Some(&writers)).unwrap()
    } else {
        gemot::moot::workflow::discovery::CatalogueDirectory::decode_in(&bytes, 128, Some(&writers)).unwrap()
    };
    let provider = identity::InMemoryProvider::from_seed([71; 32])
        .master_public_key()
        .to_bytes();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let outgoing = directory.outgoing(provider, now);
    assert!(
        outgoing
            .iter()
            .any(|h| h.advertisement.description.is_none()),
        "withdrawal must be exercised through the UI"
    );
    std::fs::write(root.join(if protected {"headed-protected-domain-result.json"} else {"headed-domain-result.json"}),serde_json::to_vec_pretty(&serde_json::json!({"public_test_identity":true,"member_metadata":protected,"window_closed":true,"signed_withdrawal_retained":true,"journal":path})).unwrap()).unwrap();
}
