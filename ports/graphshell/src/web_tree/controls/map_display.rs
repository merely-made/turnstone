//! View-local paint choices, deliberately outside the document and Co-op state.
use super::*;

const KEY: &str = "turnstone.map.adaptive-detail.v1";

pub(in crate::web_tree) struct MapDisplay {
    pub(in crate::web_tree) fit_pending: Cell<bool>,
    default: Cell<bool>,
    choice: Cell<Option<bool>>,
    unsaved: Cell<bool>,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

impl MapDisplay {
    pub(in crate::web_tree) fn load(fit: bool) -> Self {
        let value = storage().and_then(|store| store.get_item(KEY).ok().flatten());
        Self {
            fit_pending: Cell::new(fit),
            default: Cell::new(value.as_deref() == Some("adaptive")),
            choice: Cell::new(None),
            unsaved: Cell::new(false),
        }
    }

    pub(in crate::web_tree) fn adaptive(&self) -> bool {
        self.choice.get().unwrap_or(self.default.get())
    }

    #[cfg(feature = "product")]
    pub(in crate::web_tree) fn changes(&self) -> (bool, bool) {
        (self.choice.get().is_some(), self.default.get())
    }

    pub(in crate::web_tree) fn append_controls(&self, buttons: &mut Vec<Child>) {
        let current = self.choice.get();
        let default = self.default.get();
        for (label, choice) in [
            ("Map detail: default", None),
            ("Map detail: full", Some(false)),
            ("Map detail: adaptive", Some(true)),
        ] {
            let selected = current == choice;
            let action = button(label, move |page: &mut TreePage, _| {
                page.shared.map_display.choice.set(choice);
                page.shared.dirty.set(true);
            })
            .attr("aria-pressed", if selected { "true" } else { "false" });
            buttons.push(Box::new(action));
        }
        let label = if default {
            "Default: adaptive"
        } else {
            "Default: full"
        };
        let action = button(label, |page: &mut TreePage, _| {
            let settings = &page.shared.map_display;
            let on = !settings.default.get();
            let saved = storage().is_some_and(|store| {
                store
                    .set_item(KEY, if on { "adaptive" } else { "full" })
                    .is_ok()
            });
            settings.default.set(on);
            settings.unsaved.set(!saved);
            page.shared.dirty.set(true);
        })
        .attr(
            "aria-label",
            "Simplify distant icons on crowded Maps by default",
        )
        .attr("aria-pressed", if default { "true" } else { "false" });
        buttons.push(Box::new(action));
        if self.unsaved.get() {
            buttons.push(Box::new(
                el(
                    "span",
                    "Default applies to this tab only. Storage unavailable.",
                )
                .attr("role", "status"),
            ));
        }
    }
}
