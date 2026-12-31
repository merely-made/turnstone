use super::{blocks::*, *};
use crate::controls::{query::*, *};

#[test]
fn hidden_settings_query_uses_the_real_owner_and_keeps_the_layout() {
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().into());
    pane.runner.update(|s| {
        let mut q = Query {
            terms: "address bar".into(),
            ..Default::default()
        };
        let entries = index(s);
        assert_eq!(q.select(&entries).len(), 4);
        q.terms = "omnibar.enter.map".into();
        assert_eq!(q.select(&entries).len(), 1);
        for name in ["network", "site data"] {
            q.terms = name.into();
            assert!(q.select(&entries).iter().any(|e| e.kind == "section"));
        }
        let key = composition::component_key("chrome.shellbar.visible");
        let tx = s
            .arrangement
            .preview(arrangement::ArrangementOperation::Hide(key.clone()))
            .unwrap();
        s.arrangement.commit(tx).unwrap();
        q.terms = "chrome.shellbar.visible".into();
        let entries = index(s);
        assert_eq!(q.select(&entries).len(), 1);
        q.scope = Scope::Here;
        assert!(q.select(&entries).is_empty());
        q.scope = Scope::Settings;
        s.bench.open(q);
    });
    let _scene = pane.scene(420, 640, 1.);
    for class in ["toggle", "setting-apply"] {
        let node = {
            let dom = pane.dom_ref();
            let owner = dom.all_with_class(dom.document(), "settings-owned-row")[0];
            dom.all_with_class(owner, class)[0]
        };
        let _: Vec<()> = pane
            .runner
            .dispatch_click(node, cambium::PointerClick::at((0., 0.)));
    }
    pane.runner.update(|s| {
        let k = composition::component_key("chrome.shellbar.visible");
        let entries = index(s);
        let q = s.bench.current();
        let matching = q.select(&entries);
        assert_eq!(matching[0].changed, Some(true));
        s.bench.clear();
        assert!(s.arrangement.accepted().unplaced.contains(&k));
        assert!(!s.rows[&k].session.snapshot().dirty);
    });
}
#[test]
fn duplicate_block_has_independent_drafts_and_query_instances() {
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().into());
    pane.runner.update(|s| {
        let entries = index(s);
        let e = entries
            .iter()
            .find(|e| e.subject == "omnibar.search.template")
            .unwrap();
        let mut query = Query {
            id: key(),
            name: "Address bar".into(),
            terms: "address bar".into(),
            ..Default::default()
        };
        let first = Placement::new("block:Omnibar");
        let second = Placement::new(&query.id);
        let panel = Panel {
            id: key(),
            name: "Personal".into(),
            blocks: vec![first.clone(), second.clone()],
        };
        s.bench.change(|l| {
            l.panels.push(panel.clone());
            l.queries.push(query.clone());
        });
        s.bench.panel = panel.id;
        commands::refresh_settings(s);
        let k1 = row_key(s, e, &first.id).unwrap();
        let k2 = row_key(s, e, &second.id).unwrap();
        let a = s.rows[&k1].session.clone();
        let b = s.rows[&k2].session.clone();
        assert_ne!(k1, k2);
        b.record_edit(SettingValue::Text("unfinished".into()));
        let value = SettingValue::Text("https://example.org/?q=%s".into());
        a.record_edit(value.clone());
        row_commands::apply_instance(s, &k1, value.clone(), a.snapshot().edit_generation);
        assert_eq!(a.snapshot().observed_spec.value, value);
        assert_eq!(
            b.snapshot().draft_value,
            SettingValue::Text("unfinished".into())
        );
        assert!(b.snapshot().is_unsettled());
        let before = results(s, &query, &entries, &second.id);
        assert!(before.contains(&e.id));
        query.terms = "unmatched".into();
        assert!(results(s, &query, &entries, &second.id).contains(&e.id));
        assert!(results(s, &query, &[], &second.id).is_empty());
    });
    let _scene = pane.scene(460, 650, 1.);
}

#[test]
fn saved_here_never_falls_back_to_the_whole_settings_layout() {
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().into());
    pane.runner.update(|s| {
        let panel = key();
        let q = Query {
            id: key(),
            name: "Here".into(),
            scope: Scope::Here,
            panel: panel.clone(),
            ..Default::default()
        };
        s.bench.change(|l| {
            l.queries.push(q.clone());
            l.panels.push(Panel {
                id: panel.clone(),
                name: "My controls".into(),
                blocks: vec![Placement::new("block:Omnibar"), Placement::new(&q.id)],
            });
        });
        s.bench.open(q.clone());
        assert!(s.bench.active() && !s.bench.advanced);
        let entries = index(s);
        let results = q.select(&entries);
        assert_eq!(results.iter().filter(|e| e.kind == "setting").count(), 4);
        assert!(results.iter().all(|e| e.section == "Omnibar"));
        s.bench.change(|l| l.panels.clear());
        assert!(q.select(&index(s)).is_empty());
    });
}
