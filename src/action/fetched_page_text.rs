use super::*;

impl FetchedPage {
    pub fn text(content_type: Option<String>, body: impl Into<String>) -> Self {
        let body = body.into();
        let bytes = body.as_bytes().to_vec();
        Self {
            status: None,
            content_type,
            content_disposition: None,
            bytes,
            body,
            http_response: None,
        }
    }
}
