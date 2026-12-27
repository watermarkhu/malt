//! A `[lint.rules]` key can be the ID of one check inside an engine: its severity or
//! `"off"` applies to that check's findings only, and wins over the engine and the category.

use std::path::Path;
use std::process::Command;

/// By default: W NASGU, I NOPRT (line 2), I AGROW and I ST2NM (line 4).
const SOURCE: &str = "function out = a(data)\ntotal = 0\nfor k = 1:length(data)\n    out(k) = str2num(data{k});\nend\nend\n";

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_malt"))
        .current_dir(dir)
        .args(args)
        .arg("a.m")
        .output()
        .expect("failed to run malt");
    assert!(
        out.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The findings of `source` under `config`, as `E NASGU`, in output order.
fn findings(source: &str, config: &str) -> Vec<String> {
    let dir = tempfile::tempdir().expect("failed to create temp dir");
    std::fs::write(dir.path().join("a.m"), source).expect("failed to write a.m");
    std::fs::write(dir.path().join(".malt.toml"), config).expect("failed to write config");
    parse(&run(dir.path(), &["--strict-config"]))
}

fn parse(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace().skip(1);
            let severity = words.next()?.strip_prefix('[')?.strip_suffix(']')?;
            Some(format!(
                "{severity} {}",
                words.next()?.trim_end_matches(':')
            ))
        })
        .collect()
}

#[test]
fn defaults() {
    assert_eq!(
        findings(SOURCE, ""),
        ["W NASGU", "I NOPRT", "I AGROW", "I ST2NM"]
    );
}

#[test]
fn a_severity_applies_to_the_named_check_only() {
    let config = "[lint.rules]\nNASGU = \"info\"\nNOPRT = \"error\"\nAGROW = \"warn\"\n";
    assert_eq!(
        findings(SOURCE, config),
        ["I NASGU", "E NOPRT", "W AGROW", "I ST2NM"]
    );
}

#[test]
fn the_table_form_works_too() {
    assert_eq!(
        findings(SOURCE, "[lint.rules.AGROW]\nseverity = \"error\"\n"),
        ["W NASGU", "I NOPRT", "E AGROW", "I ST2NM"]
    );
}

#[test]
fn off_drops_the_named_check_only() {
    let config = "[lint.rules]\nNASGU = \"off\"\nNOPRT = \"off\"\nAGROW = \"off\"\n";
    assert_eq!(findings(SOURCE, config), ["I ST2NM"]);
}

#[test]
fn the_check_wins_over_its_engine() {
    let config = "[lint.rules]\nPERFORMANCE_ENGINE = \"error\"\nAGROW = \"warn\"\n";
    assert_eq!(
        findings(SOURCE, config),
        ["W NASGU", "I NOPRT", "W AGROW", "E ST2NM"]
    );
}

#[test]
fn the_check_wins_over_its_category() {
    let config = "[lint.categories]\nperformance = \"error\"\n[lint.rules]\nAGROW = \"warn\"\n";
    assert_eq!(
        findings(SOURCE, config),
        ["W NASGU", "I NOPRT", "W AGROW", "E ST2NM"]
    );
}

#[test]
fn a_severity_does_not_turn_on_a_category_that_is_off() {
    let config = "[lint.categories]\nperformance = \"off\"\n[lint.rules]\nAGROW = \"error\"\n";
    assert_eq!(findings(SOURCE, config), ["W NASGU", "I NOPRT"]);
}

#[test]
fn the_unused_directive_check_has_settings_too() {
    let source = "function r = a(x)\nr = x; %#ok<NASGU>\nend\n";
    assert_eq!(findings(source, ""), ["I MSNU"]);
    assert_eq!(
        findings(source, "[lint.rules]\nMSNU = \"error\"\n"),
        ["E MSNU"]
    );
    assert!(findings(source, "[lint.rules]\nMSNU = \"off\"\n").is_empty());
}

#[test]
fn over_a_matlab_file_its_severity_stays_and_either_file_turns_a_check_off() {
    let dir = tempfile::tempdir().expect("failed to create temp dir");
    let write = |name: &str, text: &str| {
        std::fs::write(dir.path().join(name), text).expect("failed to write file")
    };
    write("a.m", SOURCE);
    write(
        "m.json",
        r#"{"checks":{"NASGU":{"severity":"error"},"NOPRT":{"enabled":false},"AGROW":{"enabled":true}}}"#,
    );
    write(
        ".malt.toml",
        "[lint]\nmatlab_config = \"m.json\"\n[lint.rules]\nNASGU = \"info\"\nNOPRT = \"error\"\nAGROW = \"off\"\nST2NM = \"warn\"\n",
    );
    assert_eq!(parse(&run(dir.path(), &[])), ["E NASGU", "W ST2NM"]);
}
