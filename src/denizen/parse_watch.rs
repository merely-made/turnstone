pub fn parse_watch(source: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let rest = line
            .trim()
            .strip_prefix("--")?
            .trim()
            .strip_prefix("@watch")?;
        let url = rest.trim();
        (!url.is_empty()).then(|| url.to_string())
    })
}
