// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;

/// Map a configured projection placement to this pre-A4 chrome surface. A
/// `Pane` placement has no station yet, so it deliberately renders nothing
/// rather than fabricating a second pane tree.
pub(crate) fn chrome_position(
    placement: &ChromePlacement,
    width: f32,
    height: f32,
    item_width: f32,
) -> Option<(f32, f32)> {
    let centred = || ((width - item_width) / 2.0).max(8.0);
    match placement {
        ChromePlacement::Overlay | ChromePlacement::Floating => Some((centred(), CARD_TOP)),
        ChromePlacement::Docked(ChromeEdge::Top) => Some((centred(), 8.0)),
        ChromePlacement::Docked(ChromeEdge::Bottom) => Some((centred(), (height - 52.0).max(8.0))),
        ChromePlacement::Docked(ChromeEdge::Left) => Some((8.0, (height * 0.5 - 18.0).max(8.0))),
        ChromePlacement::Docked(ChromeEdge::Right) => Some((
            (width - item_width - 8.0).max(8.0),
            (height * 0.5 - 18.0).max(8.0),
        )),
        ChromePlacement::Pane(_) | ChromePlacement::Hidden => None,
    }
}

/// The pointer palette's card, in layout pixels (D21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PointerCard {
    pub at: (f32, f32),
    pub width: f32,
    pub height: f32,
}

impl PointerCard {
    pub(crate) fn of(
        omnibar: &OmnibarState,
        chrome: &crate::shell_services::ShellChromeConfig,
    ) -> Option<Self> {
        let context = omnibar.context.as_ref()?;
        let scale = chrome.layout_scale(0);
        let (row, card) = crate::ui::ordinary_chrome_row_metrics(chrome.appearance.ui_zoom);
        Some(Self {
            at: (context.at.0 / scale, context.at.1 / scale),
            width: chrome.omnibar.context_width as f32 * chrome.appearance.zoom(),
            height: omnibar.suggestions.len() as f32 * row + card,
        })
    }
}

/// The data attribute marking the bar's inline address field.
pub(crate) const INLINE_ADDRESS_ATTR: &str = "data-inline-address";

/// The omnibar card's left, top and width. The pointer palette opens at its
/// pointer, pulled inside the window; a card under the inline address field
/// (`inline`: its left, bottom and width) hangs from that field's left edge,
/// never narrower than the card its rows are fitted to;
/// otherwise the card sits where its placement puts it.
pub(crate) fn omnibar_card_frame(
    pointer: Option<PointerCard>,
    inline: Option<(f32, f32, f32)>,
    placement: &ChromePlacement,
    width: f32,
    height: f32,
) -> Option<(f32, f32, f32)> {
    let fit = CARD_W.min((width - 16.0).max(0.0));
    let Some(card) = pointer else {
        if let Some((left, bottom, field_width)) = inline {
            let card_width = field_width.max(CARD_W).min((width - 16.0).max(0.0));
            return Some((
                left.min(width - card_width - 8.0).max(8.0),
                bottom + 4.0,
                card_width,
            ));
        }
        return chrome_position(placement, width, height, fit).map(|(left, top)| (left, top, fit));
    };
    let card_width = card.width.min(fit);
    Some((
        card.at.0.min(width - card_width - 8.0).max(8.0),
        card.at.1.min(height - card.height - 8.0).max(8.0),
        card_width,
    ))
}
