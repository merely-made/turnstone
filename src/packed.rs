use serde::Serialize;
use serde::de::DeserializeOwned;

pub(crate) fn join(heading: &impl Serialize, bodies: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let heading = serde_json::to_vec(heading).map_err(|error| error.to_string())?;
    let length = u32::try_from(heading.len()).map_err(|error| error.to_string())?;
    Ok([&length.to_be_bytes(), heading.as_slice(), &bodies.concat()].concat())
}

pub(crate) fn split<H: DeserializeOwned>(
    packed: &[u8],
    sizes: impl FnOnce(&H) -> &[u64],
) -> Option<(H, Vec<Vec<u8>>)> {
    let (length, rest) = packed.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
    let (heading, mut rest) = rest.split_at_checked(length)?;
    let heading: H = serde_json::from_slice(heading).ok()?;
    let mut bodies = Vec::new();
    for size in sizes(&heading) {
        let (body, after) = rest.split_at_checked(usize::try_from(*size).ok()?)?;
        bodies.push(body.to_vec());
        rest = after;
    }
    rest.is_empty().then_some((heading, bodies))
}
