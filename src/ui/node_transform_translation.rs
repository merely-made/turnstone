use super::*;

pub(super) fn node_transform_translation(
    snapshot: &LiverySnapshot,
    node: DomNodeId,
) -> (f32, f32) {
    let (Some(style), Some(fragment)) =
        (snapshot.styles().get(node), snapshot.fragments().get(node))
    else {
        return (0.0, 0.0);
    };
    style
        .transform
        .to_matrix(16.0, (fragment.width, fragment.height))
        .map_or((0.0, 0.0), |matrix| (matrix.e, matrix.f))
}
