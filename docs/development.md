# Development

## Sibling checkouts

For sibling development, copy `.cargo/config.toml.example` to
`.cargo/config.local.toml` and adjust the paths. Existing users run
`python scripts/cargo_mode.py setup` once: current locks are preserved and ignored
automatic configs become opt-in local configs. Run
`python scripts/cargo_mode.py local check --workspace` for sibling resolution;
it requires Cargo 1.97+ and uses `.cargo/local/Cargo.lock`. Bare Cargo and editor
metadata use the portable graph; configure editor checks to use the launcher
when working across repositories. Local config and locks are never committed.

## Local checks

Owned Rust source, tests and examples have a **600 physical line ceiling**,
including comments and blank lines. `python3 scripts/check_source_size.py`
checks tracked and newly created files. Run `python scripts/check_boundaries.py`
for the size check, its regression tests, the dependency tests and seven Cargo
configurations across Linux and Windows. These checks run locally.

To check authoring on Linux and verify that it links Knot, run
`python scripts/check_default_links.py --target x86_64-unknown-linux-gnu --features authoring --expect knot-editor`.
The check prints an unexpected package path or feature activation when a boundary fails.
Cargo runs offline by default. Pass `--online` to fetch dependencies missing from this checkout.

## Demand admission

The generic demand-admission gate lives in Armillary's `demand` module and
uses its existing actor harness. Turnstone supplies command classification,
identity and feature policy. Resource initializers use the standard library's
`LazyLock`; audio uses `OnceLock` so first use reads the current retained
settings. There is no Turnstone copy of the actor gate or lazy initializer.
