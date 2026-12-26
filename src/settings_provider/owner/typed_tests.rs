use super::*;
use crate::{filter_lists, network};

fn owned(root: &std::path::Path) -> SharedApplicationSettingsOwner {
    let settings = ApplicationSettings {
        page_cache_mb: Some(80),
        ..Default::default()
    };
    let provider = ApplicationSettingsProvider::from_settings(root, settings);
    SharedApplicationSettingsOwner::new(provider)
}

fn stored(root: &std::path::Path) -> ApplicationSettings {
    let provider = ApplicationSettingsProvider::load(root).unwrap();
    provider.settings().clone()
}

#[test]
fn a_change_to_the_filter_lists_is_kept_and_leaves_the_other_settings_alone() {
    let root = tempfile::tempdir().unwrap();
    let owner = owned(root.path());
    let address = "https://lists.example/mine.txt";
    let add = filter_lists::Command::Add {
        address: address.to_owned(),
        purpose: fetch::Purpose::Content,
    };
    owner.change_filter_lists(&add).unwrap();
    let update = filter_lists::Command::Update(false);
    owner.change_filter_lists(&update).unwrap();
    let unknown = filter_lists::Command::Use {
        address: "https://lists.example/other.txt".to_owned(),
        on: true,
    };
    assert!(owner.change_filter_lists(&unknown).is_err());
    let stored = stored(root.path());
    assert!(stored.filter_lists[address].on);
    assert!(!stored.filter_lists_update);
    assert_eq!(stored.page_cache_mb, Some(80));
}

#[test]
fn a_change_to_the_network_is_kept_and_leaves_the_other_settings_alone() {
    let root = tempfile::tempdir().unwrap();
    let owner = owned(root.path());
    let script = "https://tree.example/proxy.pac";
    let choose = network::Command::Script(script.to_owned());
    owner.change_network(&choose).unwrap();
    owner
        .change_network(&network::Command::Offline(true))
        .unwrap();
    let not_private = "http://names.example/dns-query".to_owned();
    let refused = owner.change_network(&network::Command::NameService(not_private));
    assert!(matches!(refused, Err(SettingsError::InvalidValue { .. })));
    let stored = stored(root.path());
    assert_eq!(stored.network.proxy, pandect::ProxyChoice::Script);
    assert_eq!(stored.network.script.address, script);
    assert!(stored.network.offline);
    assert!(!stored.network.names.on);
    assert_eq!(stored.page_cache_mb, Some(80));
}
