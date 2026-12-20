pub(crate) fn titlebar_height(zoom: f32, insets: cambium_rootstock::TitlebarInsets) -> f32 {
    cambium::ShellMetrics::toolbar_height(zoom).max(insets.height)
}
