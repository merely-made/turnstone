use super::*;

#[test]
fn notebook_prompt_is_bound_to_the_source_not_the_read_activity() {
    use crate::{app::notebook::Source, shell_services::ShellOutcome};
    let Study {
        mut app,
        pane,
        members: [a, b, ..],
        root: _root,
    } = study();
    let source = Source::capture(&app).unwrap();
    assert_eq!(source.member(), a);
    let command = app
        .command_invocation(&Action::ClipToNotebook { choose: true })
        .unwrap();
    assert_eq!(command.id, "knot:choose-clip-destination");
    assert_eq!(
        crate::action::shared_command_id(&Action::ClipToNotebook { choose: true }),
        Some(command.id.as_str())
    );
    app.update(Action::OmnibarOpen { command: true });
    app.update(Action::OmnibarInsert("Clip to notebook: choose".into()));
    let effects = app.update(Action::OmnibarCommit);
    let request = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::ClipToNotebook(request) => Some(request),
            _ => None,
        })
        .unwrap();
    let entry = request.entry;
    assert_eq!(request.source, source);
    assert_eq!(
        app.shell_transcript().entry(entry).unwrap().outcome,
        ShellOutcome::Pending
    );
    let original = inker::DocumentClip {
        source_url: "https://study.test/a".into(),
        title: None,
        text: "Original selection".into(),
        selector: None,
        links: vec![],
        artifacts: vec![],
    };
    let admission = Uuid::new_v4();
    let check = |app: &App, current, text: &str| {
        request.check_source(app, admission, current, &original, || {
            Ok(inker::DocumentClip {
                text: text.into(),
                ..original.clone()
            })
        })
    };
    assert!(check(&app, Some(admission), &original.text).is_ok());
    assert!(check(&app, Some(Uuid::new_v4()), &original.text).is_err());
    assert!(check(&app, Some(admission), "Different selection").is_err());
    let prompt = Uuid::new_v4();
    app.show_clip_destinations(prompt, vec!["First".into(), "Second".into()]);
    assert!(app.shell_transcript().replay(entry).is_none());
    app.update(Action::Activity(
        kind::GRAPH.into(),
        ActivityPlacement::Base,
    ));
    assert!(check(&app, Some(admission), &original.text).is_ok());
    app.update(Action::Activity(
        kind::WORKBENCH.into(),
        ActivityPlacement::Base,
    ));
    assert_eq!(app.active_pane, Some(pane));
    assert!(app.omnibar.open);
    open(&mut app);
    assert_eq!(app.focused_read_target().unwrap().member, b);
    assert_eq!(
        app.frisket.base_activity().unwrap().as_str(),
        kind::WORKBENCH
    );
    assert!(request.pending(&app));
    let refusal = request
        .check_source(&app, admission, Some(admission), &original, || {
            panic!("Do not even read the replacement source")
        })
        .unwrap_err();
    assert!(refusal.contains("Nothing was clipped"));
    app.finish_notebook_clip(entry, ShellOutcome::Rejected { message: refusal });
    assert!(!request.pending(&app));
}

#[test]
fn notebook_picker_cannot_fall_through_to_navigation_or_replay_a_write() {
    use crate::shell_services::ShellOutcome;
    let Study {
        mut app,
        root: _root,
        ..
    } = study();
    let call = app
        .command_invocation(&Action::ClipToNotebook { choose: false })
        .unwrap();
    let (effects, result) = app.invoke_command(&call);
    assert_eq!(result, None, "dispatch is not a save");
    let entry = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::ClipToNotebook(request) => Some(request.entry),
            _ => None,
        })
        .unwrap();
    let partial = ShellOutcome::SavedWithoutCitation {
        revision: "saved".into(),
    };
    app.finish_notebook_clip(entry, partial.clone());
    app.finish_notebook_clip(
        entry,
        ShellOutcome::Completed {
            summary: "late".into(),
        },
    );
    assert_eq!(
        app.shell_transcript().entry(entry).unwrap().outcome,
        partial
    );
    assert!(app.shell_transcript().replay(entry).is_none());
    let prompt = Uuid::new_v4();
    app.show_clip_destinations(prompt, vec!["First".into(), "Second".into()]);
    app.update(Action::OmnibarInsert("sec".into()));
    let effects = app.update(Action::OmnibarCommit);
    assert!(effects.contains(&Effect::ClipDestination { prompt, index: 1 }));
    assert!(!app.omnibar.open);
    assert_eq!(
        app.update(Action::ClipDestination { prompt, index: 1 }),
        vec![Effect::Redraw]
    );
    app.show_clip_destinations(Uuid::new_v4(), vec!["First".into()]);
    app.update(Action::OmnibarInsert("https://not-a-note.example/".into()));
    assert_eq!(app.update(Action::OmnibarCommit), vec![Effect::Redraw]);
    assert!(app.omnibar.open);
    assert!(!app.update(Action::OmnibarClose).iter().any(|e| matches!(
        e,
        Effect::ClipDestination { .. } | Effect::ClipToNotebook(_)
    )));
}

#[test]
fn notebook_link_command_is_independent_redacted_and_not_repeatable() {
    use crate::shell_services::{EntryPrivacy, ShellOutcome};
    let Study {
        mut app,
        root: _root,
        ..
    } = study();
    let action = Action::ClipAndLink;
    let invocation = app.command_invocation(&action).unwrap();
    assert_eq!(invocation.id, "knot:clip-and-link");
    assert_eq!(
        crate::action::shared_command_id(&action),
        Some(invocation.id.as_str())
    );
    let effects = app.update(action);
    let request = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::ClipToNotebook(r) => Some(r),
            _ => None,
        })
        .unwrap();
    assert!(request.link && !request.choose);
    let id = request.entry;
    assert_eq!(
        app.shell_transcript().entry(id).unwrap().privacy,
        EntryPrivacy::Redacted
    );
    app.finish_notebook_clip(id, ShellOutcome::Cancelled);
    assert!(matches!(
        app.shell_transcript().entry(id).unwrap().outcome,
        ShellOutcome::Compound {
            link: authoring_host::Outcome::Unattempted,
            ..
        }
    ));
    assert!(app.shell_transcript().replay(id).is_none());
}
