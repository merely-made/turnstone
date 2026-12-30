//! A transient projection of one showing and the arrangement edges of
//! the active compass path. Never flatten other showings into the tab.
use super::*;
use cambium::scope_navigation::{HistoryTarget, ScopeDirection};

pub const HOLD_MS: u64 = 500;
pub const SLOP: f32 = 8.0;

/// History is horizontal. Up and Down remain immediate scope changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Back,
    Forward,
}

impl Direction {
    pub const BOTH: [Self; 2] = [Self::Back, Self::Forward];

    pub fn from_scope(direction: ScopeDirection) -> Option<Self> {
        match direction {
            ScopeDirection::Back => Some(Self::Back),
            ScopeDirection::Forward => Some(Self::Forward),
            _ => None,
        }
    }

    pub fn scope(self) -> ScopeDirection {
        match self {
            Self::Back => ScopeDirection::Back,
            Self::Forward => ScopeDirection::Forward,
        }
    }

    pub fn forward(self) -> bool {
        self == Self::Forward
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Back => "scope-back",
            Self::Forward => "scope-forward",
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::Back => "Back history",
            Self::Forward => "Forward history",
        }
    }
}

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
    pub direction: Direction,
    pub title: String,
    pub jump: Jump,
}

impl Stop {
    pub fn text(&self) -> String {
        let wider = matches!(self.jump, Jump::Layout { .. } | Jump::Scope);
        let arrow = match (self.direction, wider) {
            (Direction::Back, false) => "‹",
            (Direction::Back, true) => "«",
            (Direction::Forward, false) => "›",
            (Direction::Forward, true) => "»",
        };
        format!("{arrow}  {}", self.title)
    }

    pub fn name(&self) -> String {
        let kind = match self.jump {
            Jump::Layout { .. } if self.direction.forward() => "Forward to layout",
            Jump::Layout { .. } => "Restore layout",
            Jump::Scope if self.direction.forward() => "Forward to scope",
            Jump::Scope => "Back to scope",
            _ if self.direction.forward() => "Next page in this tab",
            _ => "Previous page in this tab",
        };
        format!("{kind}: {}", self.title)
    }
}

/// Walk a copy; stepping is cheap and preserves repeated occurrences with
/// identical labels. Matched page steps precede a crossing unless that
/// crossing is the ordinary next destination. Keep other tab steps together.
pub fn rows<P: ScopeValue, A: ScopeValue>(
    nav: &ScopeNavigation<P, A>,
    crossings: &Crossings,
    direction: Direction,
    next: Option<HistoryTarget>,
    mut pages: Vec<Stop>,
    matches: impl Fn(&ScopeVisit<P, A>, &Jump) -> bool,
    label: impl Fn(&ScopeVisit<P, A>) -> String,
) -> Vec<Stop> {
    let Some(next) = next else { return Vec::new() };
    let forward = direction.forward();
    let mut rows = Vec::new();
    if let HistoryTarget::Trail(title) = &next
        && crossing(nav, crossings, forward).is_none()
    {
        rows.push(Stop {
            direction,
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
    while let Some(destination) = trail.destination(forward) {
        distance += 1;
        // The same child owns the edge in both directions. Forward
        // follows the cursor's selected child, not the next ordinal.
        let child = if forward {
            slot(destination)
        } else {
            trail.current().and_then(slot)
        };
        if !trail.step(forward) {
            break;
        }
        let Some(visit) = trail.current() else { break };
        let Some((child, edge)) = child.and_then(|id| crossings.get(&id).map(|edge| (id, edge)))
        else {
            if pages
                .get(newer)
                .is_some_and(|row| matches(visit, &row.jump))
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
        let title = if forward {
            edge["name"]
                .as_str()
                .unwrap_or("Next arrangement")
                .to_owned()
        } else {
            let previous = slot(visit)
                .and_then(|id| crossings.get(&id))
                .and_then(|edge| edge["name"].as_str())
                .unwrap_or("Previous layout");
            format!("{} · {previous}", label(visit))
        };
        rows.push(Stop {
            direction,
            title,
            jump: Jump::Layout { child, distance },
        });
        rows.append(&mut pages);
    }
    rows.extend(pages);
    rows
}

/// Move the shared cursor as repeated single reader steps would, without
/// displaying the intermediate pages. A local-only stop replaces the
/// current bookmark, never a layout edge. Only its last value matters
/// when we rejoin the shared trail. The caller captures the final stop.
pub fn align_reader<P: ScopeValue, A: ScopeValue, T>(
    nav: &mut ScopeNavigation<P, A>,
    crossings: &Crossings,
    forward: bool,
    path: &[T],
    matches: impl Fn(&ScopeVisit<P, A>, &T) -> bool,
    capture: impl Fn(&mut ScopeVisit<P, A>, &T),
) {
    let mut local = None;
    for page in path {
        let Some(next) = nav.destination(forward) else {
            break;
        };
        if crossing(nav, crossings, forward).is_some() {
            break;
        }
        if !matches(next, page) {
            local = Some(page);
            continue;
        }
        if let Some(previous) = local.take()
            && let Some(mut here) = nav.current().cloned()
        {
            capture(&mut here, previous);
            nav.capture(here);
        }
        nav.step(forward);
    }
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
