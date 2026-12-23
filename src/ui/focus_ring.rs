use super::*;
use paint_list_api::{
    BorderDetails, BorderItem, BorderSide, BorderStyle, ColorF, CommonPlacement, LayoutPoint,
    LayoutRect, LayoutSideOffsets, NormalBorder,
};

const OUTSET: f32 = 3.0;
const WIDTH: f32 = 2.0;

/// The red, green and blue of a computed `rgb()` or `rgba()` value.
fn rgb(value: &str) -> Option<[f32; 3]> {
    let inside = value.split_once('(')?.1;
    let mut parts = inside
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f32>().ok().map(|part| part / 255.0));
    Some([parts.next()??, parts.next()??, parts.next()??])
}

impl RetainedSubtreeLayout {
    pub(crate) fn set_focus_ring(&mut self, node: Option<DomNodeId>) {
        self.focus_ring = node;
    }

    #[cfg(test)]
    pub(crate) fn focus_ring(&self) -> Option<DomNodeId> {
        self.focus_ring
    }

    /// Rings the control the keys go to, in that control's own text colour.
    pub(super) fn draw_focus_ring(
        &self,
        view: &SubtreeView<'_, ScriptedDom>,
        list: &mut LiveryPaintList,
    ) {
        let Some((node, snapshot)) = self.focus_ring.zip(self.snapshot.as_ref()) else {
            return;
        };
        let Some((x, y, w, h)) = snapshot_visible_rect(
            view,
            snapshot,
            node,
            &self.element_scroll,
            (0.0, 0.0),
            logical_size(self.size, self.scale),
        ) else {
            return;
        };
        let [r, g, b] = snapshot
            .styles
            .computed_style(node, "color")
            .and_then(|value| rgb(&value))
            .unwrap_or([0.67, 0.80, 1.0]);
        let side = BorderSide {
            color: ColorF::new(r, g, b, 1.0),
            style: BorderStyle::Solid,
        };
        let ring = PaintCmd::DrawBorder(BorderItem {
            placement: CommonPlacement::new(LayoutRect::new(
                LayoutPoint::zero(),
                LayoutPoint::new(w + 2.0 * OUTSET, h + 2.0 * OUTSET),
            )),
            widths: LayoutSideOffsets::new(WIDTH, WIDTH, WIDTH, WIDTH),
            details: BorderDetails::Normal(NormalBorder {
                left: side,
                right: side,
                top: side,
                bottom: side,
                ..NormalBorder::default()
            }),
        });
        list.push_host_commands_at(LayoutPoint::new(x - OUTSET, y - OUTSET), &[ring]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_computed_colour_is_read() {
        assert_eq!(super::rgb("rgb(255, 0, 51)"), Some([1.0, 0.0, 0.2]));
        assert_eq!(super::rgb("rgba(0, 255, 0, 0.5)"), Some([0.0, 1.0, 0.0]));
        assert_eq!(super::rgb("inherit"), None);
    }
}
