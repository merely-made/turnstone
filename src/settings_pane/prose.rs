//! Local text belongs to a placement. Its byte ranges never address a setting.
use super::{controls_ui::*, *};
use crate::controls::Placement;
use cambium::{StyleRange, lens, styled_textarea};
use knot_document::retained::KnotEditor;

pub(crate) struct Draft {
    pub(super) title: KnotEditor,
    pub(super) text: KnotEditor,
}
impl Draft {
    fn new(place: &Placement) -> Self {
        let editor = |field: &str, source: &str| {
            KnotEditor::scratch(format!("turnstone:panel/{}/{field}.djot", place.id), source)
        };
        Self {
            title: editor("heading", &place.title),
            text: editor("annotation", &place.annotation),
        }
    }
}
pub(super) fn start(place: &Placement) -> SettingsView {
    let place = place.clone();
    press("Heading and note", "edit-prose", move |s| {
        s.bench
            .prose
            .entry(place.id.clone())
            .or_insert_with(|| Draft::new(&place));
    })
}
fn save(s: &mut SettingsState, id: &str) {
    let Some(d) = s.bench.prose.get(id) else {
        return;
    };
    let lib = s.bench.personal.library();
    let Some(source) = lib
        .panels
        .iter()
        .flat_map(|p| &p.blocks)
        .find(|p| p.id == id)
    else {
        return;
    };
    if source.title != d.title.saved_source() || source.annotation != d.text.saved_source() {
        s.bench.message = "This note changed. Your draft is still here.".into();
        return;
    }
    let title = d.title.source().trim().to_owned();
    let text = d.text.source().to_owned();
    s.bench.change(|lib| {
        if let Some(p) = lib
            .panels
            .iter_mut()
            .flat_map(|p| &mut p.blocks)
            .find(|p| p.id == id)
        {
            p.title = title;
            p.annotation = text;
        }
    });
    if s.bench.message.is_empty() {
        #[cfg(not(target_arch = "wasm32"))]
        s.bench.prose.remove(id);
        #[cfg(target_arch = "wasm32")]
        { s.personal.saving_note = Some(id.to_owned()); }
    }
}
pub(super) fn view(s: &SettingsState, place: &Placement, folded: bool) -> Option<SettingsView> {
    let Some(d) = s.bench.prose.get(&place.id) else {
        return (!folded && !place.annotation.is_empty()).then(|| note(&place.annotation));
    };
    let id = place.id.clone();
    let heading = field("Heading", "section-title", move |s| {
        s.bench.prose.get_mut(&id).unwrap().title.input_mut()
    });
    let id = place.id.clone();
    let styles = d
        .text
        .highlights()
        .into_iter()
        .map(|span| StyleRange {
            range: span.range,
            class: format!("syntax-{:?}", span.kind).to_ascii_lowercase(),
        })
        .collect::<Vec<_>>();
    let editor = lens(
        move |t: &mut cambium::TextInput| {
            styled_textarea(t, &styles).attr("aria-label", "Section note")
        },
        move |s: &mut SettingsState| s.bench.prose.get_mut(&id).unwrap().text.input_mut(),
    );
    let apply = place.id.clone();
    let cancel = place.id.clone();
    Some(stack(vec![
        heading,
        title("Section note"),
        Box::new(el("div", editor).attr("class", "pane-input")),
        row(vec![
            press("Save text", "save-prose", move |s| save(s, &apply)),
            press("Cancel", "cancel-prose", move |s| {
                s.bench.prose.remove(&cancel);
            }),
        ]),
    ]))
}

#[cfg(test)]
#[test]
fn section_notes_do_not_edit_or_move_the_source() {
    use crate::controls::{Panel, key};
    let root = tempfile::tempdir().unwrap();
    let mut pane = SettingsPane::new(root.path().into());
    let p = Placement::new("block:Omnibar");
    pane.runner.update(|s| {
        s.bench.panel = key();
        let id = s.bench.panel.clone();
        s.bench.change(|l| {
            l.panels.push(Panel {
                id,
                name: "Reading".into(),
                blocks: vec![p.clone(), Placement::new(&p.source)],
            })
        });
        let mut d = Draft::new(&p);
        *d.text.input_mut() = cambium::TextInput::new("Enter sends plain text here.");
        s.bench.prose.insert(p.id.clone(), d);
    });
    let _ = pane.scene(460, 800, 1.);
    pane.runner.update(|s| {
        save(s, &p.id);
        let lib = s.bench.personal.library();
        let blocks = &lib.panels[0].blocks;
        assert_eq!(blocks[0].annotation, "Enter sends plain text here.");
        assert_eq!(blocks[0].source, blocks[1].source);
        assert_eq!(blocks[1].annotation, "");
        s.bench.personal.undo().unwrap();
        assert_eq!(s.bench.personal.library().panels[0].blocks[0], p);
    });
}
