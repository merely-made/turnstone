//! Text coordinates use Unicode scalar offsets within the approved reading.
//! Neither local narrowing nor pointing carries source text or context.
use super::{Reading, Selector, Target};

pub fn describe(target: &Target) -> String {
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

pub fn ranged(reading: &Reading, mut target: Target, input: &str) -> Result<Target, String> {
    let part = reading
        .parts
        .iter()
        .find(|p| p.id == target.part)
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
    target.selectors = vec![selector];
    if !reading.contains(&target) {
        return Err("Range outside the disclosed selection".into());
    }
    Ok(target)
}

/// Search only the already approved reading in its original order.
pub fn matching(reading: &Reading, query: &str) -> Option<Vec<usize>> {
    let term = query.trim().to_lowercase();
    (!term.is_empty()).then(|| {
        reading
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                (p.label.to_lowercase().contains(&term)
                    || p.kind.to_lowercase().contains(&term)
                    || p.roles
                        .iter()
                        .any(|role| role.name.to_lowercase().contains(&term))
                    || p.text
                        .as_ref()
                        .is_some_and(|t| t.to_lowercase().contains(&term)))
                .then_some(i)
            })
            .collect()
    })
}
