// Copyright 2026 Mark Alan Boykin
// SPDX-License-Identifier: MPL-2.0

//! The refusal for a saved file in a form this build no longer reads.
use std::path::Path;

/// Names the file and the form it is in. The caller leaves the file alone.
pub(crate) fn refusal(file: &Path, form: &str) -> String {
    format!(
        "{} is in an old form this build does not read ({form}); it is left as it is",
        file.display()
    )
}
