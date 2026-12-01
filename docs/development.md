# Development

Moved from `README.md` on 2026-11-30. The text is unchanged apart from link paths.

## Sibling checkouts

For sibling development, copy `.cargo/config.toml.example` to
`.cargo/config.local.toml` and adjust the paths. Existing users run
`python scripts/cargo_mode.py setup` once: current locks are preserved and ignored
automatic configs become opt-in local configs. Run
`python scripts/cargo_mode.py local check --workspace` for sibling resolution;
it requires Cargo 1.97+ and uses `.cargo/local/Cargo.lock`. Bare Cargo and editor
metadata use the portable graph; configure editor checks to use the launcher
when working across repositories. Local config and locks are never committed.

## Gates

Owned Rust source, tests and examples have a **600 physical line ceiling**,
including comments and blank lines. `python3 scripts/check_source_size.py`
checks tracked and newly created files. `python3 scripts/check_default_links.py`
checks the application and target's normal dependency tree; `--features` and
`--expect` provide enabled controls. CI runs both gates. These composition and
startup checks do not measure interactive frame rate on an older GPU.

## Demand admission

The generic demand-admission gate lives in Armillary's `demand` module and
uses its existing actor harness. Turnstone supplies command classification,
identity and feature policy. Resource initializers use the standard library's
`LazyLock`; audio uses `OnceLock` so first use reads the current retained
settings. There is no Turnstone copy of the actor gate or lazy initializer.
