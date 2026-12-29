//! Native chrome with a synthetic profile. Never connect to installed custody,
//! open a file picker or send the page effects to a network.
use super::*;
use super::p11_headed::pump_until;
use crate::gemini_identity::LoginChoice;
use crate::ui::OmnibarMode;
use winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows};

#[test]
#[ignore = "opens a fixture-only native window; fresh TURNSTONE_ROOT and TURNSTONE_CAPTURE_DIR"]
fn gemini_login_questions_in_a_native_window() {
    let profile = std::path::PathBuf::from(std::env::var_os("TURNSTONE_ROOT").unwrap());
    let output = std::path::PathBuf::from(std::env::var_os("TURNSTONE_CAPTURE_DIR").unwrap());
    assert!(profile.is_absolute() && !profile.exists());
    assert!(output.is_absolute() && output.is_dir());
    assert_eq!(std::env::var("TURNSTONE_OFFLINE").as_deref(), Ok("1"));
    assert!(ostiary::app_admission::configured_app_endpoint().starts_with(r"\\.\pipe\joining-fixture-"));
    let mut events = EventLoop::builder().with_any_thread(true).build().unwrap();
    let mut shell = Shell::new(events.create_proxy(), None);
    if let Some((setup, _)) = shell.custody_setup.take() {
        setup.request_stop();
    }
    pump_until(&mut events, &mut shell, |s| s.main_receipt.presented > 0, "first frame");
    taproot::Driveable::app_step(&mut shell, "key escape").unwrap();
    let capture = |events: &mut EventLoop, shell: &mut Shell, name: &str| {
        let path = output.join(format!("{name}.png"));
        assert!(!path.exists());
        let displayed = shell.main_receipt.presented;
        pump_until(events, shell, |s| s.main_receipt.presented > displayed + 1, name);
        shell.pending_capture = Some(path.clone());
        pump_until(events, shell, |_| path.is_file(), name);
    };
    let url = "gemini://garden.test/members";
    shell.app.identity = Some(Arc::new(crate::identity::RootIdentity::from_seed([21; 32])));
    shell.app.update(Action::OpenAddress(url.into()));
    let node = shell.app.graph_runtimes.focused_member().unwrap();
    shell.app.content.note_requested(node);
    let request = shell.app.content.active_fetch(node).unwrap();
    shell.app.apply_update(Update::GeminiIdentityRequested {
        request, node, url: url.into(), identity_url: url.into(), prompt: "Members only".into(),
    });
    assert!(matches!(shell.app.omnibar.mode, OmnibarMode::GeminiIdentity(_)));
    capture(&mut events, &mut shell, "gemini-import");
    shell.app.update(Action::OmnibarClose);
    shell.app.open_gemini_login(LoginChoice {
        origin: "gemini://garden.test".into(),
        in_use: [0x61; 32],
        others: vec![[0x2f; 32]],
    });
    assert!(matches!(shell.app.omnibar.mode, OmnibarMode::GeminiLogin(_)));
    capture(&mut events, &mut shell, "gemini-choice");
    shell.app.update(Action::OmnibarClose);
    use crate::place::catalogue::{ListingChoice, ListingReview};
    let option = |key, title: &str, sequence| (
        ListingChoice { address_hash: [1; 32], revision: [2; 32], keep: [key; 32] },
        Some((title.to_owned(), sequence)),
    );
    shell.app.omnibar = crate::ui::OmnibarState {
        open: true,
        mode: OmnibarMode::ReviewListings(ListingReview {
            address: "gemini://garden.test/".into(),
            options: vec![option(0x37, "Ferns", 2), option(0x8e, "Moss", 3)],
        }),
        ..Default::default()
    };
    shell.app.reflow_omnibar();
    capture(&mut events, &mut shell, "site-choice");
    shell.app.update(Action::OmnibarClose);
}
