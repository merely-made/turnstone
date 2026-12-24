# CubeCL Metal without its forced SQLite

Source: published `cubecl-metal` 0.12.0-pre.4 crate, archive SHA-256
`07b5e086b1025050bcad493176d61d9243c8fa9fa68bb2667909e2afce72d569`.
Published provenance is CubeCL commit
`7a2b1c1e044c5b3529902ad5c4f4820e33419627`, path `crates/cubecl-metal`.

One line of the normalized `Cargo.toml` changes: `default-features` on
`cubecl-cpp` goes from `true` to `false`. The `metal` feature is still named
there, and `cubecl-metal`'s own `std` feature still passes `std` on.

`cubecl-cpp`'s defaults turn on `cubecl-runtime`'s, whose `persistence` brings
in `rusqlite` 0.41. Servo 0.9 needs `rusqlite` 0.38, and Cargo allows one
`links = "sqlite3"` crate in a graph, so without this change a fresh resolve
of Turnstone fails. Cargo counts the crate while resolving on every platform;
only macOS builds it.

Rust, tests, licences, README, original manifest and VCS bytes are unchanged.
Cache markers and `Cargo.lock` are omitted. The root manifest owns the patch.

Refresh this copy with each CubeCL release. Remove it when `cubecl-metal`
stops turning on `cubecl-cpp`'s defaults, or when Servo and CubeCL take the
same `rusqlite`.
