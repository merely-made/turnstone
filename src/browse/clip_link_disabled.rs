use std::path::PathBuf;

use crate::action::FetchedPage;

#[derive(Debug, Default)]
pub struct SeenClips;

impl SeenClips {
    pub fn kept_in(_: PathBuf) -> Self {
        Self
    }

    pub(crate) fn open(&mut self, _: &str, _: &[u8]) -> Result<FetchedPage, String> {
        Err("This build cannot open signed clips".into())
    }

    pub(crate) fn reopen(&mut self, _: &str, _: &str) -> Option<Result<FetchedPage, String>> {
        None
    }
}

pub(crate) fn clip_file_url(_: &str) -> Option<String> {
    None
}

pub(crate) fn clip_refusal(why: &str) -> FetchedPage {
    FetchedPage::text(Some("text/plain".into()), why.to_string())
}

pub(crate) fn clip_title(_: &str, _: &str) -> Option<String> {
    None
}
