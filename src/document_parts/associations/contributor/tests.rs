use super::*;
use chirograph::document::{Edition, Part, Reading};
use graphshell_client::remote::parts::{Association, Item, Key, Mode, Relation, Terms};

fn scalar(start: u64, end: u64) -> Selector {
    Selector::Text {
        unit: "scalar".into(),
        start,
        end,
        quote: String::new(),
        prefix: String::new(),
        suffix: String::new(),
    }
}

#[test]
fn received_annotation_reopens_only_the_contributors_exact_occurrence_after_restart() {
    let mut reading = Reading::new(Edition::new(
        "selection",
        "random-op",
        "1",
        "selection-set/1",
    ));
    for name in ["first", "second"] {
        let mut p = Part::new(name, "text", "Quoted");
        p.text = Some("🎻é!".into());
        reading.push(None, p);
    }
    let mut data = Selection {
        reading,
        credit: "Cited".into(),
        assets: Default::default(),
    };
    let mut t = Target::part(&data.reading.edition, "second");
    t.selectors.push(scalar(1, 2));
    let key = Key {
        item: Uuid::new_v4(),
        revision: Uuid::new_v4(),
    };
    let endpoint = Anchor { key, target: t };
    let mut original = Target::part(
        &Edition::new("private", "file:///PRIVATE", "5", "text"),
        "p2",
    );
    original.inclusion = vec!["the second use".into()];
    let mut span = scalar(4, 8);
    if let Selector::Text { unit, .. } = &mut span {
        *unit = "utf16".into();
    }
    original.selectors.push(span);
    let mut first = original.clone();
    first.inclusion = vec!["the first use".into()];
    let id = Uuid::new_v4();
    let mut view = View {
        version: 1,
        owner: [0; 32],
        actor: [1; 32],
        permissions: Default::default(),
        participants: vec![],
        points: vec![],
        items: vec![Item {
            key,
            contributor: [1; 32],
            credit: data.credit.clone(),
            terms: Terms {
                mode: Mode::Deposit,
                retain: false,
                export: false,
                point: false,
            },
            resource: digest(&(key, &data)).unwrap(),
            bytes: 100,
            available: true,
            newer: false,
            audience: None,
        }],
        associations: vec![Association {
            id,
            actor: [2; 32],
            kind: Relation::Annotation("A remark".into()),
            anchors: vec![endpoint.clone()],
        }],
    };
    let mut graph = Graph::new();
    let index = ContributorIndex::capture(&data, [first, original.clone()]).unwrap();
    let edit = index.save(&graph).unwrap();
    ledger::restart(&mut graph, |g| edit.apply(g).unwrap());
    let req = ReturnRequest::association(&view, id, &endpoint, &data).unwrap();
    let returned = req.original(&graph).unwrap();
    assert_eq!(returned.inclusion, original.inclusion);
    assert_eq!(returned.edition, original.edition);
    assert!(
        matches!(&returned.selectors[0],Selector::Text{unit,start:6,end:7,..} if unit=="utf16")
    );
    assert!(req.original(&Graph::new()).is_err());
    assert!(!serde_json::to_string(&view).unwrap().contains("PRIVATE"));
    assert!(!serde_json::to_string(&data).unwrap().contains("PRIVATE"));
    assert!(
        !ledger::held(&graph, FACET)
            .unwrap()
            .to_string()
            .contains('🎻')
    );
    assert!(ReturnRequest::association(&view, Uuid::new_v4(), &endpoint, &data).is_err());
    view.actor = [2; 32];
    assert!(ReturnRequest::association(&view, id, &endpoint, &data).is_err());
    view.actor = [1; 32];
    view.items[0].available = false;
    assert!(ReturnRequest::association(&view, id, &endpoint, &data).is_err());
    view.items[0].available = true;
    data.reading.parts[1].text = Some("Xé!".into());
    assert!(ReturnRequest::association(&view, id, &endpoint, &data).is_err());
}

#[test]
fn rebased_media_stays_exact() {
    let mut req = ReturnRequest {
        fingerprint: digest(&1u8).unwrap(),
        position: 0,
        text: None,
        extent: Some(Selector::Time {
            track: "segment".into(),
            start: 1,
            end: 3,
            rate: 2,
        }),
    };
    let mut original = Target::part(&Edition::new("a", "b", "c", "d"), "track");
    original.selectors = vec![Selector::Time {
        track: "original".into(),
        start: 8000,
        end: 24000,
        rate: 8000,
    }];
    let t = req.translate(original.clone()).unwrap();
    assert!(
        matches!(&t.selectors[0],Selector::Time{track,start:12000,end:20000,rate:8000} if track=="original")
    );
    if let Some(Selector::Time { rate, .. }) = &mut req.extent {
        *rate = 3;
    }
    assert!(req.translate(original.clone()).is_err());
    let region = |space: &str, x, y, width, height| Selector::Region {
        space: space.into(),
        x,
        y,
        width,
        height,
    };
    original.selectors = vec![
        region("observed-pixels", 10, 20, 100, 200),
        Selector::Native {
            scheme: "turnstone.crop/v2".into(),
            value: r#"{"space":"image-pixels"}"#.into(),
        },
    ];
    req.extent = Some(region("image-pixels", 5, 6, 7, 8));
    let t = req.translate(original.clone()).unwrap();
    assert_eq!(t.selectors, [region("image-pixels", 15, 26, 7, 8)]);
    if let Selector::Native { value, .. } = &mut original.selectors[1] {
        *value = r#"{"space":"document-css-px"}"#.into();
    }
    assert!(req.translate(original).is_err());
}
