use super::*;
use chirograph::document::Selector;

pub(super) fn show_part<S: 'static>(
    out: &mut Vec<Child<S>>,
    s: &Selection,
    part: &chirograph::document::Part,
) {
    use base64::Engine;
    line(out, format!("{} · {} · {}", part.id, part.label, part.kind));
    for role in &part.roles {
        let status = if role.inferred {
            "Inferred role"
        } else {
            "Role"
        };
        line(out, format!("{status}: {} · {}", role.name, role.evidence));
    }
    if let Some(text) = &part.text {
        line(out, text.clone())
    }
    for id in &part.assets {
        if let Some(bytes) = s.assets.get(id) {
            line(out, format!("{id} · {} bytes", bytes.len()));
            // Only reviewed, embedded bytes can become media sources.
            if let Some(mime) = image::guess_format(bytes)
                .ok()
                .and_then(|format| match format {
                    image::ImageFormat::Png => Some("image/png"),
                    image::ImageFormat::Jpeg => Some("image/jpeg"),
                    image::ImageFormat::WebP => Some("image/webp"),
                    image::ImageFormat::Gif => Some("image/gif"),
                    _ => None,
                })
            {
                let url = format!(
                    "data:{mime};base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                );
                out.push(Box::new(
                    el("img", ())
                        .attr("src", url)
                        .attr("alt", part.label.clone())
                        .attr("class", "coop-asset"),
                ));
            } else if matches!(
                part.kind.as_str(),
                "audio/wav"
                    | "audio/x-wav"
                    | "audio/mpeg"
                    | "audio/mp4"
                    | "audio/ogg"
                    | "audio/webm"
                    | "video/mp4"
                    | "video/webm"
            ) {
                let tag = if part.kind.starts_with("audio/") {
                    "audio"
                } else {
                    "video"
                };
                let url = format!(
                    "data:{};base64,{}",
                    part.kind,
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                );
                out.push(Box::new(
                    el(tag, ())
                        .attr("controls", "controls")
                        .attr("preload", "none")
                        .attr("src", url)
                        .attr("class", "coop-asset"),
                ));
            }
        }
    }
}

pub(super) fn describe(target: &Target) -> String {
    let mut text = target.part.clone();
    if !target.inclusion.is_empty() {
        text.push_str(&format!(" · use {}", target.inclusion.join(" → ")));
    }
    for sel in &target.selectors {
        let details = match sel {
            Selector::Text {
                start, end, unit, ..
            } => format!("{unit} {start}..{end}"),
            Selector::Region {
                space,
                x,
                y,
                width,
                height,
            } => format!("{space} {x},{y} {width}×{height}"),
            Selector::Time {
                track,
                start,
                end,
                rate,
            } => format!("{track} {start}..{end} at {rate}/s"),
            Selector::Native { scheme, .. } => scheme.clone(),
        };
        text.push_str(&format!(" · {details}"));
    }
    text
}

fn ranged(body: &Selection, mut base: Anchor, input: &str) -> Result<Anchor, String> {
    let part = body
        .reading
        .parts
        .iter()
        .find(|p| p.id == base.target.part)
        .ok_or("Unknown part")?;
    let numbers: Vec<i64> = input
        .split(',')
        .map(|s| s.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| "Enter comma-separated coordinates")?;
    let coordinate = |n: i64| u64::try_from(n).map_err(|_| "Expected a nonnegative coordinate");
    let selector = match numbers.as_slice() {
        [a, b] if part.text.is_some() => Selector::Text {
            unit: "scalar".into(),
            start: coordinate(*a)?,
            end: coordinate(*b)?,
            quote: String::new(),
            prefix: String::new(),
            suffix: String::new(),
        },
        [a, b] => part
            .selectors
            .iter()
            .find_map(|s| match s {
                Selector::Time { track, rate, .. } => Some((track.clone(), *rate)),
                _ => None,
            })
            .map(|(track, rate)| -> Result<_, String> {
                Ok(Selector::Time {
                    track,
                    rate,
                    start: coordinate(*a)?,
                    end: coordinate(*b)?,
                })
            })
            .ok_or("Expected a timed part")??,
        [x, y, w, h] => {
            let space = part
                .selectors
                .iter()
                .find_map(|s| match s {
                    Selector::Region { space, .. } => Some(space.clone()),
                    _ => None,
                })
                .ok_or("Expected a region")?;
            Selector::Region {
                space,
                x: *x,
                y: *y,
                width: coordinate(*w)?,
                height: coordinate(*h)?,
            }
        },
        _ => return Err("Use start,end or x,y,width,height".into()),
    };
    base.target.selectors = vec![selector];
    if !body.resolves(&base.target) {
        return Err("Range outside the disclosed selection".into());
    }
    Ok(base)
}

/// A local narrower target changes only the subsequent explicit action.
/// Text coordinates are zero-based Unicode scalar offsets, never excerpts.
pub(super) fn scope<S: 'static>(
    out: &mut Vec<Child<S>>,
    ui: &Actions<S>,
    panel: &Panel,
    view: &coop::parts::View,
    base: Anchor,
) -> Anchor {
    if !(view.can_point(base.key) || view.permissions.annotate || view.permissions.arrange) {
        return base;
    }
    if let Some(active) = panel.documents.range.as_ref()
        && active.key == base.key
        && active.target.part == base.target.part
        && active.target.inclusion == base.target.inclusion
    {
        line(
            out,
            format!("Scoped actions · {}", describe(&active.target)),
        );
        out.push(ui.run("Use full part", |panel| {
            panel.documents.range = None;
            Ok(())
        }));
        return active.clone();
    }
    let endpoint = base.clone();
    out.push(ui.run(
        "Use range · characters from 0, pixels or track units",
        move |panel| {
            let body = panel
                .documents
                .open
                .get(&endpoint.key)
                .ok_or("Selection closed")?;
            panel.documents.range = Some(ranged(body, endpoint.clone(), &panel.inputs[7].text())?);
            Ok(())
        },
    ));
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use chirograph::document::{Edition, Part, Reading};
    #[test]
    fn subtargets_stay_within_approved_content_without_quoting() {
        let mut reading = Reading::new(Edition::new("room", "copy", "1", "review"));
        let mut p = Part::new("a", "text/plain", "Text");
        p.text = Some("A🌱B".into());
        reading.push(None, p);
        let mut region = Part::new("i", "image/png", "Crop");
        region.selectors.push(Selector::Region {
            space: "pixels".into(),
            x: 0,
            y: 0,
            width: 18,
            height: 7,
        });
        reading.push(None, region);
        let mut media = Part::new("m", "video/mp4", "Track");
        media.selectors.push(Selector::Time {
            track: "video".into(),
            rate: 12,
            start: 0,
            end: 300,
        });
        reading.push(None, media);
        let body = Selection {
            reading,
            credit: "source".into(),
            assets: Default::default(),
        };
        let base = |id: &str| Anchor {
            key: coop::parts::Key {
                item: Uuid::nil(),
                revision: Uuid::nil(),
            },
            target: Target::part(&body.reading.edition, id),
        };
        let a = ranged(&body, base("a"), "1,2").unwrap();
        assert_eq!(a.target.selectors[0].excerpt("A🌱B"), Some("🌱"));
        assert!(!serde_json::to_string(&a).unwrap().contains("🌱"));
        for (id, good, bad) in [
            ("a", "0,3", "2,4"),
            ("i", "2,4,16,3", "2,4,16,4"),
            ("m", "20,300", "20,301"),
        ] {
            assert!(ranged(&body, base(id), good).is_ok());
            assert!(ranged(&body, base(id), bad).is_err());
        }
    }
}

pub(super) fn subject<S: 'static>(
    out: &mut Vec<Child<S>>,
    ui: &Actions<S>,
    panel: &Panel,
    view: &coop::parts::View,
    subject: Anchor,
) {
    let subject = scope(out, ui, panel, view, subject);
    if view.can_point(subject.key) {
        let anchor = subject.clone();
        out.push(ui.run("Point", move |panel| {
            panel.part(Action::Point {
                anchor: anchor.clone(),
                expires: coop::now_ms() + 12_000,
            })
        }));
    }
    if view.permissions.annotate {
        for (label, kind) in [
            ("Annotate", Relation::Annotation as fn(String) -> Relation),
            ("Tag", Relation::Tag),
        ] {
            let target = subject.clone();
            out.push(ui.run(label, move |panel| {
                panel.part(Action::Associate {
                    anchors: vec![target.clone()],
                    kind: kind(panel.inputs[4].text().into()),
                })
            }));
        }
        let initial = subject.clone();
        out.push(ui.run("Select endpoint", move |panel| {
            panel.documents.first = Some(initial.clone());
            Ok(())
        }));
        if let Some(first) = &panel.documents.first {
            for (label, kind) in [
                ("Link here", Relation::Link as fn(String) -> Relation),
                ("Group", Relation::Group),
            ] {
                let pair = vec![first.clone(), subject.clone()];
                out.push(ui.run(label, move |panel| {
                    panel.part(Action::Associate {
                        anchors: pair.clone(),
                        kind: kind(panel.inputs[4].text().into()),
                    })
                }));
            }
        }
    }
    if view.permissions.arrange {
        out.push(ui.run("Share position (x%,y%)", move |panel| {
            let xy = panel.inputs[4]
                .text()
                .split(',')
                .map(|s| s.trim().parse::<i64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "Use x,y")?;
            let position: [i64; 2] = xy.try_into().map_err(|_| "Use x,y")?;
            if !position.iter().all(|v| (0..=100).contains(v)) {
                return Err("Use percentages between 0 and 100".into());
            }
            panel.part(Action::Associate {
                anchors: vec![subject.clone()],
                kind: Relation::Arrangement(vec![position]),
            })
        }))
    }
}
