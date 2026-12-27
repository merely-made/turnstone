use std::sync::Arc;
use std::time::{Duration, Instant};

use cambium::{PointerClick, ResolvedSurfaceEvent, SurfaceEffect};
use layout_dom_api::{LayoutDom, LocalName, Namespace};
use redshank_model::{ItemId, LibraryItem, MediaSource};
use redshank_playback::PlaybackState;
use redshank_surfaces::CompactCommand;

use crate::audio::{Audio, OutputGraph};
use crate::contributed_surface::{ContributedSurfacePane, SurfaceProviderRegistry};
use crate::panes::{PaneKindId, PaneSource, SourceRef};
use crate::redshank_host::{Output, RedshankHost};

fn player() -> RedshankHost {
    let fetch = Arc::new(fetch::NetFetch::new(&fetch::Stores::in_memory()).unwrap());
    let mut player = RedshankHost::detached(Output::Device, fetch);
    player.graph = OutputGraph::offline();
    player
}

fn setup() -> (RedshankHost, Audio, SurfaceProviderRegistry) {
    let player = player();
    let mut registry = SurfaceProviderRegistry::new();
    let audio = Audio::install(&player, &mut registry, Arc::new(|| {}));
    (player, audio, registry)
}

fn recorder(registry: &SurfaceProviderRegistry) -> ContributedSurfacePane {
    registry
        .admit(
            &PaneKindId::new(crate::panes::kind::HOCKET),
            &PaneSource::Fixed(SourceRef::Application),
        )
        .unwrap()
}

#[test]
fn hocket_opens_from_the_palette_once_per_space_and_refuses_external_sources() {
    let (_, audio, registry) = setup();
    let mut app = crate::app::App::test_stub();
    let (_, action) = crate::action::palette_actions()
        .into_iter()
        .find(|(label, _)| label == "Open Hocket")
        .unwrap();
    app.update(action.clone());
    let pane = app.active_pane.unwrap();
    app.update(action);
    assert_eq!(app.active_pane, Some(pane));
    let kind = app.pane_content(pane).unwrap().kind_id();
    assert_eq!(kind.as_str(), crate::panes::kind::HOCKET);
    let frame = app
        .space(app.space_of(pane).unwrap())
        .unwrap()
        .outer_workspace()
        .unwrap();
    let restored: crate::panes::PaneSpec =
        serde_json::from_value(frame.descriptors[&pane.0].clone()).unwrap();
    assert_eq!(restored.source, PaneSource::Fixed(SourceRef::Application));
    for source in [
        crate::contributed_surface::tests::source("untrusted.v1"),
        PaneSource::Fixed(SourceRef::SessionSet),
        PaneSource::FromContext(crate::panes::SourceSelector::Graph),
    ] {
        assert!(registry.find(&kind, &source).is_none());
        assert!(registry.admit(&kind, &source).is_err());
    }
    assert!(!audio.active());
    let mut sessions = crate::contributed_surface::ContributedSurfaceSessions::default();
    let panel = sessions.resolve(&restored, &registry).unwrap();
    assert_eq!(panel.descriptor(), &hocket_app::surface_api::descriptor());
    assert!(panel.availability().is_available());
    assert!(panel.stylesheet().contains(".hocket-surface .hocket-app"));
    assert!(audio.active());
    let _scene = panel.scene(1280, 920, 1.0);
    let button = find(panel, "data-action", "pack-bundled").unwrap();
    let (x, y, w, h) = panel
        .visible_rect(button)
        .expect("visible Basic drums button");
    assert!(w > 0. && h > 0.);
    assert_eq!(
        panel.click(x + w * 0.5, y + h * 0.5),
        crate::contributed_surface::SurfaceRequest::Redraw
    );
    assert!(!audio.request_close(panel), "kit request is pending");
}

fn find(
    pane: &ContributedSurfacePane,
    attr: &str,
    label: &str,
) -> Option<genet_scripted_dom::NodeId> {
    let dom = pane.dom_ref();
    let mut nodes = vec![pane.session().root()];
    while let Some(node) = nodes.pop() {
        if dom.attribute(node, &Namespace::from(""), &LocalName::from(attr)) == Some(label) {
            return Some(node);
        }
        nodes.extend(dom.dom_children(node));
    }
    None
}

fn click(pane: &mut ContributedSurfacePane, attr: &str, label: &str) {
    let target = find(pane, attr, label).unwrap_or_else(|| panic!("missing {label}"));
    assert!(
        pane.session_mut()
            .dispatch(ResolvedSurfaceEvent::Click {
                target,
                event: PointerClick::at((1., 1.)),
            })
            .contains(&SurfaceEffect::Redraw)
    );
}

#[test]
fn hocket_and_an_episode_mix_on_one_output_then_closing_hocket_leaves_the_episode() {
    let (mut player, mut audio, registry) = setup();
    let mut pane = recorder(&registry);
    let graph = player.graph.open().unwrap();
    let generation = graph.generation();
    assert_eq!(graph.mount_labels().len(), 1);

    // Left only. The Hocket kit is mono, so left minus right isolates the episode.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("episode.wav");
    let mut wav = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for frame in 0..480_000 {
        wav.write_sample(if frame % 100 < 50 {
            4096_i16
        } else {
            -4096_i16
        })
        .unwrap();
        wav.write_sample(0_i16).unwrap();
    }
    wav.finalize().unwrap();
    let item = ItemId("offline-episode".into());
    let opened = player.open_item(LibraryItem::FeedEpisode {
        id: item.clone(),
        feed_url: "https://example.invalid/feed".into(),
        guid: "offline".into(),
        title: "Offline episode".into(),
        source: MediaSource::Local {
            path: path.display().to_string(),
        },
        facts: Default::default(),
    });
    assert!(opened.notice.is_none(), "{opened:?}");
    assert_eq!(graph.mount_labels().len(), 2);
    let start = Instant::now();
    let block = || {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "episode and kit did not mix"
        );
        let mut out = [0_f32; 512];
        graph.render(&[], &mut out).unwrap();
        std::thread::sleep(Duration::from_millis(2));
        out
    };
    let mut playing = false;
    loop {
        audio.service(&mut player, Instant::now(), 1000);
        pane.poll();
        let snapshot = player.runtime().unwrap().snapshot();
        assert!(
            !matches!(snapshot.state, PlaybackState::Unavailable(_)),
            "{snapshot:?}"
        );
        if !playing && snapshot.state == PlaybackState::Paused {
            player.command(&item, CompactCommand::Play, 1000);
            playing = true;
        }
        if block()
            .chunks_exact(2)
            .any(|s| s[0].abs() > 0.05 && s[1].abs() < 0.0001)
        {
            break;
        }
    }
    click(&mut pane, "aria-label", "Arm track 1");
    audio.service(&mut player, Instant::now(), 1016);
    pane.poll();
    click(&mut pane, "data-action", "pack-bundled");
    loop {
        audio.service(&mut player, Instant::now(), 1032);
        pane.poll();
        block();
        if find(&pane, "data-action", "pack-add-loop").is_some() {
            break;
        }
    }
    click(&mut pane, "data-action", "pack-add-loop");
    let mut mixed = 0;
    while mixed < 3 {
        audio.service(&mut player, Instant::now(), 1048);
        if block()
            .chunks_exact(2)
            .any(|s| s[1].abs() > 0.01 && (s[0] - s[1]).abs() > 0.05)
        {
            mixed += 1;
        }
    }
    assert!(!audio.request_close(&pane));
    pane.poll();
    click(&mut pane, "data-action", "preservation-discard");
    assert!(audio.request_close(&pane));
    drop(pane);
    assert_eq!(graph.mount_labels().len(), 1);
    for _ in 0..5 {
        audio.service(&mut player, Instant::now(), 1064);
        block();
    }
    let out = block();
    assert!(out.chunks_exact(2).all(|s| s[1].abs() < 0.0001));
    assert!(out.chunks_exact(2).any(|s| s[0].abs() > 0.05));
    assert_eq!(graph.generation(), generation);
}

#[test]
fn loss_retires_the_old_writer_and_the_next_demand_restores_both_mounts() {
    let (mut player, mut audio, registry) = setup();
    player
        .play_retained_voice_bytes("before", vec![0; 16])
        .unwrap();
    let mut pane = recorder(&registry);
    let output = player.graph.open().unwrap();
    assert_eq!(output.mount_labels().len(), 2);
    output.close();
    audio.service(&mut player, Instant::now(), 1);
    pane.poll();
    assert!(!pane.availability().is_available());
    assert!(player.runtime().is_none());
    assert!(output.sample_rate().is_none());
    player
        .play_retained_voice_bytes("after", vec![0; 16])
        .unwrap();
    audio.service(&mut player, Instant::now(), 2);
    pane.poll();
    assert!(pane.availability().is_available());
    assert_eq!(output.mount_labels().len(), 2);
}

#[test]
fn idle_audio_has_no_deadline_and_a_recorder_keeps_its_deadline_across_early_wakes() {
    let (mut player, mut audio, registry) = setup();
    let start = Instant::now();
    assert!(audio.deadline(start).is_none());
    let pane = recorder(&registry);
    let first = audio.deadline(start).unwrap();
    audio.service(&mut player, first, 0);
    let due = audio.deadline(first).unwrap();
    assert!(due > first);
    assert_eq!(audio.deadline(first + (due - first) / 2), Some(due));
    drop(pane);
    audio.service(&mut player, due, 16);
    assert!(audio.deadline(due).is_none());
}

#[test]
fn an_output_refusal_reports_unavailability_without_launching_another_runtime() {
    let mut player = player();
    player.graph.connect = |config| {
        assert!(!config.with_input);
        Err(audio_runtime::RuntimeError::Open("offline".into()))
    };
    let mut registry = SurfaceProviderRegistry::new();
    let audio = Audio::install(&player, &mut registry, Arc::new(|| {}));
    assert!(!recorder(&registry).availability().is_available());
    assert!(
        player
            .play_retained_voice_bytes("none", vec![0; 16])
            .is_err()
    );
    assert!(player.runtime().is_none());
    assert!(!audio.active());
}

#[test]
fn recorders_join_a_live_player_and_release_the_output_only_after_the_last_pane() {
    let (mut player, mut audio, registry) = setup();
    player
        .play_retained_voice_bytes("preview", vec![0; 16])
        .unwrap();
    let graph = player.graph.open().unwrap();
    let generation = graph.generation();
    let first = recorder(&registry);
    let second = recorder(&registry);
    assert_eq!(graph.mount_labels().len(), 3);

    player = player.suspended();
    drop(first);
    audio.service(&mut player, Instant::now(), 1);
    assert_eq!(graph.generation(), generation);
    assert_eq!(graph.mount_labels().len(), 1);
    assert!(second.availability().is_available());
    assert!(graph.sample_rate().is_some());

    drop(second);
    audio.service(&mut player, Instant::now(), 2);
    assert!(graph.sample_rate().is_none());
    assert!(audio.deadline(Instant::now()).is_none());
}
