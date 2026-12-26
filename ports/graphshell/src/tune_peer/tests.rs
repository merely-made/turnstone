use block_adapter::{Answer, Change, Claim, Command, Example, GuestView, Row};

use super::*;

struct Pencil(Claim);

impl Pencil {
    fn new() -> Self {
        let command = |id: &str, kind| Command {
            id: id.into(),
            label: id.into(),
            kind,
            arg: None,
        };
        Self(Claim {
            class: CLASS.into(),
            source_key: None,
            source_versions: vec![1],
            pattern: None,
            commands: vec![
                command("write-notation", CommandKind::Write),
                command("export-plaintext", CommandKind::Text),
            ],
            views: Vec::new(),
            example: Some(Example {
                title: "Reel".into(),
                body: "| D | G |".into(),
                attrs: BTreeMap::new(),
            }),
        })
    }
}

impl BlockAdapter for Pencil {
    fn claim(&self) -> &Claim {
        &self.0
    }
    fn rows(&self, _: &BlockInput) -> Answer<Vec<Row>> {
        Ok(vec![Row {
            index: 0,
            label: "Bar 1".into(),
        }])
    }
    fn choices(&self, _: &BlockInput, _: &str) -> Answer<Vec<Change>> {
        Ok(Vec::new())
    }
    fn apply(&self, block: &BlockInput, _: &str, _: &[Change]) -> Answer<BTreeMap<String, String>> {
        Ok(block.attrs.clone())
    }
    fn run(&self, block: &BlockInput, command: &str, _: &str) -> Answer<RunResult> {
        let mut attrs = block.attrs.clone();
        let times = attrs.get(command).map_or(0, |times| times.len());
        attrs.insert(command.into(), "x".repeat(times + 1));
        Ok(RunResult::Attrs(attrs))
    }
    fn view(&self, _: &BlockInput, _: &ViewAsk) -> Answer<Option<GuestView>> {
        Ok(None)
    }
}

fn open(path: &Path, epoch: u64) -> TuneOwner {
    TuneOwner::open(path, "tune", "a test", Box::new(Pencil::new()), epoch).unwrap()
}

fn mount(session: &mut TuneSession) -> ProjectionSnapshot {
    let request = session.describe().projections.remove(0).request;
    session.snapshot(request).unwrap()
}

fn ask(seen: &ProjectionSnapshot, intent: &str) -> IntentInvocation {
    IntentInvocation {
        session: seen.session.clone(),
        target: InstanceId(0),
        observed_epoch: seen.scene.epoch,
        observed_revision: seen.scene.revision,
        intent: intent.into(),
        payload: Vec::new(),
    }
}

#[test]
fn a_stale_ask_changes_nothing_and_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tune.json");
    let owner = open(&path, 7);
    let mut peer = owner.session();
    let seen = mount(&mut peer);
    assert_eq!(
        peer.invoke(ask(&seen, "write-notation")),
        Ok(IntentResult::Accepted)
    );
    let after = (owner.state(), std::fs::read(&path).unwrap());

    assert_eq!(
        peer.invoke(ask(&seen, "write-notation")),
        Ok(IntentResult::stale(SceneEpoch(7), Revision(2)))
    );
    assert_eq!((owner.state(), std::fs::read(&path).unwrap()), after);

    let restarted = open(&path, 8);
    assert_eq!(restarted.state(), owner.state(), "the change was kept");
    let mut current = ask(&seen, "write-notation");
    current.observed_revision = Revision(2);
    assert_eq!(
        restarted.session().invoke(current),
        Ok(IntentResult::stale(SceneEpoch(8), Revision(2))),
        "a view from before the restart is stale"
    );
}

#[test]
fn only_the_adapters_writes_can_be_asked_for() {
    let folder = tempfile::tempdir().unwrap();
    let owner = open(&folder.path().join("tune.json"), 1);
    let mut peer = owner.session();
    let seen = mount(&mut peer);
    let offered: Vec<_> = seen
        .presentation
        .offers
        .values()
        .flatten()
        .flat_map(|offer| &offer.semantics.actions)
        .map(|action| action.intent.0.as_str())
        .collect();
    assert_eq!(offered, ["write-notation"]);
    for intent in ["export-plaintext", "erase"] {
        assert!(matches!(
            peer.invoke(ask(&seen, intent)),
            Ok(IntentResult::Rejected { .. })
        ));
    }
    assert_eq!(owner.state().0, 1);
}

#[test]
fn every_peer_hears_of_a_change_once_and_catches_up() {
    let folder = tempfile::tempdir().unwrap();
    let owner = open(&folder.path().join("tune.json"), 1);
    let (mut one, mut two) = (owner.session(), owner.session());
    let seen = mount(&mut one);
    owner.write("write-notation").unwrap();
    for peer in [&mut one, &mut two] {
        assert_eq!(peer.poll_notice().unwrap().unwrap().revision, Revision(2));
        assert!(peer.poll_notice().unwrap().is_none());
    }
    let resume = |revision| ResumeRequest {
        session: seen.session.clone(),
        epoch: SceneEpoch(1),
        revision,
        engine_revision: None,
    };
    let ResumeReply::Snapshot(fresh) = one.resume(resume(Revision(1))).unwrap() else {
        panic!("a peer that missed a change is sent the tune");
    };
    assert_eq!(fresh.scene.revision, Revision(2));
    assert!(matches!(
        one.resume(resume(Revision(2))),
        Ok(ResumeReply::Current(_))
    ));
}

#[test]
fn every_card_has_its_words() {
    let folder = tempfile::tempdir().unwrap();
    let owner = open(&folder.path().join("tune.json"), 1);
    let mut peer = owner.session();
    let seen = mount(&mut peer);
    assert_eq!(seen.presentation.bindings.len(), 4);
    for offer in seen.presentation.offers.values().flatten() {
        let answer = peer
            .resource(ResourceRequest {
                session: seen.session.clone(),
                resource: offer.resource,
            })
            .unwrap();
        assert_eq!(answer.bytes, offer.semantics.label.as_bytes());
    }
}
