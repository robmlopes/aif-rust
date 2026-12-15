# Getting started

## A new project

```bash
aif init my-app
cd my-app
aif check
```

```
crates/domain/    pure logic; contracts required
crates/ports/     traits for every effect
crates/adapters/  implementations of the ports
aif.toml          configuration
.aif/             protocol, intents, caches and history
```

`--profile web-api` adds `crates/web` (axum) and `--profile cli` adds `crates/cli`. In both, `main.rs` is the composition root: the only file of that crate that may name an adapter.

## A feature

1. `aif intent new money-transfer Transfer money safely`, then edit the file: why, which files, what must hold.
2. Write the contract in `domain`, then a test, then the implementation.
3. Declare each effect as a trait in `ports`, receive it as a parameter and list it in `effects(...)`. Add it to `[aif.capabilities]` in `aif.toml`.
4. Run `aif check`. If only formatting remains, run `aif fix`.
5. Commit with the trailer `Intent: money-transfer`.

A crate with contracts needs `proptest` in `dev-dependencies` (the generated `domain` already has it). Parameters of your own types need `proptest::arbitrary::Arbitrary` or a `strategy(name = ...)` in the contract.

## Troubleshooting

| Symptom | Cause |
|---|---|
| hook says `aif not found` | put `aif` in `PATH` or set `AIF_BIN` |
| `CON003` | no generator for a parameter: derive `Arbitrary` or pass `strategy(...)` |
| `CON004` | `requires` is too narrow for random inputs: pass `strategy(...)` |
| `INT006` | a staged file is not in the intent's `Scope` |
