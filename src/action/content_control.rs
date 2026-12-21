#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentControl {
    Navigate(String),
    Back,
    Forward,
    Reload,
    Stop,
}
