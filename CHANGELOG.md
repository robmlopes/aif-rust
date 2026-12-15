# Changelog

Versions below 1.0.0 may change rules, `aif.toml` keys and JSON formats without notice.

## 0.1.0

First version, not yet tagged.

- `#[aif::contract]`: runtime checks and generated `proptest` tests.
- `aif check` and `aif fix`, with `--changed` and `--background`, `aif status` and `aif stats`.
- AIF rules for purity, contracts, effects, layering and size limits.
- Contract fuzzing with CON001-CON005, a per-crate cache and `aif fuzz --report`.
- `aif index`, `intent`, `agents`, `hooks`, `patch`, `init`, `upgrade` and `docs`.

Known limits: contracts on methods are not supported; the `aif` crate is not published.
