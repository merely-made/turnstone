use std::path::Path;

use eidetic::Store;
use muniment::FjallStore;
use pandect::PersonaId;

pub fn cookie_dir(data_root: &Path) -> std::path::PathBuf {
    data_root.join("cookies")
}

pub struct CookieCustody {
    store: FjallStore,
    persona: PersonaId,
}

impl CookieCustody {
    pub fn open(data_root: &Path) -> Result<Self, String> {
        let dir = cookie_dir(data_root);
        std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        let mut custody = Self {
            store: FjallStore::open(&dir).map_err(|error| error.to_string())?,
            persona: PersonaId::default_persona(),
        };
        custody.load();
        Ok(custody)
    }

    fn load(&mut self) {
        fetch::load_cookies(&mut self.store as &mut dyn Store, self.persona);
    }

    pub fn flush(&mut self) {
        fetch::persist_cookies(&mut self.store as &mut dyn Store, self.persona);
    }
}

#[cfg(test)]
mod tests {
    use netfetcher::{CookieStore as _, SameSiteContext};

    use super::*;

    #[test]
    fn a_cookie_set_in_one_run_is_there_in_the_next() {
        let root = tempfile::tempdir().unwrap();
        let url = url::Url::parse("https://custody.test.invalid/").unwrap();

        {
            let mut first = CookieCustody::open(root.path()).unwrap();
            fetch::session_jar().set_cookie(&url, "kept=yes; Path=/");
            fetch::mark_cookies_dirty();
            first.flush();
        }

        fetch::session_jar().set_cookie(&url, "kept=gone; Path=/; Max-Age=0");
        assert!(
            fetch::session_jar()
                .cookies_for(&url, SameSiteContext::same_site())
                .is_empty(),
            "the jar must have forgotten the cookie before the reload"
        );

        let _second = CookieCustody::open(root.path()).unwrap();
        let cookies = fetch::session_jar().cookies_for(&url, SameSiteContext::same_site());
        assert_eq!(cookies, vec!["kept=yes".to_owned()]);
    }
}
