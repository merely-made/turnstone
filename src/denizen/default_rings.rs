pub fn default_rings() -> Vec<crate::ring::Ring> {
    use crate::ring::Ring;
    vec![Ring::Navigate, Ring::Panes, Ring::Dispatch]
}
