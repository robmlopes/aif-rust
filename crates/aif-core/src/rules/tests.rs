use super::*;
use crate::rules::source::Source;

fn config() -> Config {
    Config::parse("[aif]\n[aif.capabilities]\nDbWrite = [\"db.write\"]\n").expect("valid")
}

fn findings(layer: Layer, code: &str) -> Findings {
    let source = Source::parse("domain/src/lib.rs", layer, code.to_string()).expect("parses");
    let project = Project {
        crates: Vec::new(),
        sources: Vec::new(),
        workspace_dependencies: toml::Table::new(),
    };
    let mut found = Findings::default();
    check_source(&source, &project, &config(), &mut found);
    found
}

fn rules(layer: Layer, code: &str) -> Vec<String> {
    let found = findings(layer, code);
    found
        .errors
        .into_iter()
        .filter_map(|issue| issue.rule)
        .collect()
}

#[test]
fn finds_forbidden_modules_through_aliases() {
    assert_eq!(rules(Layer::Pure, "use std::fs;"), ["AIF001"]);
    let code = "use std as s;\nfn f() { s::process::exit(1) }";
    assert_eq!(rules(Layer::Pure, code), ["AIF001"]);
    assert!(rules(Layer::Adapter, "use std::fs;").is_empty());
}

#[test]
fn requires_contracts_on_public_functions() {
    assert_eq!(rules(Layer::Pure, "pub fn f() {}"), ["AIF002"]);
    assert!(rules(
        Layer::Pure,
        "fn f() {}\n#[cfg(test)]\nmod t { pub fn g() {} }"
    )
    .is_empty());
}

#[test]
fn compares_effects_with_capabilities() {
    let good = "#[aif::contract(effects(\"db.write\"))]\npub fn f(db: &mut dyn DbWrite) {}";
    assert!(rules(Layer::Pure, good).is_empty());
    let hidden = "#[contract(effects())]\npub fn f<D: DbWrite>(db: D) {}";
    assert_eq!(rules(Layer::Pure, hidden), ["AIF009"]);
    let unknown = "#[contract(effects(\"net.send\"))]\npub fn f() {}";
    assert_eq!(rules(Layer::Pure, unknown), ["AIF008", "AIF009"]);
}

#[test]
fn finds_global_state() {
    let code = "static mut A: u8 = 0;\nstatic B: Mutex<u8> = Mutex::new(0);\n\
                thread_local!(static C: u8 = 0);\nstatic OK: u8 = 0;";
    assert_eq!(rules(Layer::Adapter, code), ["AIF007"; 3]);
}

#[test]
fn limits_code_lines_and_warns_near_the_limit() {
    let long = format!("fn f() {{\n{}}}\n", "    g();\n".repeat(39));
    assert_eq!(rules(Layer::Adapter, &long), ["AIF005"]);
    let near = format!("fn f() {{\n{}}}\n", "    g();\n// x\n\n".repeat(36));
    let found = findings(Layer::Adapter, &near);
    assert!(found.errors.is_empty());
    assert_eq!(found.warnings.len(), 1);
}

#[test]
fn keeps_effect_layers_out_of_pure_code() {
    let member = |dir: &str, layer, package: &str, manifest: &str| source::Crate {
        dir: dir.to_string(),
        layer,
        package: package.to_string(),
        manifest: manifest.parse().expect("toml"),
    };
    let manifest = "[dependencies]\naif = \"1\"\ndb = { path = \"..\" }\nrand = \"1\"";
    let project = Project {
        crates: vec![
            member("domain", Layer::Pure, "domain", manifest),
            member("db", Layer::Adapter, "db", ""),
        ],
        sources: Vec::new(),
        workspace_dependencies: toml::Table::new(),
    };
    let mut found = Findings::default();
    deps::check(&project, &config(), &mut found);
    let rules: Vec<_> = found
        .errors
        .iter()
        .filter_map(|i| i.rule.as_deref())
        .collect();
    assert_eq!(rules, ["AIF011", "AIF014"]);
}
