//! A wire ends at a named step. Moving an editor row changes only the
//! drawing, not the edge, the execution plan or a paused run.
use super::*;
fn stroke(x: usize, y: usize, w: usize, h: usize, color: &str) -> SettingsView {
    Box::new(el("span",()).attr("aria-hidden","true").attr("style",
 format!("position:absolute;pointer-events:none;left:{x}px;top:{y}px;width:{w}px;height:{h}px;background-color:{color}")))
}
pub(super) fn caption(s: &SettingsState, op: &Op) -> String {
    match op {
        Op::Command(id) => s
            .bench
            .personal
            .commands()
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("Missing: {id}")),
        Op::Child(id) => s.bench.personal.library().workflow(id).map_or_else(
            |_| "Missing workflow".into(),
            |p| format!("Call {} · r{}", p.name, p.revision),
        ),
        Op::Reading(r) => format!("Read {r:?}"),
        Op::Text(t) => format!("Text · {t}"),
        Op::Count(n) => format!("Number · {n}"),
        Op::Flag(b) => {
            if *b {
                "True".into()
            } else {
                "False".into()
            }
        },
        Op::Equal(a, b) => format!("{a} equals {b}"),
        Op::Both(a, b) => format!("{a} and {b}"),
        Op::Not(a) => format!("Not {a}"),
        Op::Choose(c, a, b) => format!("If {c}, use {a}, else {b}"),
    }
}
pub(super) fn diagram(s: &SettingsState) -> SettingsView {
    let e = &s.bench.circuit;
    let steps = &e.draft.steps;
    let mut nodes = vec![];
    const GAP: usize = 40;
    const LEFT: usize = 72;
    for (i, step) in steps.iter().enumerate() {
        let id = step.id.clone();
        let y = i * GAP + GAP / 2;
        for (from, color, slot) in step
            .op
            .inputs()
            .into_iter()
            .map(|x| (x, "#479ace", 0))
            .chain(step.when.iter().map(|(x, _)| (x.as_str(), "#ce9147", 1)))
            .chain(step.after.iter().map(|x| (x.as_str(), "#83949d", 2)))
        {
            let Some(start) = steps.iter().position(|s| s.id == from) else {
                continue;
            };
            let x = 6 + (start % 6) * 10 + slot * 2;
            let a = start * GAP + GAP / 2 + 6;
            let b = y - 8 + slot * 5;
            let weight = if from == e.selected || e.selected == id {
                2
            } else {
                1
            };
            nodes.push(stroke(x, a, LEFT - x, weight, color));
            nodes.push(stroke(x, a.min(b), weight, a.abs_diff(b) + weight, color));
            nodes.push(stroke(x, b, LEFT - x, weight, color));
            nodes.push(stroke(LEFT - 3, b - 2, 5, 5, color));
        }
        let label = format!(
            "{} · {}{}",
            id,
            caption(s, &step.op),
            if e.draft.output == id {
                " → output"
            } else {
                ""
            }
        );
        let selected = e.selected == id;
        let border = if selected {
            "border:2px solid #479ace"
        } else {
            ""
        };
        let style = format!(
            "position:absolute;left:{LEFT}px;top:{}px;height:32px;max-width:70%;\
             overflow:hidden;white-space:nowrap;{border}",
            y - 16
        );
        let action = button(
            &label,
            move |s: &mut SettingsState, _: cambium::PointerClick| edit(s).selected = id.clone(),
        )
        .attr("aria-label", label)
        .attr("aria-pressed", selected.to_string())
        .attr("class", "shell-control personal-action")
        .attr("style", style);
        nodes.push(Box::new(action) as SettingsView);
    }
    let h = steps.len() * GAP;
    stack(vec![
        note("Blue: input · Amber: branch · Grey: wait for"),
        Box::new(el("div", nodes).attr(
            "style",
            format!("position:relative;height:{h}px;width:100%"),
        )),
    ])
}
