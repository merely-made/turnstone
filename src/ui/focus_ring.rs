use super::*;
use paint_list_api::{
    BorderDetails, BorderItem, BorderSide, BorderStyle, ColorF, CommonPlacement, LayoutPoint,
    LayoutRect, LayoutSideOffsets, NormalBorder,
};

const OUTSET: f32 = 3.0;
const WIDTH: f32 = 2.0;

fn rgb(value: &str) -> Option<[f32; 3]> {
    let inside = value.split_once('(')?.1;
    let mut parts = inside
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f32>().ok().map(|part| part / 255.0));
    Some([parts.next()??, parts.next()??, parts.next()??])
}

fn around((x, y, w, h): NodeRect, view: NodeRect) -> Option<NodeRect> {
    let outset = (x - OUTSET, y - OUTSET, w + 2.0 * OUTSET, h + 2.0 * OUTSET);
    intersect_rect(outset, view)
}

fn draw(
    dom: &cambium_rootstock::WindowDom<'_>,
    snapshot: &LiverySnapshot,
    node: DomNodeId,
    element_scroll: &HashMap<DomNodeId, (f32, f32)>,
    viewport_scroll: (f32, f32),
    viewport: (u32, u32),
    list: &mut LiveryPaintList,
) {
    let Some(visible) = snapshot_visible_rect(
        dom,
        snapshot,
        node,
        element_scroll,
        viewport_scroll,
        viewport,
    ) else {
        return;
    };
    let Some((x, y, w, h)) = clipped_view(
        dom,
        snapshot,
        node,
        element_scroll,
        viewport_scroll,
        viewport,
    )
    .and_then(|view| around(visible, view)) else {
        return;
    };
    let [r, g, b] = snapshot
        .styles()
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
            LayoutPoint::new(w, h),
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
    list.push_host_commands_at(LayoutPoint::new(x, y), &[ring]);
}

impl RetainedSubtreeLayout {
    pub(crate) fn set_focus_ring(&mut self, node: Option<DomNodeId>) {
        self.focus_ring = node;
    }

    #[cfg(test)]
    pub(crate) fn focus_ring(&self) -> Option<DomNodeId> {
        self.focus_ring
    }

    pub(super) fn draw_focus_ring(
        &self,
        view: &cambium_rootstock::WindowDom<'_>,
        list: &mut LiveryPaintList,
    ) {
        if let Some((node, snapshot)) = self.focus_ring.zip(self.snapshot.as_ref()) {
            draw(
                view,
                snapshot,
                node,
                &self.element_scroll,
                (0.0, 0.0),
                logical_size(self.size, self.scale),
                list,
            );
        }
    }
}

impl RetainedLayout {
    #[cfg(test)]
    pub(crate) fn focus_ring(&self) -> Option<DomNodeId> {
        self.focus_ring
    }

    pub(crate) fn set_focus_ring(&mut self, node: Option<DomNodeId>) {
        if self.focus_ring != node {
            self.focus_ring = node;
            self.native_paint = None;
        }
    }

    pub(super) fn draw_focus_ring(
        &self,
        view: &cambium_rootstock::WindowDom<'_>,
        list: &mut LiveryPaintList,
    ) {
        if let Some((node, snapshot)) = self.focus_ring.zip(self.snapshot.as_ref())
            && view.contains(node)
        {
            draw(
                view,
                snapshot,
                node,
                &self.element_scroll,
                self.viewport_scroll,
                self.logical(),
                list,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{around, rgb};

    #[test]
    fn a_computed_colour_is_read() {
        assert_eq!(rgb("rgb(255, 0, 51)"), Some([1.0, 0.0, 0.2]));
        assert_eq!(rgb("rgba(0, 255, 0, 0.5)"), Some([0.0, 1.0, 0.0]));
        assert_eq!(rgb("inherit"), None);
    }

    #[test]
    fn a_ring_stays_inside_what_scrolls_its_control() {
        let view = (10.0, 20.0, 90.0, 60.0);
        assert_eq!(
            around((20.0, 30.0, 40.0, 10.0), view),
            Some((17.0, 27.0, 46.0, 16.0))
        );
        assert_eq!(around(view, view), Some(view));
        assert_eq!(
            around((20.0, 70.0, 40.0, 10.0), view),
            Some((17.0, 67.0, 46.0, 13.0))
        );
    }
}
