# Rules

Names that do not exist, missing type annotations and wrong members are compile errors in Rust, so the Python rules for them have no equivalent here.

| Rule | Description | Fix |
|---|---|---|
| AIF001 | Pure code names a forbidden module or type | Receive the effect through a port |
| AIF002 | Public function of pure code without a contract | Add `#[aif::contract(...)]` |
| AIF004 | `unwrap`, `expect`, `panic!` or a discarded error in pure code | Return the error |
| AIF005 | File or function over its line limit (a warning from 90%) | Extract part of it |
| AIF007 | Global mutable state | Pass the state as a parameter |
| AIF008 | Declared effect not in `[aif.capabilities]` | Use a known effect |
| AIF009 | Declared effects differ from the capabilities received | Align `effects(...)` with the parameters |
| AIF010 | Forbidden function or macro in pure code | Use an injected port |
| AIF011 | Pure code or ports depend on an effects layer | Invert the dependency |
| AIF014 | Dependency of pure code or ports not in `third_party` | Declare it or move the code |
| AIF016 | Entry layer names an adapter outside a composition root | Depend on a port |
| CON001 | A contract's postcondition failed | Fix the code or the contract |
| CON002 | The function panicked for inputs that satisfy `requires` | Tighten `requires` or handle the input |
| CON003 | Inputs cannot be generated | Derive `Arbitrary` or pass `strategy(...)` |
| CON004 | `requires` rejected almost every input | Relax it or pass `strategy(...)` |
| CON005 | The fuzzer did not run | Read `detail` |
| INT001 | Intent id is not kebab-case | Rename the file |
| INT002 | Missing title or empty `Why`, `Scope` or `Acceptance` | Fill it in |
| INT003 | A path in `Scope` does not exist | Update the intent |
| INT004 | Commit message without `Intent: <id>` | Add the line |
| INT005 | Commit message names an unknown intent | Use an existing one |
| INT006 | Staged file outside the intent's `Scope` | Add it or split the commit |
| AGT001 | Agent file differs from `.aif/protocol.md` | Run `aif agents` |
| CFG001 | Invalid `aif.toml` or project layout | Fix the entry |
| DOC001 | Rule emitted but not documented, or the reverse | Update this page |
| DOC002 | Config option not documented | Add it to [configuration](configuration.md) |
| DOC003 | CLI command not documented | Add it to [the CLI page](cli.md) |
| DOC004 | Broken relative link or anchor | Fix it |

Pure code also forbids `unsafe` (reported as `unsafe_code`). Test code (`#[cfg(test)]`, `#[test]`) is exempt from the AIF rules.
