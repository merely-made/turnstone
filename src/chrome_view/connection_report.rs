use super::*;
use crate::app::sites::Command;
use crate::content::PAGE_ORIGIN;

pub(super) fn rows(state: &ChromeState) -> Vec<ChromeView> {
    let heading = el("div", "Connection report").attr("class", "connection-heading");
    let mut rows: Vec<ChromeView> = vec![Box::new(heading)];
    for (key, value) in &state.connection_report {
        let fact = (
            el("span", key.clone()).attr("class", "connection-key"),
            el("span", value.clone()).attr("class", "connection-value"),
        );
        rows.push(Box::new(el("div", fact).attr("class", "connection-row")));
    }
    let report = &state.connection_report;
    if let Some((_, origin)) = report.iter().find(|(key, _)| key == PAGE_ORIGIN) {
        if let Some(on) = state.site_filtering {
            let label = match on {
                true => "Turn filter lists off here",
                false => "Turn filter lists on here",
            };
            let command = Command::Filtering {
                origin: origin.clone(),
                on: !on,
            };
            let name = format!("{label}: {origin}");
            rows.push(browser_control(
                label,
                &name,
                Some(ChromeIntent::Site(command)),
            ));
        }
        let name = format!("Site settings for {origin}");
        let intent = ChromeIntent::Site(Command::Show(Some(origin.clone())));
        rows.push(browser_control("Site settings…", &name, Some(intent)));
    }
    rows.push(cambium::shell_control(
        "Close",
        "Close connection report",
        Default::default(),
        |state: &mut ChromeState, _: PointerClick| {
            menu_button::toggle_menu(state, ChromeMenu::ConnectionReport)
        },
    ));
    rows
}
