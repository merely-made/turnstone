use super::*;

pub(super) fn browser_button(label: impl Into<String>, intent: Option<ChromeIntent>) -> ChromeView {
    let label = label.into();
    browser_control(label.clone(), &label, intent)
}
