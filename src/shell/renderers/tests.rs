use super::*;
use crate::cambium_pane::RosterGrid;

const RECT: [f32; 4] = [0.0, 0.0, 512.0, 600.0];
const W: u32 = 512;
const H: u32 = 600;

fn pane(n: u64) -> PaneId {
    PaneId(n)
}

#[test]
fn scrollbar_continuation_is_scoped_to_actual_window_pane_plan() {
    let mut renderers = PaneRenderers::default();
    let scrolled = pane(7);
    let quiet = pane(8);
    renderers.roster.insert(scrolled, RosterGrid::new());
    renderers.roster.insert(quiet, RosterGrid::new());
    assert!(renderers.scroll_pane(scrolled, (0.0, 0.0), 0.0, 40.0));
    let surface = |pane| crate::surface::Surface {
        id: crate::surface::SurfaceId::pane(pane),
        kind: crate::surface::SurfaceKind::Pane(pane),
        rect: crate::surface::Rect::new(0.0, 0.0, 512.0, 480.0),
    };
    assert!(
        !renderers.bars_visible_in(&[surface(quiet)]),
        "an unrelated quiet lens owns no fade"
    );
    assert!(
        renderers.bars_visible_in(&[surface(scrolled)]),
        "the scrolled receiving lens keeps painting its fade"
    );
    assert!(
        !renderers.bars_visible_in(&[]),
        "closed or withdrawn pane has no window admission"
    );
    renderers.evict(scrolled);
    assert!(!renderers.bars_visible_in(&[surface(scrolled)]));
}

fn click_tab(grid: &mut RosterGrid, label: &str) {
    let _ = grid.scene(W, H, 1.0);
    let (x, y) = grid
        .resolve(&taproot::Selector::class("tab").containing(label), RECT)
        .unwrap_or_else(|| panic!("the strip must draw a {label} tab"));
    grid.click(x, y, W, H);
}

#[test]
fn two_panes_of_one_kind_resolve_to_two_retained_runners() {
    let mut renderers = PaneRenderers::default();
    let (first, second) = (pane(1), pane(2));

    renderers
        .roster
        .entry(first)
        .or_insert_with(RosterGrid::new);
    renderers
        .roster
        .entry(second)
        .or_insert_with(RosterGrid::new);
    assert_eq!(renderers.retained(), 2, "one runner per pane instance");

    click_tab(
        renderers.roster.get_mut(&first).expect("the first pane"),
        "Links",
    );

    assert_eq!(
        renderers.roster[&first].selected_tab(),
        (1, "Links"),
        "the pane that was clicked moved"
    );
    assert_eq!(
        renderers.roster[&second].selected_tab(),
        (0, "Nodes"),
        "the pane that was not clicked is untouched"
    );
}

#[test]
fn resolving_the_same_pane_twice_keeps_its_state() {
    let mut renderers = PaneRenderers::default();
    let id = pane(7);

    renderers.roster.entry(id).or_insert_with(RosterGrid::new);
    click_tab(renderers.roster.get_mut(&id).expect("retained"), "Links");

    renderers.roster.entry(id).or_insert_with(RosterGrid::new);

    assert_eq!(renderers.retained(), 1, "no second runner was minted");
    assert_eq!(
        renderers.roster[&id].selected_tab(),
        (1, "Links"),
        "the retained selection survived re-resolution"
    );
}

#[test]
fn eviction_takes_one_pane_and_spares_the_rest() {
    let mut renderers = PaneRenderers::default();
    let (doomed, keeper) = (pane(1), pane(2));

    renderers
        .roster
        .entry(doomed)
        .or_insert_with(RosterGrid::new);
    renderers
        .trail
        .entry(doomed)
        .or_insert_with(crate::trail_pane::TrailPane::new);
    renderers
        .roster
        .entry(keeper)
        .or_insert_with(RosterGrid::new);
    assert_eq!(renderers.retained(), 3);

    renderers.evict(doomed);

    assert_eq!(renderers.retained(), 1, "both of the doomed pane's went");
    assert!(!renderers.roster.contains_key(&doomed));
    assert!(!renderers.trail.contains_key(&doomed));
    assert!(
        renderers.roster.contains_key(&keeper),
        "a neighbour's runner is not collateral"
    );
}

#[test]
fn evicting_an_undrawn_pane_is_harmless() {
    let mut renderers = PaneRenderers::default();
    renderers
        .roster
        .entry(pane(1))
        .or_insert_with(RosterGrid::new);
    renderers.evict(pane(99));
    assert_eq!(renderers.retained(), 1);
}
