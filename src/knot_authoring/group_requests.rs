// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

use super::*;
use crate::document_versions::group_route::{Opening, Pending};
use knot_document::DocumentCheckpointHooks;

#[derive(Default)]
pub(super) struct GroupRequests {
    opening: Option<Opening>,
    pending: Option<(u64, Pending)>,
}

impl KnotDocumentSession {
    pub(super) fn request_group_version(&mut self, action: group_versions::Action) {
        self.poll_group_version();
        let wake = self.review_wake();
        let Some(c) = self.checkpoint.as_mut() else {
            return;
        };
        if c.group.pending.is_some() {
            return;
        }
        self.runner.update(|state| {
            let selected = state.opened_version.as_ref().map(|v| v.0.as_str());
            let result =
                group_versions::prepare(&mut state.group_versions, action, selected, &c.hooks)
                    .and_then(|command| {
                        if let Some((moot, action)) = command {
                            let opening = c
                                .group
                                .opening
                                .ok_or("Open the Place under an unlocked identity first")?;
                            c.group.pending = Some((
                                state.group_versions.binding(),
                                c.hooks.group_submit(opening, moot, action, wake)?,
                            ));
                        }
                        Ok(())
                    });
            if let Err(e) = result {
                state.group_versions.complete(Err(e));
            }
        });
    }
    pub(super) fn poll_group_version(&mut self) -> bool {
        let wake = self.review_wake();
        let Some(c) = self.checkpoint.as_mut() else {
            return false;
        };
        let current = c.hooks.group_opening();
        if c.group.opening != current {
            c.group = GroupRequests {
                opening: current,
                pending: None,
            };
            self.runner
                .update(|state| state.group_versions = Default::default());
            return true;
        }
        if c.group.pending.is_none()
            && let Some(opening) = current
            && let Some((moot, action)) = self.runner.state().group_versions.recheck_due()
        {
            match c.hooks.group_submit(opening, moot, action, wake) {
                Ok(job) => {
                    c.group.pending = Some((self.runner.state().group_versions.binding(), job))
                },
                Err(reason) => {
                    self.runner.update(|state| {
                        state.group_versions.invalidate_opened(reason);
                    });
                    return true;
                },
            }
        }
        let Some((binding, result)) = c
            .group
            .pending
            .as_ref()
            .and_then(|(id, job)| job.take().map(|r| (*id, r)))
        else {
            return false;
        };
        c.group.pending = None;
        if self.runner.state().group_versions.binding() == binding
            && c.hooks.history_available()
            && current.is_some()
            && c.hooks.group_opening() == current
        {
            self.runner.update(|state| {
                if let Err(reason) = &result {
                    state.group_versions.invalidate_opened(reason.clone());
                }
                state.group_versions.complete(result);
            });
        }
        true
    }
}
