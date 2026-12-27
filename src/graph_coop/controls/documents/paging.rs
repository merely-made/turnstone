use super::*;

pub(super) fn controls<S: 'static>(
    out: &mut Vec<Child<S>>,
    ui: &Actions<S>,
    panel: &Panel,
    key: coop::parts::Key,
    body: &Selection,
) {
    let (offset, end, count) = panel.documents.paging(key, body.reading.parts.len());
    line(
        out,
        format!(
            "Showing {}–{end} of {count} matching parts",
            if count > 0 { offset + 1 } else { 0 }
        ),
    );
    if offset > 0 {
        out.push(ui.run("Previous parts", move |panel| {
            panel.documents.page(key, false);
            Ok(())
        }));
    }
    if end < count {
        out.push(ui.run("Next parts", move |panel| {
            panel.documents.page(key, true);
            Ok(())
        }));
    }
    out.push(ui.run("Apply local filter and page size", move |panel| {
        panel
            .documents
            .find(key, &panel.inputs[9].text(), &panel.inputs[10].text())
    }));
    out.push(ui.run("Collapse selection", move |panel| {
        panel.documents.collapse(key);
        Ok(())
    }));
}
