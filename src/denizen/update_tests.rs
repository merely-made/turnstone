use command_packs::{Ed25519Keypair, Release, UpdatePolicy, Version, release_beside};
use servitor::AuthorityProvider;

use super::*;
use crate::action::Action;

struct Desk {
    app: App,
    root: tempfile::TempDir,
}

impl Desk {
    /// `tidy` 1.0.0 by author 1, confirmed by the person.
    fn new() -> (Self, Uuid) {
        let root = tempfile::tempdir().unwrap();
        let mut app = App::test_stub();
        app.data_root = root.path().to_path_buf();
        app.packs = Some(std::sync::Arc::new(crate::command_packs::open(root.path())));
        std::fs::create_dir_all(app.session_dir()).unwrap();
        let mut desk = Self { app, root };
        desk.stage("1.0.0", "mere.open('mere://one')", 1);
        assert!(desk.app.pending_install.is_some(), "a first install asks");
        desk.app.update(Action::ConfirmInstallDenizen);
        let member = *desk.app.denizens.residents.keys().next().unwrap();
        (desk, member)
    }

    fn stage(&mut self, version: &str, source: &str, seed: u8) {
        let path = self.root.path().join(format!("tidy-{version}.lua"));
        std::fs::write(&path, source).unwrap();
        let signed = Release::sign(
            source.as_bytes(),
            "text/x-lua",
            "tidy",
            Version::parse(version).unwrap(),
            "MIT",
            &Ed25519Keypair::from_seed([seed; 32]),
        )
        .unwrap();
        std::fs::write(release_beside(&path), signed).unwrap();
        self.app.update(Action::InstallDenizen { path: path.display().to_string() });
    }

    fn reopen(&mut self) {
        self.app.denizens = rebuild(
            self.app.graph_runtimes.facets(),
            self.app.graph_runtimes.graph(),
            &self.app.session_dir(),
            self.app.personae_root(),
        );
    }

    fn version(&self, member: Uuid) -> String {
        let record = self.app.denizens.admissions.get(member).unwrap();
        record.release.as_ref().unwrap().version.to_string()
    }

    fn holds(&self, member: Uuid, source: &str) {
        let binding = &self.app.denizens.residents[&member].binding;
        assert!(binding.revision.matches(source.as_bytes()));
        let facets = self.app.graph_runtimes.facets();
        let body = resident_body(facets, member, &self.app.session_dir()).unwrap();
        assert_eq!(body, source.as_bytes());
    }
}

#[test]
fn an_update_by_the_same_author_keeps_the_participant_and_can_be_undone() {
    let (mut desk, member) = Desk::new();
    let before = desk.app.denizens.residents[&member].binding.clone();
    let world = desk.app.denizens.residents[&member].nested.revision();
    let two = "mere.open('mere://two')";
    desk.stage("1.1.0", two, 1);
    assert!(desk.app.pending_install.is_none(), "it applies without asking");
    assert_eq!(desk.app.denizens.residents.len(), 1);

    let after = desk.app.denizens.residents[&member].binding.clone();
    assert_eq!((after.id, after.subject), (before.id, before.subject));
    assert_eq!(after.generation, before.generation + 1);
    assert!(desk.app.denizens.residents[&member].nested.revision() >= world);
    desk.holds(member, two);

    desk.reopen();
    let binding = &desk.app.denizens.residents[&member].binding;
    assert_eq!(binding.lifecycle, Lifecycle::Active);
    for ring in default_rings() {
        if let Some(cap) = ring.cap() {
            assert!(desk.app.denizens.authority.covers(before.subject, &cap, Mode::Write));
        }
    }
    #[cfg(feature = "lua")]
    {
        desk.app.update(Action::RunDenizen { member });
        assert!(desk.app.graph_runtimes.graph().get_node_by_url("mere://two").is_some());
    }

    desk.app.update(Action::GoBackDenizen { member });
    assert_eq!(desk.version(member), "1.0.0");
    desk.holds(member, "mere.open('mere://one')");
    desk.reopen();
    assert_eq!(desk.app.denizens.residents[&member].binding.lifecycle, Lifecycle::Active);
}

#[test]
fn an_update_that_wants_more_waits_and_says_what() {
    let (mut desk, member) = Desk::new();
    let wider = "-- @watch mere://inbox\nmere.open('mere://two')";
    assert!(parse_watch(wider).is_some(), "the source asks to watch a page");
    desk.stage("1.1.0", wider, 1);
    let review = review_line(desk.app.pending_install.as_ref().expect("it waits"));
    assert!(review.starts_with("Update tidy"), "{review}");
    assert!(review.contains("it asks for more: wakes on"), "{review}");
    assert_eq!(desk.version(member), "1.0.0");
    desk.app.update(Action::ConfirmInstallDenizen);
    assert_eq!(desk.version(member), "1.1.0");
    assert_eq!(desk.app.denizens.residents.len(), 1);
}

#[test]
fn a_stranger_makes_a_separate_install_that_asks() {
    let (mut desk, member) = Desk::new();
    desk.stage("9.0.0", "mere.open('mere://two')", 2);
    let pending = desk.app.pending_install.as_ref().expect("it asks");
    assert_eq!(pending.update_of, None);
    desk.app.update(Action::ConfirmInstallDenizen);
    assert_eq!(desk.app.denizens.residents.len(), 2);
    assert_eq!(desk.version(member), "1.0.0");
}

#[test]
fn an_update_leaves_a_paused_participant_paused_and_follows_the_setting() {
    let (mut desk, member) = Desk::new();
    desk.app.set_denizen_paused(member, true).unwrap();
    desk.stage("1.1.0", "mere.open('mere://two')", 1);
    let lifecycle = desk.app.denizens.residents[&member].binding.lifecycle;
    assert_eq!((desk.version(member).as_str(), lifecycle), ("1.1.0", Lifecycle::Paused));

    desk.app.update(Action::SetUpdatePolicy(UpdatePolicy::Ask));
    desk.stage("1.2.0", "mere.open('mere://three')", 1);
    assert!(desk.app.pending_install.is_some());
    assert_eq!(desk.version(member), "1.1.0");
}
