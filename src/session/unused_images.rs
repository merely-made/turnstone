use super::*;
use std::collections::HashSet;

fn images_of(graph: &Graph) -> HashSet<String> {
    graph
        .nodes()
        .flat_map(|(_, node)| node.images.values())
        .map(|image| image.hex())
        .collect()
}

pub fn unused_images(data_root: &Path, graph: &Graph) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(images_dir(data_root)) else {
        return Vec::new();
    };
    let used = images_of(graph);
    entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit()))
        .filter(|name| !used.contains(name))
        .collect()
}

pub fn drop_images(data_root: &Path, unused: &[String], graph: &Graph) -> usize {
    if unused.is_empty() {
        return 0;
    }
    let used = images_of(graph);
    unused
        .iter()
        .filter(|name| !used.contains(*name))
        .filter(|name| std::fs::remove_file(images_dir(data_root).join(name)).is_ok())
        .count()
}
