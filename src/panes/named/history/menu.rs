//! A transient projection of one showing and the arrangement edges of
//! the active Back path. Never flatten other showings into the tab.
use super::*;
use cambium::scope_navigation::HistoryTarget;

pub const HOLD_MS: u64 = 500;
pub const SLOP: f32 = 8.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Jump {
    Reader {
        from: Uuid,
        to: Uuid,
        distance: usize,
    },
    Surface {
        from: Uuid,
        address: String,
        distance: usize,
    },
    Layout {
        child: usize,
        distance: usize,
    },
    Scope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub title: String,
    pub jump: Jump,
}

impl Stop {
    pub fn text(&self) -> String {
        let arrow = match self.jump {
            Jump::Layout { .. } | Jump::Scope => "«",
            _ => "‹",
        };
        format!("{arrow}  {}", self.title)
    }

    pub fn name(&self) -> String {
        let kind = match self.jump {
            Jump::Layout { .. } => "Restore layout",
            Jump::Scope => "Back to scope",
            _ => "Previous page in this tab",
        };
        format!("{kind}: {}", self.title)
    }
}

/// Walk a copy; stepping is cheap and preserves repeated occurrences with
/// identical labels. Keep the matched newer links ahead of the crossing,
/// and leave the remainder of the incoming tab's older history together.
pub fn rows<P: ScopeValue, A: ScopeValue>(
    nav: &ScopeNavigation<P, A>,
    crossings: &Crossings,
    next: Option<HistoryTarget>,
    mut pages: Vec<Stop>,
    matches: impl Fn(&ScopeVisit<P, A>, &Jump) -> bool,
    label: impl Fn(&ScopeVisit<P, A>) -> String,
) -> Vec<Stop> {
    let Some(next) = next else { return Vec::new() };
    let mut rows = Vec::new();
    if let HistoryTarget::Trail(title) = &next
        && crossing(nav, crossings, false).is_none()
    {
        rows.push(Stop {
            title: title.clone(),
            jump: Jump::Scope,
        });
    }
    if crossings.is_empty() {
        rows.extend(pages);
        return rows;
    }
    let mut trail = nav.clone();
    // step() moves just the lineage cursor. Index immutable slots once.
    let slots: std::collections::HashMap<_, _> = trail
        .visits()
        .enumerate()
        .map(|(i, v)| (std::ptr::from_ref(v), i))
        .collect();
    let slot = |v: &ScopeVisit<P, A>| slots.get(&std::ptr::from_ref(v)).copied();
    let mut newer = 0;
    let mut distance = 0;
    while trail.destination(false).is_some() {
        distance += 1;
        let child = trail.current().and_then(slot);
        if !trail.step(false) {
            break;
        }
        let Some(parent) = trail.current() else { break };
        let Some(child) = child.filter(|id| crossings.contains_key(id)) else {
            if pages
                .get(newer)
                .is_some_and(|row| matches(parent, &row.jump))
            {
                newer += 1;
            }
            continue;
        };
        if rows.is_empty() && matches!(next, HistoryTarget::Page) {
            // In-page links can advance only the live cursor, without
            // adding intermediate scope visits.
            if newer == 0 {
                newer = pages
                    .iter()
                    .position(|row| nav.current().is_some_and(|v| matches(v, &row.jump)))
                    .map_or(pages.len(), |i| i + 1);
            }
            rows.extend(pages.drain(..newer));
        }
        let previous = slot(parent)
            .and_then(|id| crossings.get(&id))
            .and_then(|edge| edge["name"].as_str())
            .unwrap_or("Previous layout");
        rows.push(Stop {
            title: format!("{} · {previous}", label(parent)),
            jump: Jump::Layout { child, distance },
        });
        rows.append(&mut pages);
    }
    rows.extend(pages);
    rows
}

/// Validate the selected crossing on a private candidate. No intermediate
/// restore, navigation, network request or save takes place.
///
/// # Errors
/// Returns an error when the requested step is missing or no longer
/// crosses an arrangement on the active branch.
pub fn destination<P: ScopeValue, A: ScopeValue>(
    mut nav: ScopeNavigation<P, A>,
    crossings: &Crossings,
    forward: bool,
    distance: usize,
) -> Result<(ScopeNavigation<P, A>, &Value), String> {
    let missing = "That arrangement is no longer on this path";
    if distance == 0 {
        return Err(missing.into());
    }
    for _ in 1..distance {
        if !nav.step(forward) {
            return Err(missing.into());
        }
    }
    let edge = crossing(&nav, crossings, forward).ok_or(missing)?;
    if !nav.step(forward) {
        return Err(missing.into());
    }
    Ok((nav, edge))
}
