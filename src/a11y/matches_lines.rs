pub(crate) fn matches_lines(lines: &[String], query: &str) -> bool {
    let mut remaining = lines.iter();
    query
        .split(" >> ")
        .all(|part| !part.is_empty() && remaining.any(|line| line.contains(part)))
}
