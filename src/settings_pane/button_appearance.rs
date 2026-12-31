use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) enum Preview {
    #[default]
    Normal,
    Pressed,
    Focused,
    Disabled,
    Unavailable,
}
impl Preview {
    fn next(self) -> Self {
        match self {
            Self::Normal => Self::Pressed,
            Self::Pressed => Self::Focused,
            Self::Focused => Self::Disabled,
            Self::Disabled => Self::Unavailable,
            Self::Unavailable => Self::Normal,
        }
    }
}

pub(super) fn preview(d: &Draft, personal: &crate::controls::personal::Personal) -> SettingsView {
    let style = &d.group.style;
    let (w, h) = style.toolbar_size(d.group.division, d.nav);
    let hot = (d.preview == Preview::Pressed).then_some(d.selected);
    let effect = match d.preview {
        Preview::Focused => "outline:2px solid currentColor",
        Preview::Disabled => "opacity:.45",
        Preview::Unavailable => "opacity:.45;text-decoration:line-through",
        _ => "",
    };
    let n = d.group.members.len();
    let mut marks: Vec<SettingsView> =
        crate::controls::paint::region(style, d.group.division, n, w, h, hot);
    let current = d.current();
    for (i, member) in d.group.members.iter().enumerate() {
        let m = if i == d.selected { &current } else { member };
        let (x, y) = d.group.division.center(i, n, w, h);
        let label = if m.icon.is_empty() { &m.label } else { &m.icon };
        let effect = if i == d.selected { effect } else { "" };
        marks.push(Box::new(el("span",label.clone()).attr("style",format!(
            "position:absolute;left:{x}px;top:{y}px;transform:translate(-50%,-50%);white-space:nowrap;{effect}"))));
    }
    let mut items = vec![Box::new(
        el("div", marks)
            .attr("role", "img")
            .attr("aria-label", "Button preview")
            .attr(
                "style",
                format!("position:relative;overflow:hidden;width:{w}px;height:{h}px"),
            ),
    ) as SettingsView];
    items.push(press(
        &format!("Preview: {:?}", d.preview),
        "preview-state",
        |s| {
            let d = edit(s);
            d.preview = d.preview.next();
        },
    ));
    let commands = personal.commands();
    let issues = if current.label.is_empty() {
        "Enter a label".into()
    } else if current.binding.command.is_empty() {
        "Choose a click command".into()
    } else if d.scripted {
        "No script runs during preview.".into()
    } else if let Some(id) = current
        .binding
        .actions()
        .into_iter()
        .find(|id| !id.is_empty() && !commands.contains_key(*id))
    {
        format!("Unavailable command: {id}")
    } else {
        let mut help = vec![];
        for (gesture, id) in ["Click", "Secondary", "Hold", "Wheel up", "Wheel down"]
            .into_iter()
            .zip(current.binding.actions())
        {
            if let Some(label) = commands.get(id) {
                help.push(format!("{gesture}: {label}"));
            }
        }
        help.join(" · ")
    };
    items.push(note(issues));
    stack(items)
}

pub(super) fn appearance(d: &Draft) -> Vec<SettingsView> {
    let style = &d.group.style;
    let mut out = vec![
        title("Shape and footprint"),
        row(vec![
            press(&format!("{:?}", style.shape), "shape", |s| {
                use Shape::*;
                let st = &mut edit(s).group.style;
                st.shape = match st.shape {
                    Rounded => Capsule,
                    Capsule => Bevel,
                    Bevel => Circle,
                    Circle => Rounded,
                };
            }),
            press(&format!("{:?}", d.group.division), "divide", |s| {
                use Division::*;
                let g = &mut edit(s).group;
                g.division = match g.division {
                    Row => Column,
                    Column => Wedges,
                    Wedges => Row,
                };
                if g.division == Wedges {
                    g.style.shape = Shape::Circle;
                }
            }),
            press(
                if style.accent { "Accent" } else { "Neutral" },
                "accent",
                |s| edit(s).group.style.accent ^= true,
            ),
        ]),
    ];
    let mut controls = vec![];
    for (name, v) in [
        ("Width", style.width),
        ("Height", style.height),
        ("Radius", style.radius.into()),
        ("Padding", style.padding.into()),
        ("Gap", style.gap.into()),
    ] {
        for up in [false, true] {
            controls.push(press(
                &format!("{name} {v} {}", if up { "+" } else { "−" }),
                name,
                move |s| {
                    let st = &mut edit(s).group.style;
                    let adjust = |n: u16, step, min, max| {
                        if up {
                            n.saturating_add(step).min(max)
                        } else {
                            n.saturating_sub(step).max(min)
                        }
                    };
                    match name {
                        "Width" => st.width = adjust(st.width, 4, 24, 360),
                        "Height" => st.height = adjust(st.height, 2, 20, 240),
                        "Radius" => st.radius = adjust(st.radius.into(), 1, 0, 120) as u8,
                        "Padding" => st.padding = adjust(st.padding.into(), 1, 0, 24) as u8,
                        _ => st.gap = adjust(st.gap.into(), 1, 0, 24) as u8,
                    }
                },
            ));
        }
    }
    out.push(row(controls));
    out
}
