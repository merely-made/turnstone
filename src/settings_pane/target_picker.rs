fn targets(s: &SettingsState, d: &Draft) -> SettingsView {
    use subjects::*;
    let k = d.group.members[d.selected].key.clone();
    let t = d.targets.get(&k).cloned().unwrap_or_default();
    let samples = s.bench.personal.desk(|d| d.sources.clone());
    let label = samples
        .resolve(&t.rule)
        .map(Source::describe)
        .unwrap_or_else(|e| e);
    let mut rows = vec![
        title("Actions · target and reading"),
        note(format!(
            "{} · {label} · {}",
            match t.rule {
                Rule::Follow(_) => "Following pane",
                Rule::Pin(_) => "Pinned subject",
                Rule::Current => "Current context",
            },
            match t.reading {
                Reading::Label => "Button label",
                Reading::Selection => "Selection count",
                Reading::Zoom => "Page zoom",
                Reading::Pane => "Pane name",
                Reading::Subject => "Subject",
            }
        )),
    ];
    let set = |caption: &str, rule: Rule| {
        let k = k.clone();
        press(caption, "choose-subject", move |s| {
            edit(s).targets.entry(k.clone()).or_default().rule = rule.clone()
        })
    };
    rows.push(set("Current context", Rule::Current));
    for src in &samples.rows {
        rows.push(row(vec![
            note(src.describe()),
            set("Follow this pane", Rule::Follow(src.pane.clone())),
            set("Pin this subject", Rule::Pin(src.subject.clone())),
        ]));
    }
    let mut readings = vec![];
    for (caption, r) in [
        ("Label", Reading::Label),
        ("Pane name", Reading::Pane),
        ("Subject", Reading::Subject),
        ("Selection count", Reading::Selection),
        ("Page zoom", Reading::Zoom),
    ] {
        if r != Reading::Label && samples.resolve(&t.rule).and_then(|v| v.read(r)).is_err() {
            continue;
        }
        let k = k.clone();
        readings.push(press(caption, "choose-reading", move |s| {
            edit(s).targets.entry(k.clone()).or_default().reading = r
        }));
    }
    rows.push(row(readings));
    stack(rows)
}
