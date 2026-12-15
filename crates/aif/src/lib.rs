//! Runtime used by projects that follow AIF.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

pub use aif_macros::contract;

/// Contracts are checked unless `AIF_CONTRACTS=off`.
pub fn enabled() -> bool {
    std::env::var_os("AIF_CONTRACTS").is_none_or(|value| value != "off")
}

/// Reports a violation as a panic carrying machine-readable JSON.
#[track_caller]
pub fn violation(kind: &str, function: &str, counterexample: BTreeMap<&str, String>) -> ! {
    let payload = serde_json::json!({
        "kind": kind,
        "function": function,
        "counterexample": counterexample,
    });
    panic!("AIF_CONTRACT {payload}");
}
