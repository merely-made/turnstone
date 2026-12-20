pub(super) fn catalog_options(catalog: &[(&str, &str)]) -> Vec<(String, String)> {
    catalog
        .iter()
        .map(|(id, label)| ((*id).to_string(), (*label).to_string()))
        .collect()
}
