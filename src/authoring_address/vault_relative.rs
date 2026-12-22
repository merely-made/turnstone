pub(super) fn vault_relative(
    path: &std::path::Path,
    vault_root: &std::path::Path,
) -> Option<String> {
    let canonical_path = std::fs::canonicalize(path);
    let canonical_root = std::fs::canonicalize(vault_root);
    let candidates = [
        (Some(path), Some(vault_root)),
        (
            canonical_path.as_deref().ok(),
            canonical_root.as_deref().ok(),
        ),
        (canonical_path.as_deref().ok(), Some(vault_root)),
        (Some(path), canonical_root.as_deref().ok()),
    ];
    candidates.into_iter().find_map(|(path, root)| {
        let relative = path?.strip_prefix(root?).ok()?;
        let relative = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        (!relative.is_empty()).then_some(relative)
    })
}
