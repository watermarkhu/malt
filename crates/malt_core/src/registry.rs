use std::collections::{HashMap, HashSet};

use crate::config::{CheckSetting, Config};
use crate::diagnostic::{Diagnostic, Severity};
use crate::rule::Rule;

// ---------------------------------------------------------------------------
// RuleRegistry
// ---------------------------------------------------------------------------

/// A registry that holds all active lint rules and provides O(1) lookup
/// of which rules are interested in a given tree-sitter node type.
///
/// Built once at startup from the list of rules provided by `malt_rules`.
/// The registry owns the rules, indexes them by their declared
/// `target_node_types()`, and stores resolved effective severity per rule
/// (config override if present, else rule's default).
pub struct RuleRegistry {
    /// All registered rules, owned.
    rules: Vec<Box<dyn Rule>>,
    /// Severity override per rule from the config (index-aligned with `rules`):
    /// per-rule > per-category, `None` when the user configured nothing.
    overrides: Vec<Option<Severity>>,
    /// Default severity per rule (index-aligned with `rules`).
    defaults: Vec<Severity>,
    /// Maps tree-sitter node type string → indices into `rules`.
    /// Multiple rules may subscribe to the same node type.
    node_type_index: HashMap<&'static str, Vec<usize>>,
    /// Indices of rules that implement file-level checking.
    file_check_indices: Vec<usize>,
    /// Per-check settings, keyed by check ID (see [`CheckSetting`]): those of the MATLAB
    /// configuration file, and the `[lint.rules]` entries. They win over `overrides`.
    check_settings: HashMap<String, CheckSetting>,
}

impl RuleRegistry {
    /// Build a new registry from a list of rules and the resolved config.
    ///
    /// Constructs the internal index mapping each declared node type to the
    /// rules that subscribe to it. Resolves effective severity per rule:
    /// config override (per-rule or per-category) takes precedence over rule default.
    pub fn new(rules: Vec<Box<dyn Rule>>, config: &Config) -> Self {
        let mut node_type_index: HashMap<&'static str, Vec<usize>> = HashMap::new();
        let mut overrides = Vec::with_capacity(rules.len());
        let mut defaults = Vec::with_capacity(rules.len());
        let mut file_check_indices = Vec::new();

        for (idx, rule) in rules.iter().enumerate() {
            // Config override: per-rule > per-category. Without one, a diagnostic
            // keeps the severity its check assigned (an engine bundles many checks
            // with different severities, so one engine-wide default cannot apply).
            overrides.push(config.effective_severity(rule.id(), rule.category()));
            defaults.push(rule.severity());

            for &node_type in rule.target_node_types() {
                node_type_index.entry(node_type).or_default().push(idx);
            }

            if rule.has_file_check() {
                file_check_indices.push(idx);
            }
        }

        // A `[lint.rules]` entry may name a check instead of an engine. The settings of
        // the MATLAB file keep their severity; a check that either file turns off is off.
        let mut check_settings = config.check_settings.clone();
        for (id, rule) in &config.rules {
            if rule.enabled && rule.severity.is_none() {
                continue;
            }
            let setting = check_settings.entry(id.clone()).or_default();
            setting.severity = setting.severity.or(rule.severity);
            if !rule.enabled {
                setting.enabled = Some(false);
            }
        }

        Self {
            rules,
            overrides,
            defaults,
            node_type_index,
            file_check_indices,
            check_settings,
        }
    }

    /// Apply the per-check settings to the findings of one file: drop the findings
    /// of a check that is turned off, and give the others their configured severity.
    /// A no-op without per-check settings.
    pub fn apply_check_settings(&self, diagnostics: &mut Vec<Diagnostic>) {
        if self.check_settings.is_empty() {
            return;
        }
        diagnostics.retain_mut(|diag| match self.check_settings.get(diag.rule_id) {
            Some(setting) => {
                if let Some(severity) = setting.severity {
                    diag.severity = severity;
                }
                setting.enabled != Some(false)
            }
            None => true,
        });
    }

    /// Get indices of rules interested in the given node type.
    ///
    /// Returns an empty slice if no rules subscribe to this node type,
    /// enabling a fast skip during traversal.
    #[inline]
    pub fn rules_for_node_type(&self, node_type: &str) -> &[usize] {
        self.node_type_index
            .get(node_type)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Get indices of rules that implement file-level checking.
    #[inline]
    pub fn file_check_rules(&self) -> &[usize] {
        &self.file_check_indices
    }

    /// Get a rule by its index.
    #[inline]
    pub fn get_rule(&self, index: usize) -> &dyn Rule {
        &*self.rules[index]
    }

    /// Get the severity the user configured for a rule (per-rule or
    /// per-category), if any. The linter stamps it onto the rule's diagnostics;
    /// without an override each diagnostic keeps the severity of its own check.
    #[inline]
    pub fn severity_override(&self, index: usize) -> Option<Severity> {
        self.overrides[index]
    }

    /// Get the effective severity for a rule by its index: the config override
    /// if present, else the rule's default severity.
    #[inline]
    pub fn effective_severity(&self, index: usize) -> Severity {
        self.overrides[index].unwrap_or(self.defaults[index])
    }

    /// Iterate over all registered rules.
    pub fn all_rules(&self) -> &[Box<dyn Rule>] {
        &self.rules
    }

    /// The check IDs of every registered rule (see [`Rule::active_check_ids`]).
    pub fn active_check_ids(&self) -> HashSet<&'static str> {
        self.rules
            .iter()
            .flat_map(|rule| rule.active_check_ids())
            .collect()
    }

    /// Iterate over all rules with their indices (for severity lookup).
    pub fn rules_with_indices(&self) -> impl Iterator<Item = (usize, &Box<dyn Rule>)> {
        self.rules.iter().enumerate()
    }

    /// Number of registered rules.
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Whether the registry contains no rules.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}
