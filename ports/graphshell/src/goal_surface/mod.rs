// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Re-export of the shared `graphshell_host::goal_surface` view and runner,
//! plus the port-local `GraphshellApp` tag-suggestion adapter.

pub use graphshell_host::goal_surface::*;

pub mod suggest;
#[cfg(test)]
mod suggest_tests;
