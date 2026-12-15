# AIF for Rust

Conventions and tooling that give AI coding agents **one canonical form, contracts, explicit effects and structured feedback** in plain Rust. It is the Rust version of the Python AI-First Framework.

An agent works in a loop: change code, run `aif check --json`, read the structured errors (`stage`, `rule`, `file`, `line`, `cause`, `suggestion`, `counterexample`), fix, repeat.

## What `aif check` verifies

| Stage | Tool | Catches |
|---|---|---|
| `agents` | built-in | agent instruction files out of sync with `.aif/protocol.md` |
| `intents` | built-in | missing or malformed `.aif/intents/*.md` |
| `format` | rustfmt | formatting drift |
| `types` | `cargo check` | invented names and type errors |
| `lint` | built-in and clippy | I/O in pure code, missing contracts, undeclared effects, layering |
| `style` | clippy | warnings |
| `fuzz` | proptest | contracts violated by generated inputs, with a counterexample |
| `tests` | `cargo test` | failing tests |

Each stage runs only if the previous one passed.

```rust
#[aif::contract(
    requires = amount > 0 && source.balance >= amount,
    ensures = |r| r.source.balance + r.target.balance == source.balance + target.balance,
    effects(),
)]
pub fn transfer(source: Account, target: Account, amount: i64) -> Transfer
```

## Quick start

Requires Rust with clippy and rustfmt, and git. The crates are not published: install from a clone.

```bash
git clone <this repository> aif-rust
cargo install --path aif-rust/crates/aif-cli   # puts `aif` in PATH

aif init my-app          # or: --profile web-api, --profile cli
cd my-app
aif check                # expected: ok
git add -A && git commit -m "chore: bootstrap

Intent: bootstrap"
```

Generated projects depend on the `aif` crate by its path in that clone, so keep the clone where it is. More in [docs/getting-started.md](docs/getting-started.md).

## Documentation

- [Getting started](docs/getting-started.md)
- [CLI](docs/cli.md)
- [Configuration](docs/configuration.md)
- [Rules](docs/lint-rules.md)
- [Decisions and known limits](docs/decisions.md) (in Portuguese)

## Honest limits

AIF raises the cost of mistakes; it does not prove correctness. Contracts are sampled, not proved, and the source analysis skips what it cannot see (glob imports, re-exports, macro bodies). It has not been measured with a real agent.

## License

[The Unlicense](LICENSE).
