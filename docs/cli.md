# CLI

```
aif <command> [--json] [--root PATH]
```

`--root` defaults to the current directory. Exit code 0 means success, 1 failure and 2 a usage error.

| Command | Action |
|---|---|
| `aif init [DIR]` | New project that passes `aif check`. `--profile web-api` or `cli`, `--no-git`, `--aif-path DIR`. Never overwrites a file |
| `aif check` | Run every stage. `--changed` limits `format`, `lint` and `style` to files that differ from `HEAD`; `--background` returns at once |
| `aif status` | Result of the last check: exit 0 passed, 3 running, 1 otherwise |
| `aif stats` | Summary of `.aif/history.jsonl`: runs, attempts before ok, rules that fire most, time per stage |
| `aif fix` | Apply rustfmt and clippy's safe fixes, then report what remains |
| `aif fuzz` | Contract fuzzing only. `--report` ignores the cache and lists what was tested and skipped |
| `aif index` | Write `.aif/index.json` |
| `aif intent new ID TITLE` | Create an intent. Also `aif intent list` and `aif intent commit-msg FILE` |
| `aif agents` | Regenerate `AGENTS.md`, `CLAUDE.md` and `.cursor/rules/aif.mdc` from `.aif/protocol.md` |
| `aif hooks` | Install the `pre-commit` and `commit-msg` hooks |
| `aif patch FILE SYMBOL` | Replace one function, type or `Type.method` with the source read from stdin or `--from PATH`. `--dry-run` shows the diff; `--keep` keeps a change that fails the checks |
| `aif upgrade` | Report which files AIF owns are out of date; `--apply` updates them. Your protocol sections and `aif.toml` values are kept |
| `aif docs` | Check that `docs/` agrees with the code (for the AIF repository) |
| `aif config` | Show the effective configuration |

## Output

`check`, `fix`, `fuzz`, `docs` and `intent commit-msg` print text, or with `--json`:

```json
{"ok": false, "errors": [{"stage": "lint", "rule": "AIF002", "file": "crates/domain/src/lib.rs", "line": 4,
  "cause": "public function `f` has no contract", "suggestion": "add #[aif::contract(...)]"}]}
```

Test and fuzz failures add `test` and, for contracts, `kind`, `function` and `counterexample`. The other commands always print JSON.
