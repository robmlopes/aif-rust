1. Read `.aif/index.json` (run `aif index`) and consult it before using any project symbol. Never invent names.
2. Business logic goes in the `domain` crate (pure, no I/O, `#[aif::contract]` on public functions). Effects enter as traits in `ports`; implementations live in `adapters`.
3. Every task has an intent in `.aif/intents/` (`aif intent list` / `aif intent new ID TITLE`). End commit messages with `Intent: <id>`; staged files must be inside that intent's `Scope`.
4. Work order: contract -> test -> implementation.
5. Run `aif check --json` (agent files -> intents -> fmt -> types -> AIF rules -> clippy -> contract fuzzing -> tests) and fix using `errors[].counterexample` and `suggestion`. A `fuzz` error means a contract failed for generated inputs: fix the code or the contract, never the generated input. If only style errors remain, run `aif fix`. `warnings` are not failures: split before they become errors.
6. At most 5 attempts per task; then stop and report what blocked you.
7. Small changes: at most 1-2 modules per task.
8. All code, comments, docs and identifiers are written in English.
9. Edit existing code with `aif patch FILE SYMBOL` (one function, type or `Type.method` at a time) instead of rewriting files.
10. Do not bypass the hooks (`--no-verify`) or edit `.aif/index.json` by hand.
