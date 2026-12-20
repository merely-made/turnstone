use super::*;

pub(crate) fn chrome_row_width(text: &str) -> f32 {
    let mut dom = ScriptedDom::new();
    let root = dom.document();
    let row = dom.create_element(qual("div"));
    dom.set_attribute(row, qual("class"), "omni-row");
    dom.set_attribute(row, qual("style"), "position: absolute; width: 8000px;");
    let t = dom.create_text(text);
    dom.append_child(row, t);
    dom.append_child(root, row);

    let plist = livery_paint_list(&dom, CHROME_SHEET, 8192, 600);
    let mut right = 0f32;
    for cmd in plist.commands() {
        if let paint_list_api::PaintCmd::DrawText(run) = cmd {
            for glyph in &run.glyphs {
                right = right.max(run.placement.bounds.min.x + glyph.point.x);
            }
        }
    }
    let start = 8.0;
    (right - start + 14.0).max(0.0)
}
