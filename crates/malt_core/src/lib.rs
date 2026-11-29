//! `malt_core` — The core engine for the malt MATLAB linter.
//!
//! This crate provides:
//! - [`Diagnostic`], [`Severity`], and [`Fix`] types for representing lint results.
//! - The [`Rule`] trait that all lint rules implement.
//! - [`Category`] enum for grouping rules by MATLAB Code Analyzer categories.
//! - [`NodeContext`] and [`FileContext`] for passing analysis context to rules.
//! - [`RuleRegistry`] for efficient rule indexing by node type.
//! - [`Linter`] for single-pass AST traversal and rule dispatch.
//! - [`Config`] and related types for TOML-based configuration.

pub mod config;
pub mod diagnostic;
pub mod files;
pub mod fix;
pub mod known_ids;
pub mod limits;
pub mod linter;
pub mod matlab_config;
pub mod preset;
pub mod registry;
pub mod report;
pub mod rule;
pub mod suppression;

// Re-export primary types at crate root for ergonomic imports.
pub use config::{Config, ConfigError, RuleConfig};
pub use diagnostic::{Applicability, Diagnostic, Fix, Severity};
pub use fix::{apply_fixes, apply_fixes_with, fix_source, position_of, FixMode, FixOutcome};
pub use limits::{Limits, LimitsConfig};
pub use linter::{
    note_parse, parse_epoch, parses_cleanly, LintError, Linter, DEFAULT_MAX_TREE_DEPTH,
};
pub use preset::{PresetDef, DEFAULT_PRESET, PRESETS};
pub use registry::RuleRegistry;
pub use rule::{
    Category, ClassFacts, FileContext, FunctionFacts, Maturity, MemberFacts, NodeContext,
    ProjectIndex, Rule,
};
