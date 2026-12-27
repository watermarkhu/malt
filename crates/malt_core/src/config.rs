//! Configuration system for malt.
//!
//! Supports `.malt.toml` config files with the following schema:
//!
//! ```toml
//! [lint]
//! include = ["*.m"]                     # which files a folder run picks up
//! exclude = ["vendor/**", "test/fixtures/**"]
//! extend_exclude = ["generated/"]       # added to `exclude`
//! respect_gitignore = true
//! force_exclude = false
//!
//! [lint.rules]
//! M001 = "warn"           # shorthand: set severity
//! M002 = "off"            # disable a rule
//!                         # (a key is an engine ID or the ID of one check)
//!
//! [lint.rules.M003]       # full table: severity + rule-specific params
//! severity = "error"
//! some_param = true
//! ```
//!
//! The same tables may be written under `[user.malt]` in a MATLAB project file
//! (`matlab.toml`), see [`matlab_project_section`]; `.malt.toml` is merged over them
//! with [`merge_tables`].
//!
//! Rules access their typed parameters via [`Config::rule_params`], which
//! deserializes the rule's TOML table section into a `#[derive(Deserialize)]`
//! struct.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::diagnostic::Severity;
use crate::limits::LimitsConfig;
use crate::preset::{self, PresetDef};
use crate::rule::Category;

// ---------------------------------------------------------------------------
// Config errors
// ---------------------------------------------------------------------------

/// Errors that can occur during config parsing.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("invalid severity value '{0}' (expected: error, warn, info, off)")]
    InvalidSeverity(String),

    #[error("unknown preset '{0}' (expected one of: {1})")]
    UnknownPreset(String, String),

    #[error("invalid resource limit: {0}")]
    InvalidLimit(String),

    #[error("[user.malt] must be a table")]
    ProjectSection,
}

// ---------------------------------------------------------------------------
// Raw TOML file representation (what serde deserializes directly)
// ---------------------------------------------------------------------------

/// The files a folder run picks up when `[lint] include` is not set: MATLAB code files.
pub const DEFAULT_INCLUDE: &[&str] = &["*.m"];

/// The folders a folder run skips when `[lint] exclude` is not set: version control
/// metadata, dependencies, a virtual environment and the Simulink cache.
pub const DEFAULT_EXCLUDE: &[&str] = &[
    ".git/",
    ".hg/",
    ".svn/",
    "node_modules/",
    ".venv/",
    "slprj/",
];

/// The definition file of a MATLAB project, in its root folder. MATLAB leaves its
/// `[user.<name>]` tables to the user, and malt reads `[user.malt]`. See
/// <https://www.mathworks.com/help/matlab/matlab_prog/toml-format-for-matlab-projects.html>.
pub const MATLAB_PROJECT_FILE: &str = "matlab.toml";

/// The `[user.malt]` table of a `matlab.toml`, which has the layout of a `.malt.toml`.
/// `None` when the file has no such table. [`ConfigError::Parse`] means that the file
/// itself is not valid TOML.
pub fn matlab_project_section(content: &str) -> Result<Option<toml::Table>, ConfigError> {
    let mut file: toml::Table = toml::from_str(content)?;
    let Some(toml::Value::Table(mut user)) = file.remove("user") else {
        return Ok(None);
    };
    match user.remove("malt") {
        None => Ok(None),
        Some(toml::Value::Table(section)) => Ok(Some(section)),
        Some(_) => Err(ConfigError::ProjectSection),
    }
}

/// Merge the configuration `over` onto `base`: tables key by key at every depth, and any
/// other value, a list included, is replaced. Do this before [`Config::from_table`]: a
/// resolved [`Config`] no longer tells a default from a value that was set.
///
/// A `[lint.rules]` entry may be a severity or a table. When the two sides differ, the
/// severity counts as `{ severity = "..." }`, so that the parameters of the table stay.
pub fn merge_tables(mut base: toml::Table, mut over: toml::Table) -> toml::Table {
    expand_rule_severities(&mut base, &over);
    expand_rule_severities(&mut over, &base);
    deep_merge(&mut base, over);
    base
}

fn deep_merge(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(below)), toml::Value::Table(above)) => {
                deep_merge(below, above);
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Write the severities in `table`'s `[lint.rules]` as tables, for the rules that `other`
/// configures with a table.
fn expand_rule_severities(table: &mut toml::Table, other: &toml::Table) {
    let Some(others) = other
        .get("lint")
        .and_then(|lint| lint.get("rules"))
        .and_then(toml::Value::as_table)
    else {
        return;
    };
    let Some(rules) = table
        .get_mut("lint")
        .and_then(|lint| lint.get_mut("rules"))
        .and_then(toml::Value::as_table_mut)
    else {
        return;
    };
    for (id, entry) in rules.iter_mut() {
        if entry.is_str() && others.get(id).is_some_and(toml::Value::is_table) {
            let severity = entry.clone();
            *entry =
                toml::Value::Table(toml::Table::from_iter([("severity".to_string(), severity)]));
        }
    }
}

/// The raw `.malt.toml` file structure.
#[derive(Debug, Deserialize, Default)]
pub struct ConfigFile {
    #[serde(default)]
    pub lint: LintSection,
}

/// The `[lint]` section of the config file.
#[derive(Debug, Deserialize)]
pub struct LintSection {
    /// Patterns of the files a folder run picks up (default: [`DEFAULT_INCLUDE`]).
    #[serde(default)]
    pub include: Option<Vec<String>>,

    /// Patterns of files and folders to skip when linting (default: [`DEFAULT_EXCLUDE`]).
    /// Replaces the default list; see `extend_exclude` to add to it.
    #[serde(default)]
    pub exclude: Option<Vec<String>>,

    /// Patterns added to `exclude`, keeping the default list.
    #[serde(default)]
    pub extend_exclude: Vec<String>,

    /// Whether `.gitignore` files exclude files from a folder run (default `true`).
    #[serde(default = "default_true")]
    pub respect_gitignore: bool,

    /// Whether `exclude` also applies to files named on the command line (default
    /// `false`: a file named on the command line is linted).
    #[serde(default)]
    pub force_exclude: bool,

    /// Whether `%#ok<...>` inline suppression directives are honored.
    /// Defaults to `true` (mirrors MATLAB's inline suppression).
    #[serde(default = "default_true")]
    pub inline_suppression: bool,

    /// Named preset to base the configuration on (e.g. "all", "mathworks",
    /// "recommended"). Defaults to the built-in [`crate::preset::DEFAULT_PRESET`]
    /// when absent.
    #[serde(default)]
    pub preset: Option<String>,

    /// Run the experimental checks too (default `false`): the checks that are
    /// off by default because they are verified against the documentation only.
    /// See `malt_rules::maturity`.
    #[serde(default)]
    pub experimental: bool,

    /// Per-rule configuration. Keys are rule IDs (e.g., "NOSEMI").
    /// Values are either a severity string or a full config table.
    #[serde(default)]
    pub rules: HashMap<String, RuleEntry>,

    /// Per-category configuration. Keys are category slugs (e.g., "performance").
    /// Values are severity strings ("off", "error", "warn", "info").
    #[serde(default)]
    pub categories: HashMap<String, String>,

    /// The MATLAB Code Analyzer configuration file (`codeAnalyzerConfiguration.json`)
    /// that this file layers over. Its path is relative to the working directory.
    #[serde(default)]
    pub matlab_config: Option<String>,

    /// Resource limits (`[lint.limits]`): file size, tree depth, nesting, threads.
    #[serde(default)]
    pub limits: toml::Table,
}

impl Default for LintSection {
    fn default() -> Self {
        Self {
            include: None,
            exclude: None,
            extend_exclude: Vec::new(),
            respect_gitignore: true,
            force_exclude: false,
            inline_suppression: true,
            preset: None,
            experimental: false,
            rules: HashMap::new(),
            categories: HashMap::new(),
            matlab_config: None,
            limits: toml::Table::new(),
        }
    }
}

/// A single rule's config entry — either a severity shorthand or a full table.
///
/// Supports both:
/// - `M001 = "warn"` (shorthand)
/// - `[lint.rules.M001] severity = "error" ...` (full table)
#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum RuleEntry {
    /// Shorthand: just a severity string ("error", "warn", "info", "off").
    Severity(String),
    /// Full config table with optional severity + rule-specific parameters.
    Full(toml::Table),
}

// ---------------------------------------------------------------------------
// Normalized config (what rules and the engine consume)
// ---------------------------------------------------------------------------

/// Resolved per-rule configuration.
#[derive(Debug, Clone)]
pub struct RuleConfig {
    /// Whether the rule is enabled (false if set to "off").
    pub enabled: bool,
    /// Severity override (None = use rule's default).
    pub severity: Option<Severity>,
    /// Rule-specific parameters as a TOML table (deserialized by the rule).
    pub params: toml::Table,
}

impl Default for RuleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            severity: None,
            params: toml::Table::new(),
        }
    }
}

/// A setting for one check ID, from a MATLAB Code Analyzer configuration file or a
/// `[lint.rules]` entry (the registry merges the two).
///
/// The linter drops the findings of a check whose `enabled` is `Some(false)` and
/// gives the others the `severity` when it is set. Unlike [`RuleConfig`], which is
/// keyed by the rule (engine) that emits the check, this is keyed by the check ID.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CheckSetting {
    /// `Some(false)` turns the check off; `None` leaves it as the rule configures it.
    pub enabled: Option<bool>,
    /// Severity override for the check's findings (None = the check's own severity).
    pub severity: Option<Severity>,
}

/// The resolved configuration passed to rule factories and the lint engine.
///
/// Constructed from a [`ConfigFile`] (parsed `.malt.toml`) via [`Config::from_toml`],
/// or created with [`Config::default()`] for unconfigured usage.
#[derive(Debug, Clone)]
pub struct Config {
    /// Patterns of the files a folder run picks up (`[lint] include`).
    pub include: Vec<String>,
    /// Patterns of files and folders to skip (`[lint] exclude`, with `extend_exclude`
    /// already added).
    pub exclude: Vec<String>,
    /// Whether `.gitignore` files exclude files from a folder run.
    pub respect_gitignore: bool,
    /// Whether `exclude` also applies to files named on the command line.
    pub force_exclude: bool,
    /// Per-rule configuration, keyed by rule ID.
    pub rules: HashMap<String, RuleConfig>,
    /// Per-category severity overrides, keyed by [`Category`].
    /// A value of `None` means the category is disabled ("off").
    pub categories: HashMap<Category, Option<Severity>>,
    /// The active configuration preset. With [`Config::experimental`] it is the
    /// preset's experimental variant (see [`PresetDef::with_experimental`]); set
    /// it through [`Config::set_preset`].
    pub preset: &'static PresetDef,
    /// `[lint] experimental`: whether the experimental checks run (see
    /// `malt_rules::maturity`). Already applied to [`Config::preset`].
    pub experimental: bool,
    /// Whether `%#ok<...>` inline suppression directives are honored.
    /// Defaults to `true`, mirroring MATLAB's inline suppression behavior.
    pub inline_suppression: bool,
    /// Per-check settings (enable and severity by check ID), from a MATLAB
    /// Code Analyzer configuration file. Empty unless one was read.
    pub check_settings: HashMap<String, CheckSetting>,
    /// The MATLAB configuration file named by `[lint] matlab_config`, if any.
    pub matlab_config: Option<String>,
    /// The `[lint.limits]` table; a key left out takes the host's default
    /// (see [`LimitsConfig::resolve`]).
    pub limits: LimitsConfig,
}

/// The candidate closest to `name` (ignoring case), when it is close enough to be a
/// typo: at most two edits, or a third of the name's length for longer names. A tie
/// goes to the first candidate.
pub fn suggest<'a>(name: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let name = name.to_ascii_lowercase();
    let limit = (name.len() / 3).max(2);
    candidates
        .into_iter()
        .map(|c| (edit_distance(&name, &c.to_ascii_lowercase()), c))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, c)| c)
}

/// The Levenshtein distance between two ASCII strings.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<u8> = b.bytes().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.bytes().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

impl Default for Config {
    fn default() -> Self {
        Self {
            include: DEFAULT_INCLUDE.iter().map(|s| s.to_string()).collect(),
            exclude: DEFAULT_EXCLUDE.iter().map(|s| s.to_string()).collect(),
            respect_gitignore: true,
            force_exclude: false,
            rules: HashMap::new(),
            categories: HashMap::new(),
            preset: preset::default_preset(),
            experimental: false,
            inline_suppression: true,
            check_settings: HashMap::new(),
            matlab_config: None,
            limits: LimitsConfig::default(),
        }
    }
}

impl Config {
    /// Parse a `.malt.toml` file's content into a resolved [`Config`].
    pub fn from_toml(content: &str) -> Result<Self, ConfigError> {
        let file: ConfigFile = toml::from_str(content)?;
        Self::from_config_file(file)
    }

    /// Resolve a configuration that is already a TOML table: the section of a
    /// `matlab.toml`, or two merged configurations.
    pub fn from_table(table: toml::Table) -> Result<Self, ConfigError> {
        let file: ConfigFile = table.try_into()?;
        Self::from_config_file(file)
    }

    /// Convert a parsed [`ConfigFile`] into a resolved [`Config`].
    fn from_config_file(file: ConfigFile) -> Result<Self, ConfigError> {
        let mut rules = HashMap::new();

        for (rule_id, entry) in file.lint.rules {
            let rule_config = match entry {
                RuleEntry::Severity(ref s) => {
                    let (enabled, severity) = parse_severity_string(s)?;
                    RuleConfig {
                        enabled,
                        severity,
                        params: toml::Table::new(),
                    }
                }
                RuleEntry::Full(table) => {
                    // Extract "severity" key if present, pass the rest as params.
                    let severity = if let Some(val) = table.get("severity") {
                        let s = val
                            .as_str()
                            .ok_or_else(|| ConfigError::InvalidSeverity(val.to_string()))?;
                        let (enabled, sev) = parse_severity_string(s)?;
                        if !enabled {
                            // Rule is disabled — record it and continue to the next rule.
                            // The parameters are kept so that they can still be validated.
                            let params = table
                                .iter()
                                .filter(|(k, _)| k.as_str() != "severity")
                                .map(|(k, v)| (k.clone(), v.clone()))
                                .collect();
                            rules.insert(
                                rule_id,
                                RuleConfig {
                                    enabled: false,
                                    severity: None,
                                    params,
                                },
                            );
                            continue;
                        }
                        sev
                    } else {
                        None
                    };

                    // All keys except "severity" are rule-specific params.
                    let params: toml::Table =
                        table.into_iter().filter(|(k, _)| k != "severity").collect();

                    RuleConfig {
                        enabled: true,
                        severity,
                        params,
                    }
                }
            };

            rules.insert(rule_id, rule_config);
        }

        // Parse category overrides.
        let mut categories = HashMap::new();
        for (cat_name, severity_str) in file.lint.categories {
            let category: Category = cat_name.parse().map_err(|_| {
                ConfigError::InvalidSeverity(format!("unknown category: {cat_name}"))
            })?;
            let (enabled, severity) = parse_severity_string(&severity_str)?;
            if enabled {
                categories.insert(category, severity);
            } else {
                // "off" means the category is disabled — store None.
                categories.insert(category, None);
            }
        }

        // Resolve the preset (defaults to DEFAULT_PRESET when not specified).
        let preset = match &file.lint.preset {
            Some(name) => preset::resolve(name).ok_or_else(|| {
                let names = preset::PRESETS
                    .iter()
                    .map(|p| p.name)
                    .collect::<Vec<_>>()
                    .join(", ");
                ConfigError::UnknownPreset(name.clone(), names)
            })?,
            None => preset::default_preset(),
        };

        Ok(Self {
            include: file
                .lint
                .include
                .unwrap_or_else(|| DEFAULT_INCLUDE.iter().map(|s| s.to_string()).collect()),
            exclude: file
                .lint
                .exclude
                .unwrap_or_else(|| DEFAULT_EXCLUDE.iter().map(|s| s.to_string()).collect())
                .into_iter()
                .chain(file.lint.extend_exclude)
                .collect(),
            respect_gitignore: file.lint.respect_gitignore,
            force_exclude: file.lint.force_exclude,
            rules,
            categories,
            preset: preset.with_experimental(file.lint.experimental),
            experimental: file.lint.experimental,
            inline_suppression: file.lint.inline_suppression,
            check_settings: HashMap::new(),
            matlab_config: file.lint.matlab_config,
            limits: LimitsConfig::from_table(&file.lint.limits)?,
        })
    }

    /// Select `preset`, applying `[lint] experimental` to it. Use this instead
    /// of assigning [`Config::preset`] (a `--preset` override, for instance), so
    /// the flag survives the override.
    pub fn set_preset(&mut self, preset: &'static PresetDef) {
        self.preset = preset.with_experimental(self.experimental);
    }

    /// Load and deserialize rule-specific parameters into a typed struct.
    ///
    /// If the rule has no config entry or the params table is empty, returns
    /// `T::default()`. If deserialization fails, logs a warning to stderr and
    /// returns `T::default()`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// #[derive(Deserialize, Default)]
    /// struct M013Config {
    ///     max_line_length: Option<usize>,
    /// }
    ///
    /// let params: M013Config = config.rule_params("M013");
    /// ```
    pub fn rule_params<T: DeserializeOwned + Default>(&self, rule_id: &str) -> T {
        self.rules
            .get(rule_id)
            .and_then(|rc| {
                if rc.params.is_empty() {
                    return None;
                }
                let value = toml::Value::Table(rc.params.clone());
                match value.try_into::<T>() {
                    Ok(v) => Some(v),
                    Err(e) => {
                        eprintln!(
                            "malt: warning: invalid config for rule {rule_id}: {e}; using defaults"
                        );
                        None
                    }
                }
            })
            .unwrap_or_default()
    }

    /// Check whether a rule is enabled in this config.
    ///
    /// Returns `true` if the rule has no config entry (rules are enabled by default).
    pub fn is_rule_enabled(&self, rule_id: &str) -> bool {
        self.rules.get(rule_id).map(|rc| rc.enabled).unwrap_or(true)
    }

    /// Check whether a rule is enabled, considering both per-rule and per-category config.
    ///
    /// Resolution order:
    /// 1. Per-rule config takes precedence (if rule is explicitly configured).
    /// 2. Per-category config applies if the rule has no explicit config.
    /// 3. The active preset combined with `default_enabled` (the rule's
    ///    built-in default); see [`PresetDef::default_enabled`].
    pub fn is_rule_enabled_for_category(
        &self,
        rule_id: &str,
        category: Category,
        default_enabled: bool,
    ) -> bool {
        // Per-rule override takes precedence.
        if let Some(rc) = self.rules.get(rule_id) {
            return rc.enabled;
        }
        // Check category-level config.
        if let Some(cat_severity) = self.categories.get(&category) {
            // None means category is disabled ("off").
            return cat_severity.is_some();
        }
        // Fall back to the preset applied to the rule's built-in default.
        self.preset.default_enabled(category, default_enabled)
    }

    /// Get the configured severity override for a rule, if any.
    pub fn rule_severity(&self, rule_id: &str) -> Option<Severity> {
        self.rules.get(rule_id).and_then(|rc| rc.severity)
    }

    /// Get the effective severity for a rule, considering category overrides.
    ///
    /// Resolution order:
    /// 1. Per-rule severity override.
    /// 2. Per-category severity override.
    /// 3. None (use rule's default).
    pub fn effective_severity(&self, rule_id: &str, category: Category) -> Option<Severity> {
        // Per-rule override takes precedence.
        if let Some(rc) = self.rules.get(rule_id) {
            if rc.severity.is_some() {
                return rc.severity;
            }
        }
        // Category-level override (flatten Option<Option<Severity>> → Option<Severity>).
        if let Some(cat_severity) = self.categories.get(&category) {
            return *cat_severity;
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Serde default for opt-out flags that default to enabled (`true`).
fn default_true() -> bool {
    true
}

/// Parse a severity string into (enabled, Option<Severity>).
///
/// "off" → (false, None)
/// "error" → (true, Some(Error))
/// "warn" → (true, Some(Warning))
/// "info" → (true, Some(Info))
fn parse_severity_string(s: &str) -> Result<(bool, Option<Severity>), ConfigError> {
    match s.to_lowercase().as_str() {
        "off" | "false" | "disabled" => Ok((false, None)),
        "error" | "err" => Ok((true, Some(Severity::Error))),
        "warn" | "warning" => Ok((true, Some(Severity::Warning))),
        "info" | "note" => Ok((true, Some(Severity::Info))),
        other => Err(ConfigError::InvalidSeverity(other.to_string())),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_config() {
        let config = Config::from_toml("").unwrap();
        assert_eq!(config.exclude, DEFAULT_EXCLUDE);
        assert_eq!(config.include, DEFAULT_INCLUDE);
        assert!(config.respect_gitignore);
        assert!(!config.force_exclude);
        assert!(config.rules.is_empty());
    }

    #[test]
    fn test_severity_shorthand() {
        let toml = r#"
[lint.rules]
M001 = "warn"
M002 = "error"
M003 = "off"
"#;
        let config = Config::from_toml(toml).unwrap();

        let m001 = &config.rules["M001"];
        assert!(m001.enabled);
        assert_eq!(m001.severity, Some(Severity::Warning));

        let m002 = &config.rules["M002"];
        assert!(m002.enabled);
        assert_eq!(m002.severity, Some(Severity::Error));

        let m003 = &config.rules["M003"];
        assert!(!m003.enabled);
    }

    #[test]
    fn test_full_table_config() {
        let toml = r#"
[lint.rules.M001]
severity = "error"
ignore_functions = ["disp", "fprintf"]
"#;
        let config = Config::from_toml(toml).unwrap();

        let m001 = &config.rules["M001"];
        assert!(m001.enabled);
        assert_eq!(m001.severity, Some(Severity::Error));
        assert!(m001.params.contains_key("ignore_functions"));
        assert!(!m001.params.contains_key("severity")); // severity stripped from params
    }

    fn table(content: &str) -> toml::Table {
        toml::from_str(content).unwrap()
    }

    #[test]
    fn matlab_project_section_is_the_user_malt_table() {
        let section = |content| matlab_project_section(content);
        assert!(section("[project]\nname = \"p\"\n").unwrap().is_none());
        assert!(section("[user.other]\nx = 1\n").unwrap().is_none());
        assert_eq!(
            section("[user.malt.lint]\npreset = \"all\"\n").unwrap(),
            Some(table("[lint]\npreset = \"all\"\n"))
        );
        assert!(matches!(
            section("[user]\nmalt = 1\n"),
            Err(ConfigError::ProjectSection)
        ));
        assert!(matches!(section("[user"), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn merge_is_deep_and_replaces_lists() {
        let merged = merge_tables(
            table("[lint]\nexclude = [\"a/\", \"b/\"]\ninline_suppression = false\n[lint.categories]\nnaming = \"warn\"\nperformance = \"off\"\n"),
            table("[lint]\nexclude = [\"c/\"]\n[lint.categories]\nnaming = \"error\"\n"),
        );
        assert_eq!(
            merged,
            table("[lint]\nexclude = [\"c/\"]\ninline_suppression = false\n[lint.categories]\nnaming = \"error\"\nperformance = \"off\"\n")
        );
        // A setting the upper file leaves out is not reset to its default.
        assert!(!Config::from_table(merged).unwrap().inline_suppression);
    }

    #[test]
    fn merging_a_rule_severity_and_a_rule_table_keeps_the_parameters() {
        let full = "[lint.rules.M010]\nseverity = \"info\"\nmax = 3\n";
        let short = "[lint.rules]\nM010 = \"error\"\n";
        for (base, over, severity) in [
            (full, short, Severity::Error),
            (short, full, Severity::Info),
        ] {
            let config = Config::from_table(merge_tables(table(base), table(over))).unwrap();
            let rule = &config.rules["M010"];
            assert_eq!(rule.severity, Some(severity));
            assert_eq!(rule.params["max"].as_integer(), Some(3));
        }
    }

    #[test]
    fn test_rule_params_deserialization() {
        #[derive(Deserialize, Default, Debug, PartialEq)]
        struct TestParams {
            #[serde(default)]
            max_length: usize,
            #[serde(default)]
            enabled_checks: Vec<String>,
        }

        let toml = r#"
[lint.rules.M010]
severity = "warn"
max_length = 120
enabled_checks = ["foo", "bar"]
"#;
        let config = Config::from_toml(toml).unwrap();
        let params: TestParams = config.rule_params("M010");

        assert_eq!(params.max_length, 120);
        assert_eq!(params.enabled_checks, vec!["foo", "bar"]);
    }

    #[test]
    fn test_rule_params_missing_returns_default() {
        #[derive(Deserialize, Default, Debug, PartialEq)]
        struct TestParams {
            #[serde(default)]
            max_length: usize,
        }

        let config = Config::default();
        let params: TestParams = config.rule_params("M999");
        assert_eq!(params.max_length, 0);
    }

    #[test]
    fn test_exclude_patterns() {
        let toml = r#"
[lint]
exclude = ["vendor/**", "test/fixtures/**"]
"#;
        let config = Config::from_toml(toml).unwrap();
        assert_eq!(config.exclude, vec!["vendor/**", "test/fixtures/**"]);
    }

    #[test]
    fn test_exclude_replaces_the_defaults_and_extend_adds() {
        let config = Config::from_toml("[lint]\nexclude = []\n").unwrap();
        assert!(config.exclude.is_empty());
        let config = Config::from_toml("[lint]\nextend_exclude = [\"gen/\"]\n").unwrap();
        assert_eq!(config.exclude.last().map(String::as_str), Some("gen/"));
        assert_eq!(config.exclude.len(), DEFAULT_EXCLUDE.len() + 1);
        let config =
            Config::from_toml("[lint]\nexclude = [\"a/\"]\nextend_exclude = [\"b/\"]\n").unwrap();
        assert_eq!(config.exclude, ["a/", "b/"]);
    }

    #[test]
    fn test_path_settings() {
        let config = Config::from_toml(
            "[lint]\ninclude = [\"*.m\", \"*.mlx\"]\nrespect_gitignore = false\nforce_exclude = true\n",
        )
        .unwrap();
        assert_eq!(config.include, ["*.m", "*.mlx"]);
        assert!(!config.respect_gitignore);
        assert!(config.force_exclude);
    }

    #[test]
    fn test_inline_suppression_defaults_to_true() {
        // Empty config: field absent entirely.
        assert!(Config::default().inline_suppression);
        let config = Config::from_toml("").unwrap();
        assert!(config.inline_suppression);
        // [lint] section present but flag omitted.
        let config = Config::from_toml("[lint]\nexclude = []\n").unwrap();
        assert!(config.inline_suppression);
    }

    #[test]
    fn test_inline_suppression_can_be_disabled() {
        let config = Config::from_toml("[lint]\ninline_suppression = false\n").unwrap();
        assert!(!config.inline_suppression);
    }

    #[test]
    fn test_inline_suppression_explicit_true() {
        let config = Config::from_toml("[lint]\ninline_suppression = true\n").unwrap();
        assert!(config.inline_suppression);
    }

    #[test]
    fn test_invalid_severity() {
        let toml = r#"
[lint.rules]
M001 = "banana"
"#;
        let result = Config::from_toml(toml);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("banana"));
    }

    #[test]
    fn test_full_table_off_does_not_drop_subsequent_rules() {
        // Regression test: a rule with severity = "off" in full-table form
        // must not prevent subsequent rules from being parsed.
        let toml = r#"
[lint.rules.M001]
severity = "off"

[lint.rules.M002]
severity = "error"

[lint.rules]
M003 = "warn"
"#;
        let config = Config::from_toml(toml).unwrap();

        let m001 = &config.rules["M001"];
        assert!(!m001.enabled);

        let m002 = &config.rules["M002"];
        assert!(m002.enabled);
        assert_eq!(m002.severity, Some(Severity::Error));

        let m003 = &config.rules["M003"];
        assert!(m003.enabled);
        assert_eq!(m003.severity, Some(Severity::Warning));
    }
}

#[cfg(test)]
mod preset_config_tests {
    use super::*;

    #[test]
    fn experimental_defaults_to_false_and_changes_nothing() {
        let config = Config::from_toml("").unwrap();
        assert!(!config.experimental);
        assert!(!config.preset.enables_default_off);
    }

    #[test]
    fn experimental_true_keeps_the_preset_and_enables_default_off_rules() {
        let config = Config::from_toml("[lint]\nexperimental = true\n").unwrap();
        assert!(config.experimental);
        assert_eq!(config.preset.name, "mathworks");
        assert!(config.preset.enables_default_off);
        // Categories the preset disables stay disabled.
        assert!(!config.is_rule_enabled_for_category("NAMING_ENGINE", Category::Naming, true));
        // A rule that is off for lack of verification is on.
        assert!(config.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            false
        ));
        // `false` is the default value.
        let off = Config::from_toml("[lint]\nexperimental = false\n").unwrap();
        assert!(!off.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            false
        ));
    }

    #[test]
    fn experimental_must_be_a_boolean() {
        for bad in ["\"yes\"", "1", "[true]"] {
            let err = Config::from_toml(&format!("[lint]\nexperimental = {bad}\n")).unwrap_err();
            assert!(matches!(err, ConfigError::Parse(_)), "{bad}: {err}");
        }
    }

    #[test]
    fn set_preset_keeps_the_experimental_flag() {
        let mut config = Config::from_toml("[lint]\nexperimental = true\n").unwrap();
        config.set_preset(preset::resolve("recommended").unwrap());
        assert_eq!(config.preset.name, "recommended");
        assert!(config.preset.enables_default_off);
        let mut plain = Config::default();
        plain.set_preset(preset::resolve("recommended").unwrap());
        assert!(!plain.preset.enables_default_off);
    }

    #[test]
    fn default_config_uses_mathworks_preset() {
        let config = Config::default();
        assert_eq!(config.preset.name, "mathworks");
    }

    #[test]
    fn empty_toml_uses_mathworks_preset() {
        let config = Config::from_toml("").unwrap();
        assert_eq!(config.preset.name, "mathworks");
    }

    #[test]
    fn explicit_preset_is_resolved() {
        let config = Config::from_toml("[lint]\npreset = \"recommended\"\n").unwrap();
        assert_eq!(config.preset.name, "recommended");
    }

    #[test]
    fn unknown_preset_errors() {
        let err = Config::from_toml("[lint]\npreset = \"bogus\"\n").unwrap_err();
        assert!(err.to_string().contains("bogus"));
        assert!(err.to_string().contains("all"));
        assert!(err.to_string().contains("mathworks"));
    }

    #[test]
    fn default_enabled_false_keeps_rule_off() {
        // A rule whose `enabled_by_default()` returns false stays off unless it
        // is explicitly enabled per-rule or per-category.
        let config = Config::from_toml("").unwrap();
        assert!(!config.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            false,
        ));
        assert!(config.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            true,
        ));
    }

    #[test]
    fn explicit_category_reenables_default_off_rule() {
        // A default-off rule can be re-enabled per category.
        let config = Config::from_toml("[lint.categories]\ncode-generation = \"warn\"\n").unwrap();
        assert!(config.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            false,
        ));
    }

    #[test]
    fn mathworks_preset_disables_naming_by_default() {
        let config = Config::from_toml("").unwrap();
        assert!(!config.is_rule_enabled_for_category("NAMING_ENGINE", Category::Naming, true));
        assert!(!config.is_rule_enabled_for_category(
            "CUSTOM_CHECKS",
            Category::CustomChecks,
            true,
        ));
        assert!(config.is_rule_enabled_for_category("BUGS_ENGINE", Category::Bugs, true));
    }

    #[test]
    fn explicit_category_reenables_preset_disabled() {
        let config = Config::from_toml(
            "[lint]\npreset = \"mathworks\"\n\n[lint.categories]\nnaming = \"warn\"\n",
        )
        .unwrap();
        assert!(config.is_rule_enabled_for_category("NAMING_ENGINE", Category::Naming, true));
    }

    #[test]
    fn all_preset_enables_everything() {
        let config = Config::from_toml("[lint]\npreset = \"all\"\n").unwrap();
        assert!(config.is_rule_enabled_for_category("NAMING_ENGINE", Category::Naming, true));
        assert!(config.is_rule_enabled_for_category(
            "CODEGEN_ENGINE",
            Category::CodeGeneration,
            false,
        ));
    }
}
