#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustMark {
    NotEncrypted,
    PinnedCertificate,
    Local,
}

const MARKS: &[(TrustMark, &[&str])] = &[
    (
        TrustMark::NotEncrypted,
        &[
            "http", "ws", "ftp", "gopher", "finger", "spartan", "nex", "guppy",
        ],
    ),
    (TrustMark::PinnedCertificate, &["gemini", "titan"]),
    (TrustMark::Local, &["mere", "file", "about", "data"]),
];

impl TrustMark {
    pub fn for_address(address: &str) -> Option<Self> {
        let scheme = address.split_once(':')?.0;
        MARKS
            .iter()
            .find(|(_, schemes)| {
                schemes
                    .iter()
                    .any(|known| scheme.eq_ignore_ascii_case(known))
            })
            .map(|(mark, _)| *mark)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NotEncrypted => "Not encrypted",
            Self::PinnedCertificate => "Pinned certificate",
            Self::Local => "Local",
        }
    }

    pub fn warns(self) -> bool {
        self == Self::NotEncrypted
    }
}

#[cfg(test)]
mod tests {
    use super::TrustMark;

    #[test]
    fn the_scheme_decides_the_mark_and_https_carries_none() {
        for (address, mark) in [
            ("http://example.test/", Some(TrustMark::NotEncrypted)),
            ("HTTP://example.test/", Some(TrustMark::NotEncrypted)),
            ("gopher://example.test/1/", Some(TrustMark::NotEncrypted)),
            ("https://example.test/", None),
            ("gemini://capsule.test/", Some(TrustMark::PinnedCertificate)),
            ("mere://settings", Some(TrustMark::Local)),
            ("file:///c/notes.txt", Some(TrustMark::Local)),
            ("about:blank", Some(TrustMark::Local)),
            ("scroll://example.test/", None),
            ("localhost:8080", None),
            ("no scheme here", None),
        ] {
            assert_eq!(TrustMark::for_address(address), mark, "{address}");
        }
        assert!(TrustMark::NotEncrypted.warns());
        assert!(!TrustMark::Local.warns());
    }
}
