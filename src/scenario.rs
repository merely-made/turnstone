#[derive(Debug)]
pub enum Step {
    Open(String),
    SeedTree(usize),
    ImportClip(String),
    ExportClip(String),
    Omnibar {
        command: bool,
    },
    Type(String),
    Insert(String),
    Key(EditKey),
    KeyWindow(usize, EditKey),
    Act(String),
    Script(String),
    Click(f32, f32),
    CtrlClick(f32, f32),
    RevealGraphMember(uuid::Uuid),
    ClickContentWindow(usize, f32, f32),
    Press(f32, f32),
    Release(f32, f32),
    Move(f32, f32),
    Touch(u64, inker::PointerPhase, f32, f32, Option<f32>),
    RightClick(f32, f32),
    Scroll(f32, f32, f32, f32),
    ScrollReader(String, f32),
    RecordReaderAppearances(String),
    RecordIdle(String),
    RecordUxTree(String),
    SelectGraphMember(String),
    ClickNoteMember,
    RecordGraphFolds(String, usize),
    RecordGraphScene(String),
    ActivateGraphFold(usize),
    DoubleClickGraphNode(String),
    ClickRow(String),
    ClickTab(String),
    ClickNode(String),
    ClickReadingReference(String),
    Drag((f32, f32), (f32, f32)),
    DragTab(String, String, Option<String>),
    DragTabOut(String),
    DropFile(f32, f32, String),
    HoverFile(f32, f32, String),
    AssertWbCells(CmpOp, usize),
    AssertWbCell(String),
    AssertWbFraction(CmpOp, f32),
    AssertA11y(String),
    AssertWindows(CmpOp, usize),
    AssertLensPane(String),
    AssertLensSurface(String),
    AssertNoPane(String),
    AssertNoSurface(String),
    AssertReaderAppearances(CmpOp, usize),
    AssertReaderSources(CmpOp, usize),
    AssertReaderRole(String),
    AssertReaderViewport(String),
    AssertReaderScroll(String, CmpOp, f32),
    AssertContentSessionsIdle,
    AssertContentReady,
    AssertNoLensPane(String),
    AssertActiveRatio(CmpOp, f32),
    AssertSessions(CmpOp, usize),
    AssertSession(String),
    AssertNodes(CmpOp, usize),
    AssertEnergy(CmpOp, f32),
    AssertPhysicsRunning(bool),
    AssertOverlaps(CmpOp, usize),
    CaptureLens(String),
    AssertRatio(CmpOp, f32),
    Settle(u32),
    Capture(String),
    CapturesDiffer(String, String),
    ScrollPaneWindow(u64, f32, f32, f32, f32),
    AssertOmnibar(bool),
    AssertScrolled(bool),
    AssertText(String),
    AssertFocused(String),
    AssertBrowserFetch(String),
    AssertLinkPreview(String),
    AssertSurface(String),
    AssertFocus(String),
    AssertPane(String),
    AssertMaximized(bool),
    AssertRow(String),
    AssertNoRow(String),
    AssertTab(String),
    Divider(f32),
    AssertSuggestions(CmpOp, usize),
    AssertVisible,
    AssertContentLive,
    AssertEvent(String),
    WaitRow(u32, String),
    WaitStatus(u32, String),
    WaitFile(u32, String),
    WaitKnot(u32, String),
    WaitSourceCapture(u32, u64, String),
    WaitSavedSources(u32),
    WaitResearchSearch(u32),
    WaitSourceTarget(u32, String),
    WaitStructuredResult(u32),
    WaitStructuredAuthorSave(u32),
    WaitStructuredIdle(u32),
    WaitStructuredLimitRefusal(u32),
    WaitSavedReader(u32),
    WaitRetainedClip(u32),
    WaitRetainedReader(u32),
    RecordPlace(String),
    RecordSourceCaptures(String),
    RecordSavedSources(String),
    RecordStructuredResearch(String),
    RecordStructuredStatus(String),
    RecordRuntime(String),
    RecordComparison(String),
    ChooseSuggestion(String),
    AssertNoAction(String),
    ChooseCapturedSource {
        name: String,
        ordinal: u64,
    },
    ChooseSavedResult(String),
    QueueAct(String),
    DeliverAct,
    TouchFile(String),
    Log(String),
}

pub(crate) fn observed_saved_result(
    value: &serde_json::Value,
    session: &str,
) -> Result<String, String> {
    if value["schema"] != "turnstone.structured-observation/v1"
        || value["session"].as_str() != Some(session)
        || value["historical"] != false
        || value["busy"] != false
    {
        return Err("saved result observation is not current for this session".into());
    }
    let saved = value["saved_manifest"]
        .as_str()
        .ok_or("saved result missing")?;
    if saved.is_empty() || value["content_manifest"].as_str() != Some(saved) {
        return Err("saved result identity mismatch".into());
    }
    Ok(saved.to_string())
}

pub(crate) fn observed_capture_manifest(
    value: &serde_json::Value,
    session: &str,
    ordinal: u64,
) -> Result<String, String> {
    let values = value
        .as_array()
        .ok_or("capture observation is not an array")?;
    let matches: Vec<_> = values
        .iter()
        .filter(|item| {
            item["session"].as_str() == Some(session)
                && item["ordinal"].as_u64() == Some(ordinal)
                && item["phase"] == "saved"
        })
        .collect();
    let [item] = matches.as_slice() else {
        return Err("capture observation absent or ambiguous".into());
    };
    let manifest = item["stored"]["annotation_manifest"]
        .as_str()
        .ok_or("capture manifest missing")?;
    if manifest.is_empty() {
        return Err("empty capture manifest".into());
    }
    Ok(manifest.to_string())
}

pub(crate) fn suggestion_target(labels: &[String], label: &str) -> Result<usize, String> {
    let exact: Vec<_> = labels
        .iter()
        .enumerate()
        .filter(|(_, value)| value.as_str() == label || value.strip_prefix("› ") == Some(label))
        .map(|(index, _)| index)
        .collect();
    let matches = if exact.is_empty() {
        labels
            .iter()
            .enumerate()
            .filter(|(_, value)| value.contains(label))
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    } else {
        exact
    };
    match matches.as_slice() {
        [target] => Ok(*target),
        _ => Err(format!("suggestion is absent or ambiguous: {label}")),
    }
}

#[derive(Debug)]
pub enum EditKey {
    DocumentParts,
    DocumentPartsAlias,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    ShiftRight,
    ShiftLeft,
    ShiftEnter,
    SelectAll,
    Home,
    End,
    PageDown,
    PageUp,
    Space,
    Save,
    Find,
    KeepCommand,
    FrameFocus,
    NextArea,
    PreviousArea,
    FrameClose,
    ReopenReading,
    BackTab,
    Ctrl(char),
    NextTile,
    PreviousTile,
    Reload,
}

#[derive(Debug)]
pub enum CmpOp {
    Eq,
    Ge,
    Le,
}

#[cfg(test)]
#[path = "scenario/tests.rs"]
mod tests;

#[path = "scenario/parse_xy.rs"]
mod parse_xy;
use parse_xy::parse_xy;
#[path = "scenario/expand_env.rs"]
mod expand_env;
pub mod seed;
pub(crate) use expand_env::expand_env;
#[path = "scenario/parse.rs"]
mod parse;
#[path = "scenario/pack_verbs.rs"]
pub(crate) mod pack_verbs;
#[path = "scenario/mod_verbs.rs"]
pub(crate) mod mod_verbs;
pub use parse::parse;

pub(crate) fn source_target_ready(actions: &[(String, crate::action::Action)], url: &str) -> bool {
    actions.iter().filter(|(label, action)| label == "Save source and keep"
        && matches!(action, crate::action::Action::CaptureSourceDocument { target } if target.url == url))
        .count() == 1
}

pub(crate) fn source_target_wait_diagnostic(app: &crate::app::App, url: &str) -> String {
    match app.browser_command_target() {
        None => "no browser command target".into(),
        Some((_, current)) if current != url => "browser command target differs".into(),
        Some((node, _)) => match app.source_capture_target(node) {
            Err(reason) => format!("source admission refused: {reason}"),
            Ok(_) => "admitted source has no unique capture action".into(),
        },
    }
}
