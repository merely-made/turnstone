use cambium::ClipboardCommand;
use inker::{SessionButtonState, SessionInput, SessionModifiers};
use winit::keyboard::{Key as WinitKey, NamedKey as WinitNamedKey};

use super::super::super::clipboard::{PageEdit, page_edit};
use super::super::super::controller_input::{offer_page_key, page_key};
use super::super::super::keys::KeyStroke;
use super::*;

const PAGE: SurfaceId = SurfaceId(10);
const FORM: &str = "<!doctype html><style>*{margin:0;padding:0;border:0}\
    input,textarea{display:block;width:240px;height:30px;font:16px monospace}</style>\
    <body><input aria-label='line' value='one two'>\
    <input aria-label='secret' type='password' value='hush'>\
    <textarea aria-label='lines'>first</textarea><p>plain words</p>";

fn page() -> Pool {
    let controller = pelt_core::PeltController::new(
        pelt_core::native::sessions(),
        inker::SurfaceEngineRegistry::new(),
        pelt_core::PeltControllerConfig::from_request(
            inker::routing::ENGINE_GENET_LIVERY,
            SessionSpawnRequest::new("https://fixture.test/form")
                .with_body(FORM)
                .with_content_type("text/html")
                .with_viewport(300, 200),
        ),
        super::super::super::ShellClock(std::time::Instant::now()),
    )
    .unwrap();
    let mut pool = Pool::new();
    pool.insert(key(7), PeltContent::from_controller(controller, route()));
    let mut placement = placed(key(7), 0, 0.0, true);
    placement.rect = pelt_core::WorkspaceRect::new(0.0, 0.0, 300.0, 200.0);
    pool.set_placements([(PAGE, placement)]);
    pool.try_frame(&PAGE).unwrap();
    pool
}

fn field(pool: &mut Pool, name: &str) -> inker::DocumentA11yNode {
    pool.try_frame(&PAGE).unwrap();
    let controller = pool.content(&key(7)).unwrap().document().unwrap();
    let projection = controller.session().accessibility_projection().unwrap();
    projection
        .nodes()
        .iter()
        .find(|node| node.name.as_deref() == Some(name))
        .unwrap()
        .clone()
}

fn value(pool: &mut Pool, name: &str) -> String {
    field(pool, name).value.unwrap_or_default()
}

fn drag(pool: &mut Pool, from: [f32; 2], to: [f32; 2]) {
    let controller = pool.content_mut(&key(7)).unwrap().document_mut().unwrap();
    let session = controller.session_mut();
    session.pointer_down(from[0], from[1]);
    if from != to {
        session.pointer_move(to[0], to[1]);
    }
    session.pointer_up(to[0], to[1]);
    pool.try_frame(&PAGE).unwrap();
}

fn select(pool: &mut Pool, name: &str) {
    let bounds = field(pool, name).bounds.unwrap();
    let line = bounds.y + 8.0;
    drag(pool, [bounds.x + 1.0, line], [bounds.x + bounds.width - 2.0, line]);
}

fn end_of(pool: &mut Pool, name: &str) {
    let bounds = field(pool, name).bounds.unwrap();
    let at = [bounds.x + bounds.width - 2.0, bounds.y + 8.0];
    drag(pool, at, at);
}

fn send(pool: &mut Pool, input: SessionInput) -> Option<bool> {
    Some(pool.input_at(0, PeltInput::Session(input)).handled)
}

fn press(pool: &mut Pool, key: WinitKey, modifiers: SessionModifiers) -> bool {
    let offer = page_key(KeyStroke::new(&key), SessionButtonState::Pressed, modifiers).unwrap();
    offer_page_key(offer, |input| send(pool, input)).unwrap()
}

fn letter(text: &str) -> WinitKey {
    WinitKey::Character(text.into())
}

fn focus() -> FocusTarget {
    FocusTarget::Content {
        node: uuid::Uuid::from_u128(7),
        appearance: PAGE,
    }
}

#[test]
fn typed_keys_reach_the_focused_page_field() {
    let control = SessionModifiers {
        control: true,
        ..Default::default()
    };
    let mut pool = page();
    assert!(!press(&mut pool, letter("a"), Default::default()));
    end_of(&mut pool, "line");
    for text in ["!", " ", "é"] {
        assert!(press(&mut pool, letter(text), Default::default()));
    }
    assert_eq!(value(&mut pool, "line"), "one two! é");
    assert!(press(&mut pool, WinitKey::Named(WinitNamedKey::Backspace), Default::default()));
    press(&mut pool, letter("b"), control);
    assert_eq!(value(&mut pool, "line"), "one two! ");
    end_of(&mut pool, "lines");
    assert!(press(&mut pool, WinitKey::Named(WinitNamedKey::Enter), Default::default()));
    assert!(press(&mut pool, letter("x"), Default::default()));
    assert_eq!(value(&mut pool, "lines"), "first\nx");
}

#[test]
fn delete_with_nothing_left_to_delete_still_belongs_to_the_field() {
    let mut pool = page();
    assert!(!super::super::document_accepts_ime(&pool, focus(), 0));
    end_of(&mut pool, "line");
    press(&mut pool, WinitKey::Named(WinitNamedKey::Delete), Default::default());
    assert_eq!(value(&mut pool, "line"), "one two");
    assert!(super::super::document_accepts_ime(&pool, focus(), 0));
}

#[test]
fn page_text_is_copied_cut_and_pasted_where_it_may_be() {
    use ClipboardCommand::{Copy, Cut, Paste};
    let mut pool = page();
    for command in [Copy, Cut, Paste] {
        assert_eq!(page_edit(&mut pool, PAGE, command), None);
    }

    select(&mut pool, "line");
    let held = "one two".to_owned();
    assert_eq!(page_edit(&mut pool, PAGE, Copy), Some(PageEdit::Copy(held.clone())));
    assert_eq!(page_edit(&mut pool, PAGE, Cut), Some(PageEdit::Cut(held)));
    assert_eq!(page_edit(&mut pool, PAGE, Paste), Some(PageEdit::Paste { lines: false }));
    press(&mut pool, WinitKey::Named(WinitNamedKey::Delete), Default::default());
    assert_eq!(value(&mut pool, "line"), "");
    assert_eq!(send(&mut pool, SessionInput::Text("three".into())), Some(true));
    assert_eq!(value(&mut pool, "line"), "three");
    assert_eq!(page_edit(&mut pool, PAGE, Cut), None, "nothing is selected");

    select(&mut pool, "secret");
    assert_eq!(page_edit(&mut pool, PAGE, Copy), None);
    assert_eq!(page_edit(&mut pool, PAGE, Cut), None);
    assert_eq!(page_edit(&mut pool, PAGE, Paste), Some(PageEdit::Paste { lines: false }));

    select(&mut pool, "lines");
    assert_eq!(page_edit(&mut pool, PAGE, Cut), Some(PageEdit::Cut("first".into())));
    assert_eq!(page_edit(&mut pool, PAGE, Paste), Some(PageEdit::Paste { lines: true }));

    let words = pool
        .content(&key(7))
        .and_then(PeltContent::document)
        .and_then(|page| page.session().text_target("plain words"))
        .unwrap();
    drag(&mut pool, words.anchor, words.focus);
    assert_eq!(page_edit(&mut pool, PAGE, Copy), Some(PageEdit::Copy("plain words".into())));
    assert_eq!(page_edit(&mut pool, PAGE, Cut), None, "page text is not editable");
    assert_eq!(page_edit(&mut pool, PAGE, Paste), None, "page text is not editable");
}
