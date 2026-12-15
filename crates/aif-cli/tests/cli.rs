use std::process::{Command, Output};

fn aif(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aif"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run aif")
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("JSON on stdout")
}

#[test]
fn shows_the_configuration_of_the_example() {
    let output = aif(&["config", "--root", "../../examples/transfer"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(json(&output)["capabilities"]["DbWrite"][0], "db.write");
}

#[test]
fn reports_a_missing_configuration_as_json() {
    let output = aif(&["config", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let report = json(&output);
    assert_eq!(report["ok"], false);
    assert_eq!(report["errors"][0]["rule"], "CFG001");
    assert_eq!(report["errors"][0]["stage"], "config");
}

#[test]
fn rejects_unknown_commands() {
    assert_eq!(aif(&["nope"]).status.code(), Some(2));
    assert_eq!(aif(&["config", "--root"]).status.code(), Some(2));
}
