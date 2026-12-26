use super::*;
use crate::action::{Action, Effect};
use crate::app::App;

fn asked(effects: &[Effect]) -> (String, Asker) {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::FetchPage { url, asker, .. } => Some((url.clone(), asker.clone())),
            _ => None,
        })
        .expect("a page is asked for")
}

#[test]
fn a_page_keeps_whoever_asked_for_it_first() {
    let link = Asker {
        origin: "https://first.test".into(),
        referrer: "https://first.test/list".into(),
        referrer_policy: "origin".into(),
        user_activation: true,
    };
    let mut app = App::test_stub();
    let typed = asked(&app.update(Action::OpenAddress("https://first.test/".into())));
    assert_eq!(typed, ("https://first.test/".into(), Asker::person()));

    let source = app.graph_runtimes.focused_member().unwrap();
    let next = "https://second.test/".to_string();
    let effects = app.update(Action::FollowContentLink {
        source,
        url: next.clone(),
        new_surface: false,
        asker: link.clone(),
    });
    assert_eq!(asked(&effects), (next.clone(), link.clone()));
    for (action, page, asker) in [
        (Action::Reload, &next, &link),
        (Action::NavBack, &typed.0, &typed.1),
        (Action::NavForward, &next, &link),
    ] {
        let label = format!("{action:?}");
        let (url, by) = asked(&app.update(action));
        assert_eq!((&url, &by), (page, asker), "{label}");
    }

    let answer = "https://second.test/find?q=1".to_string();
    let form = Asker {
        user_activation: false,
        ..link
    };
    let effects = app.update(Action::OpenFormAnswer {
        url: answer.clone(),
        asker: form.clone(),
    });
    assert_eq!(asked(&effects), (answer, form));
}

#[test]
fn tiles_that_opened_each_other_do_not_ask_forever() {
    let mut askers = PageAskers::default();
    let (one, two) = (Uuid::new_v4(), Uuid::new_v4());
    askers.opened(one, two);
    askers.opened(two, one);
    askers.note(two, "https://second.test/", Asker::person());
    assert_eq!(askers.of(one, "https://second.test/"), Asker::person());
    assert_eq!(askers.of(one, "https://third.test/"), Asker::default());
}

#[test]
fn a_page_that_says_nothing_about_itself_is_named_without_its_address() {
    let mut app = App::test_stub();
    app.update(Action::OpenAddress("https://first.test/secret".into()));
    let node = app.graph_runtimes.focused_member().unwrap();
    for told in [None, Some(Asker::default())] {
        let asker = app.asker_in(node, told);
        assert!(asker.origin.starts_with("https://first.test"));
        assert_eq!(asker.referrer_policy, "no-referrer");
        assert_eq!(asker.document_referrer("https://second.test/"), "");
    }
    let named = Asker {
        origin: "https://first.test".into(),
        ..Asker::person()
    };
    assert_eq!(app.asker_in(node, Some(named.clone())), named);
}
