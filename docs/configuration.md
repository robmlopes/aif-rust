# Configuration

`aif.toml`, table `[aif]`. Every key is optional; unknown keys are errors (CFG001).

| Key | Default | Meaning |
|---|---|---|
| `source_dirs` | domain, ports, adapters under `crates/` | crates that are checked |
| `pure_dirs` | `crates/domain` | no I/O, contracts required |
| `port_dirs` | `crates/ports` | traits for the effects |
| `entry_dirs` | none | web and CLI layers |
| `composition_roots` | none | files of entry layers that may name adapters |
| `max_file_lines` | 200 | limit per file |
| `max_function_lines` | 40 | limit per function |
| `count_code_lines` | true | ignore blank lines and comments |
| `limit_warn_ratio` | 0.9 | warn at this fraction of a limit |
| `forbidden_modules` | `std::fs`, `net`, `process`, `env`, `os` | modules pure code may not name |
| `forbidden_types` | I/O types | type paths banned in pure code |
| `forbidden_methods` | I/O and clock reads | function paths banned in pure code |
| `forbidden_macros` | printing | macro paths banned in pure code |
| `third_party` | none | external crates `domain` and `ports` may depend on |
| `intents` | true | validate `.aif/intents/*.md` |
| `fuzz` | true | property-test contracts |
| `fuzz_examples` | 100 | inputs per contract |
| `history` | true | record every check |
| `docs_check` | false | run `aif docs` as a stage |
| `limits` | none | per layer: `[aif.limits.web]` |
| `capabilities` | none | trait to effects: `[aif.capabilities]` |

```toml
[aif]
max_function_lines = 40

[aif.limits.web]
max_function_lines = 60

[aif.capabilities]
DbWrite = ["db.write"]
```
