//! The `[user.malt]` table of a MATLAB project's `matlab.toml`: read like a `.malt.toml`,
//! which is merged over it.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// By default: W NASGU, I NOPRT (line 2), I AGROW and I ST2NM (line 4).
const SOURCE: &str = "\
function out = a(data)
total = 0
for k = 1:length(data)
    out(k) = str2num(data{k});
end
end
";

/// What MATLAB writes in the file, ahead of malt's table.
const PROJECT: &str = r#"
[project]
name = "Demo"

[folders]
path = ["src"]
test = ["tests"]

[project.shortcuts."Open docs"]
file = "docs/index.md"

[user.acme]
team = "control"
"#;

/// A MATLAB Code Analyzer configuration that turns NOPRT off.
const JSON: &str = r#"
{
  "schemaVersion": "1.1.0",
  "checks": {
    "NOPRT": { "enabled": false }
  }
}
"#;

struct Project(tempfile::TempDir);

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let project = Project(tempfile::tempdir().expect("temp dir"));
        project.write("a.m", SOURCE);
        for (name, content) in files {
            project.write(name, content);
        }
        project
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, name: &str, content: &str) {
        let path = self.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn malt(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_malt"))
            .current_dir(self.path())
            .args(args)
            .output()
            .expect("failed to run malt")
    }

    /// The findings of a run without any message on stderr, as `W NASGU`.
    fn findings(&self, args: &[&str]) -> Vec<String> {
        let out = self.malt(args);
        assert_eq!(text(&out.stderr), "");
        findings(&out)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn findings(out: &Output) -> Vec<String> {
    text(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace().skip(1);
            let severity = words.next()?.strip_prefix('[')?.strip_suffix(']')?;
            let id = words.next()?.trim_end_matches(':');
            Some(format!("{severity} {id}"))
        })
        .collect()
}

fn matlab_toml(user_malt: &str) -> String {
    format!("{PROJECT}{user_malt}")
}

#[test]
fn the_user_table_alone_configures_malt() {
    let toml = matlab_toml(
        r#"
[user.malt.lint.rules]
NASGU = "error"
NOPRT = "off"
"#,
    );
    let project = Project::new(&[("matlab.toml", &toml)]);
    assert_eq!(
        project.findings(&["--strict-config", "a.m"]),
        ["E NASGU", "I AGROW", "I ST2NM"]
    );
}

#[test]
fn a_project_file_without_the_table_changes_nothing() {
    let project = Project::new(&[
        ("matlab.toml", PROJECT),
        ("resources/codeAnalyzerConfiguration.json", JSON),
    ]);
    // The MATLAB configuration is still found.
    assert_eq!(
        project.findings(&["a.m"]),
        ["W NASGU", "I AGROW", "I ST2NM"]
    );
}

#[test]
fn the_malt_toml_is_merged_over_the_table() {
    let toml = matlab_toml(
        r#"
[user.malt.lint]
inline_suppression = false

[user.malt.lint.rules]
NASGU = "error"
NOPRT = "off"
"#,
    );
    let project = Project::new(&[
        ("matlab.toml", &toml),
        (
            ".malt.toml",
            r#"
[lint.rules]
NASGU = "info"
AGROW = "off"
"#,
        ),
        ("b.m", "x = 1 %#ok<NOPTS>\n"),
    ]);
    assert_eq!(project.findings(&["a.m"]), ["I NASGU", "I ST2NM"]);
    // Not reset by the default of the `.malt.toml`.
    assert_eq!(project.findings(&["b.m"]), ["I NOPTS"]);
}

#[test]
fn lists_are_replaced_and_extend_exclude_adds() {
    let toml = matlab_toml(
        r#"
[user.malt.lint]
exclude = ["one/"]
"#,
    );
    let project = Project::new(&[
        ("matlab.toml", &toml),
        ("one/b.m", SOURCE),
        ("two/c.m", SOURCE),
    ]);
    let linted = || {
        let out = project.malt(&["-v"]);
        let stderr = text(&out.stderr).replace('\\', "/");
        ["a.m", "one/b.m", "two/c.m"].map(|file| stderr.contains(file))
    };
    assert_eq!(linted(), [true, false, true]);
    project.write(
        ".malt.toml",
        r#"
[lint]
exclude = ["two/"]
"#,
    );
    assert_eq!(linted(), [true, true, false]);
    project.write(
        ".malt.toml",
        r#"
[lint]
extend_exclude = ["two/"]
"#,
    );
    assert_eq!(linted(), [true, false, false]);
}

#[test]
fn the_json_configuration_is_used_when_the_table_names_it() {
    let json = ("resources/codeAnalyzerConfiguration.json", JSON);
    let toml = matlab_toml(
        r#"
[user.malt.lint.rules]
AGROW = "off"
"#,
    );
    let project = Project::new(&[("matlab.toml", &toml), json]);
    let out = project.malt(&["-v", "a.m"]);
    assert_eq!(findings(&out), ["W NASGU", "I NOPRT", "I ST2NM"]);
    let stderr = text(&out.stderr);
    assert!(stderr.contains("configuration: matlab.toml"), "{stderr}");
    assert!(
        stderr.contains("not using resources/codeAnalyzerConfiguration.json: a matlab.toml"),
        "{stderr}"
    );

    let toml = matlab_toml(
        r#"
[user.malt.lint]
matlab_config = "resources/codeAnalyzerConfiguration.json"

[user.malt.lint.rules]
AGROW = "off"
"#,
    );
    project.write("matlab.toml", &toml);
    assert_eq!(project.findings(&["a.m"]), ["W NASGU", "I ST2NM"]);
}

#[test]
fn an_explicit_config_is_used_alone() {
    let toml = matlab_toml(
        r#"
[user.malt.lint.rules]
NASGU = "off"
"#,
    );
    let project = Project::new(&[
        ("matlab.toml", &toml),
        (
            ".malt.toml",
            r#"
[lint.rules]
NOPRT = "off"
"#,
        ),
        (
            "other.toml",
            r#"
[lint.rules]
AGROW = "off"
"#,
        ),
        ("sub/matlab.toml", PROJECT),
    ]);
    assert_eq!(
        project.findings(&["--config", "other.toml", "a.m"]),
        ["W NASGU", "I NOPRT", "I ST2NM"]
    );
    assert_eq!(
        project.findings(&["--config", "matlab.toml", "a.m"]),
        ["I NOPRT", "I AGROW", "I ST2NM"]
    );
    let out = project.malt(&["--config", "sub/matlab.toml", "a.m"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("no [user.malt] table in sub/matlab.toml"));
}

#[test]
fn the_index_table_is_read_from_the_file_that_config_names() {
    let toml = matlab_toml(
        r#"
[user.malt.index]
paths = 7
"#,
    );
    let project = Project::new(&[("sub/matlab.toml", &toml)]);
    let out = project.malt(&["--config", "sub/matlab.toml", "a.m"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("[user.malt.index]"));
}

#[test]
fn the_preset_option_still_wins() {
    let toml = matlab_toml(
        r#"
[user.malt.lint]
preset = "recommended"
"#,
    );
    let project = Project::new(&[("matlab.toml", &toml)]);
    assert_eq!(project.findings(&["a.m"]), ["W NASGU"]);
    let mathworks = project.findings(&["--preset", "mathworks", "a.m"]);
    assert_eq!(mathworks, ["W NASGU", "I NOPRT", "I AGROW", "I ST2NM"]);
}

#[test]
fn problems_name_the_file_they_are_in() {
    let toml = matlab_toml(
        r#"
[user.malt.lint.rules]
NOSMI = "off"
"#,
    );
    let project = Project::new(&[("matlab.toml", &toml), (".malt.toml", "[lint]\n")]);
    let stderr = text(&project.malt(&["a.m"]).stderr);
    assert!(
        stderr.starts_with("warning: matlab.toml: unknown rule ID 'NOSMI'"),
        "{stderr}"
    );
    let strict = project.malt(&["--strict-config", "a.m"]);
    assert_eq!(strict.status.code(), Some(2));
    assert!(text(&strict.stderr).contains("1 problem(s) in matlab.toml"));

    for table in [
        r#"
[user]
malt = 1
"#,
        r#"
[user.malt.lint]
preset = "nope"
"#,
    ] {
        project.write("matlab.toml", table);
        let out = project.malt(&["a.m"]);
        assert_eq!(out.status.code(), Some(2), "{table}");
        assert!(text(&out.stderr).contains("matlab.toml"), "{table}");
    }
}

#[test]
fn a_project_file_that_is_not_toml_is_a_warning() {
    let project = Project::new(&[
        ("matlab.toml", "[project\n"),
        (
            ".malt.toml",
            r#"
[lint.rules]
NASGU = "off"
"#,
        ),
    ]);
    let out = project.malt(&["a.m"]);
    assert_eq!(findings(&out), ["I NOPRT", "I AGROW", "I ST2NM"]);
    let stderr = text(&out.stderr);
    assert!(
        stderr.starts_with("warning: matlab.toml: not valid TOML"),
        "{stderr}"
    );
    assert_eq!(
        project.malt(&["--strict-config", "a.m"]).status.code(),
        Some(2)
    );
}

#[test]
fn the_results_file_names_both_files() {
    let toml = matlab_toml(
        r#"
[user.malt.lint]
preset = "recommended"
"#,
    );
    let project = Project::new(&[("matlab.toml", &toml)]);
    let config = || {
        project.malt(&["--output-json", "out.json", "a.m"]);
        let json = fs::read_to_string(project.path().join("out.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        value["config"].clone()
    };
    let alone = config();
    assert_eq!(alone["matlab_project"], "matlab.toml");
    assert!(alone["config_file"].is_null());
    assert_eq!(alone["preset"], "recommended");
    project.write(".malt.toml", "");
    let both = config();
    assert_eq!(both["matlab_project"], "matlab.toml");
    assert_eq!(both["config_file"], ".malt.toml");
}
