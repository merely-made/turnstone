mod nomadnet;
mod trust_mark;

pub use nomadnet::{NomadNetAddress, parse_address};
pub use trust_mark::TrustMark;

pub fn is_http_address(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

pub fn normalize_address(text: &str) -> Option<String> {
    if parse_address(text).is_some() {
        return Some(text.to_string());
    }
    if text.contains("://") {
        return Some(text.to_string());
    }
    let host_like =
        !text.contains(' ') && text.contains('.') && !text.starts_with('.') && !text.ends_with('.');
    host_like.then(|| format!("https://{text}"))
}

pub fn external_address(address: &str) -> Option<url::Url> {
    let url = url::Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_an_address_does_not_grant_external_navigation() {
        for text in [
            "file:///x",
            "javascript:alert(1)",
            "data:text/plain,hello",
            "https://user:pass@mer3ly.net",
            "gemini://mer3ly.net",
        ] {
            assert!(external_address(text).is_none());
        }
        assert_eq!(
            external_address("https://mer3ly.net/path").unwrap().path(),
            "/path"
        );
    }
}
