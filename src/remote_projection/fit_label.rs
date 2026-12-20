pub(super) fn fit_label() -> &'static str {
    cambium::catalogue::label(cambium::catalogue::ids::VIEW_FIT).unwrap_or("Fit to view")
}
