# Mozilla ICU collator compatibility candidate

Source: published `mozjs_icu_collator` 153.8.0 crate,
archive SHA-256 `be53f9fc168e9d48106bd0d04b0b1bc0262c17f692219ac1b6d88001ee60c596`.
Published provenance is servo/mozjs commit
`a60148537b7e5726722918e1a2769578dd0e84b4`.

Only normalized `Cargo.toml` production requirements for `icu_locale` and
`icu_properties` change from `~2.1.1` to `^2.1.1`. Published Rust, data, license,
README, original manifest, and VCS bytes remain unchanged. `LICENSE` retains
Unicode-3.0 terms. Cache-owned markers and Cargo.lock are omitted.

The widened range permits the current registry ICU family; it does not prove
compatibility of private provider/data schemas. Consumer metadata, compilation,
and Intl behavior must qualify the candidate. Root owns its path patch.

The 2026-10-07 compatibility run predates this upstream source.
