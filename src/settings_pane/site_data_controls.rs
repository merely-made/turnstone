use super::command_pack_controls::line;
use super::*;

pub(super) fn view(state: &SettingsState) -> SettingsView {
    Box::new(
        el::<_, SettingsState, ()>(
            "section",
            (
                el::<_, SettingsState, ()>("div", "Website data")
                    .attr("class", "list-section-title"),
                line(state.live_settings.site_data().to_string()),
                note("Clearing it signs you out of websites and empties what their pages stored. Pages in a system web view keep their own.".into()),
                el::<_, SettingsState, ()>(
                    "div",
                    button(
                        "Clear website data",
                        |state: &mut SettingsState, _: cambium::PointerClick| {
                            state
                                .live_settings
                                .request_action(crate::action::Action::ClearSiteData);
                        },
                    )
                    .attr("class", "setting-apply setting-danger")
                    .attr("data-action", "clear-site-data"),
                )
                .attr("class", "pack-switch-row"),
            ),
        )
        .attr("aria-label", "Website data"),
    )
}

pub(super) fn note(text: String) -> SettingsView {
    Box::new(el::<_, SettingsState, ()>("div", text).attr("class", "status-line"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_pane::SettingsPane;
    use crate::site_data::{CacheUse, Held};

    #[test]
    fn the_section_says_what_is_kept_and_its_button_asks_to_clear_it() {
        let root = tempfile::tempdir().unwrap();
        let live = LiveSettingsHandle::new(&ApplicationSettings::default());
        let mut pane = SettingsPane::with_live_settings(root.path().into(), Some(live.clone()));
        let held = Held {
            cookies: 3,
            cache: CacheUse::On {
                used_mb: 48,
                limit_mb: 320,
            },
            stored: 1_536,
        };
        assert!(live.publish_site_data(held));
        assert!(!live.publish_site_data(held));
        pane.sync();
        let text = "Cookies: 3. Page cache: 48 MB of 320 MB used. Stored by pages: 1.5 KB.";
        {
            let dom = pane.dom_ref();
            assert!(
                dom.all_with_class(dom.document(), "list-row")
                    .into_iter()
                    .any(|row| dom.child_text_content(row) == text)
            );
        }
        let clear = taproot::Selector::role("button").with_attr("data-action", "clear-site-data");
        let found = taproot::matching_estimated_fixture(&*pane.dom_ref(), &clear);
        assert_eq!(found.len(), 1);
        let _: Vec<()> = pane
            .runner
            .dispatch_click(found[0], cambium::PointerClick::at((0.0, 0.0)));
        assert_eq!(live.take_actions(), [crate::action::Action::ClearSiteData]);
    }
}
