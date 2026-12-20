use std::path::Path;

pub(crate) fn refusal(file: &Path, form: &str) -> String {
    format!(
        "{} is in an old form this build does not read ({form}); it is left as it is",
        file.display()
    )
}
