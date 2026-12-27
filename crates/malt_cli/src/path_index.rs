//! The search path of a run, as the linter's [`ProjectIndex`]: the classes and
//! functions that MATLAB resolves names against, read by `malt-index`.
//!
//! It is off unless the user turns it on (`--index`, or `[index] enabled = true`):
//! MATLAB's Code Analyzer reads one file at a time, so the index only adds findings
//! the Code Analyzer does not make (see `docs/VERIFY.md`, 'Path index, stage 3.4').
//!
//! A file's own folder is searched first, as MATLAB does, so the index is built per
//! folder (`Index::from_config` with the file) and kept for the rest of the run.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::{env, fs};

use anyhow::{Context, Result};
use std::collections::BTreeSet;

use malt_core::{ClassFacts, FunctionFacts, MemberFacts, ProjectIndex};
use malt_index::{ArgumentKind, Detail, Entity, Index, Kind, ParserConfig, PathConfig};

/// The search path of a run: the `[index]` settings, the working directory, and
/// one index per folder of the files linted (each with that folder first).
pub struct PathIndex {
    settings: PathConfig,
    cwd: PathBuf,
    parser: ParserConfig,
    by_folder: Mutex<HashMap<PathBuf, Arc<Index>>>,
}

/// The `[index]` table of the config file `--config` names, or of the working
/// directory's `.malt.toml` and `matlab.toml` when it names none.
pub fn load_settings(explicit: Option<&Path>) -> Result<PathConfig> {
    match explicit {
        // A MATLAB configuration has no `[index]` table: the index is off.
        Some(path)
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json")) =>
        {
            PathConfig::from_toml("").context("failed to read the default [index] settings")
        }
        Some(path) => {
            let content = fs::read_to_string(path)
                .with_context(|| format!("failed to read config: {}", path.display()))?;
            let settings = if crate::is_matlab_project(path) {
                PathConfig::from_matlab_toml(&content)
            } else {
                PathConfig::from_toml(&content)
            };
            settings.with_context(|| format!("failed to parse config: {}", path.display()))
        }
        None => PathConfig::load(Path::new(".")).context("failed to read the [index] settings"),
    }
}

/// The search path for `settings` in the working directory, and the warnings about
/// the configured folders (missing folders, patterns that match nothing).
pub fn open(settings: PathConfig) -> Result<(PathIndex, Vec<String>)> {
    let cwd = env::current_dir().context("cannot read the working directory")?;
    let (_, warnings) = Index::from_config(&settings, &cwd, None, &[], &ParserConfig::default());
    let index = PathIndex {
        settings,
        cwd,
        parser: ParserConfig::default(),
        by_folder: Mutex::new(HashMap::new()),
    };
    Ok((index, warnings))
}

impl PathIndex {
    /// The index that searches the folder of `file` first, built once per folder.
    fn index_for(&self, file: &Path) -> Option<Arc<Index>> {
        let file = normal_absolute(file)?;
        let folder = file.parent()?.to_path_buf();
        let mut by_folder = self.by_folder.lock().ok()?;
        let index = by_folder.entry(folder).or_insert_with(|| {
            let (index, _) =
                Index::from_config(&self.settings, &self.cwd, Some(&file), &[], &self.parser);
            Arc::new(index)
        });
        Some(Arc::clone(index))
    }
}

impl ProjectIndex for PathIndex {
    /// `handle` is a handle class. Any other class is looked up from the file's
    /// folder, then the path. It is a handle class when `handle` is among its bases
    /// (also through a project base). It is a value class when every base in its
    /// hierarchy is a project class, and none is `handle`. Anything else (a name
    /// that is not on the path, or a base that is not) is unknown.
    fn is_handle_class(&self, name: &str, from: &Path) -> Option<bool> {
        if name == "handle" {
            return Some(true);
        }
        let index = self.index_for(from)?;
        let folder = normal_absolute(from)?.parent()?.to_path_buf();
        let class = index.get_from(name, &folder).ok()??;
        if class.kind != Kind::Class {
            return None;
        }
        let mut handle = false;
        for ancestor in index.mro(&class).ok()?.iter().skip(1) {
            match &ancestor.entity {
                None if ancestor.name == "handle" => handle = true,
                None => return None,
                Some(entity) if entity.kind != Kind::Class => return None,
                Some(_) => {}
            }
        }
        Some(handle)
    }

    /// The facts of a classdef on the path: its own members and, in method resolution
    /// order, its superclasses. A superclass that is not a classdef on the path keeps
    /// its name and is `resolved: false`.
    fn class(&self, name: &str, from: &Path) -> Option<ClassFacts> {
        let index = self.index_for(from)?;
        let folder = normal_absolute(from)?.parent()?.to_path_buf();
        let entity = index.get_from(name, &folder).ok()??;
        if entity.kind != Kind::Class {
            return None;
        }
        let mut facts = class_facts(&entity.name, &entity, true);
        facts.ancestors = index
            .mro(&entity)
            .ok()?
            .iter()
            .skip(1)
            .map(|ancestor| match &ancestor.entity {
                Some(base) => class_facts(&ancestor.name, base, true),
                None => ClassFacts {
                    name: ancestor.name.clone(),
                    is_abstract: false,
                    resolved: false,
                    properties: Vec::new(),
                    methods: Vec::new(),
                    ancestors: Vec::new(),
                },
            })
            .collect();
        Some(facts)
    }

    /// The inputs a call of the function `name` on the path may pass. `None` for a
    /// name that is not a function file on the path, and for a function whose inputs
    /// the index cannot count (`varargin`, name-value arguments, `Repeating`).
    fn function(&self, name: &str, from: &Path) -> Option<FunctionFacts> {
        let index = self.index_for(from)?;
        let folder = normal_absolute(from)?.parent()?.to_path_buf();
        let entity = index.get_from(name, &folder).ok()??;
        if entity.kind != Kind::Function {
            return None;
        }
        // A dotted name is a package function only when its file is in a `+package` folder:
        // the index leaves out the object of an instance method, so a count for
        // `Class.method` would be one short.
        if name.contains('.') && !in_package_folder(&entity) {
            return None;
        }
        if shadowed_by_binary(&entity) {
            return None;
        }
        let detail = entity.function()?;
        let repeating = entity
            .path
            .as_ref()
            .and_then(|path| fs::read_to_string(path).ok())
            .is_none_or(|source| source.contains("Repeating"));
        let countable = !repeating
            && detail
                .arguments
                .iter()
                .all(|a| !matches!(a.kind, ArgumentKind::Varargin | ArgumentKind::KeywordOnly));
        Some(FunctionFacts {
            max_inputs: countable.then_some(detail.arguments.len()),
        })
    }
}

/// Whether a `.p` or MEX file sits next to the `.m` file of `entity`. MATLAB runs those in
/// place of the `.m`, and their inputs are not known.
fn shadowed_by_binary(entity: &Entity) -> bool {
    let Some(path) = entity.path.as_ref() else {
        return false;
    };
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) else {
        return false;
    };
    let stem = stem.to_string_lossy().to_string();
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let file = e.path();
            file.file_stem()
                .is_some_and(|s| s.to_string_lossy() == stem)
                && file.extension().is_some_and(|x| {
                    let x = x.to_string_lossy().to_lowercase();
                    x == "p" || x.starts_with("mex")
                })
        })
    })
}

/// Whether the file of `entity` is directly in a `+package` folder.
fn in_package_folder(entity: &Entity) -> bool {
    entity
        .path
        .as_ref()
        .and_then(|path| path.parent())
        .and_then(|dir| dir.file_name())
        .is_some_and(|name| name.to_string_lossy().starts_with('+'))
}

/// The access of a member: its `key` attribute (`GetAccess`, `SetAccess`), else
/// `Access`, else `public`. The index keeps only the non-public ones.
fn access_of(attributes: &BTreeSet<String>, key: &str) -> String {
    let find = |prefix: &str| {
        attributes
            .iter()
            .find_map(|a| a.strip_prefix(prefix))
            .map(str::to_string)
    };
    find(&format!("{key}="))
        .or_else(|| find("Access="))
        .unwrap_or_else(|| "public".to_string())
}

/// The facts of one classdef entity, with its own members only.
fn class_facts(name: &str, entity: &Entity, resolved: bool) -> ClassFacts {
    let mut properties = Vec::new();
    let mut methods = Vec::new();
    for member in entity.members.values() {
        let is_abstract = member.attributes.contains("Abstract");
        match &member.detail {
            Detail::Property(_) => properties.push(MemberFacts {
                name: member.name.clone(),
                access: access_of(&member.attributes, "Access"),
                get_access: access_of(&member.attributes, "GetAccess"),
                set_access: access_of(&member.attributes, "SetAccess"),
                is_abstract,
            }),
            Detail::Function(detail) if !detail.is_getter && !detail.is_setter => {
                methods.push(MemberFacts {
                    name: member.name.clone(),
                    access: access_of(&member.attributes, "Access"),
                    get_access: String::new(),
                    set_access: String::new(),
                    is_abstract,
                });
            }
            _ => {}
        }
    }
    let abstract_method = methods.iter().any(|m| m.is_abstract);
    ClassFacts {
        name: name.to_string(),
        is_abstract: entity.attributes.contains("Abstract") || abstract_method,
        resolved,
        properties,
        methods,
        ancestors: Vec::new(),
    }
}

/// The absolute form of `path`, with `.` and `..` resolved lexically (symbolic links
/// are kept, as MATLAB keeps them). Folders are stored in the index in this form.
fn normal_absolute(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in std::path::absolute(path).ok()?.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project in a temporary folder with the given `(name, source)` files.
    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, source) in files {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, source).unwrap();
        }
        dir
    }

    /// The index of `dir` as the working directory `dir` with no `[index]` settings.
    fn index_in(dir: &Path) -> PathIndex {
        let settings = PathConfig::default();
        let cwd = fs::canonicalize(dir).unwrap();
        PathIndex {
            settings,
            cwd,
            parser: ParserConfig::default(),
            by_folder: Mutex::new(HashMap::new()),
        }
    }

    const VALUE_BASE: &str = "classdef base_v\nend\n";
    const HANDLE_BASE: &str = "classdef base_h < handle\nend\n";

    #[test]
    fn handle_is_a_handle_class_without_any_file() {
        let dir = project(&[]);
        let index = index_in(dir.path());
        assert_eq!(
            index.is_handle_class("handle", &dir.path().join("a.m")),
            Some(true)
        );
    }

    #[test]
    fn value_base_in_the_file_folder_is_not_handle() {
        let dir = project(&[
            ("base_v.m", VALUE_BASE),
            ("sub.m", "classdef sub < base_v\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("sub.m");
        assert_eq!(index.is_handle_class("base_v", &from), Some(false));
    }

    #[test]
    fn handle_base_is_handle() {
        let dir = project(&[("base_h.m", HANDLE_BASE)]);
        let index = index_in(dir.path());
        let from = dir.path().join("sub.m");
        assert_eq!(index.is_handle_class("base_h", &from), Some(true));
    }

    #[test]
    fn handle_through_a_project_base_is_handle() {
        // sub_h < base_h < handle: the handle is reached through two project classes.
        let dir = project(&[
            ("base_h.m", HANDLE_BASE),
            ("sub_h.m", "classdef sub_h < base_h\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(index.is_handle_class("sub_h", &from), Some(true));
    }

    #[test]
    fn value_class_with_a_value_chain_is_not_handle() {
        // sub_v < base_v, base_v has no superclass: the whole chain is value classes.
        let dir = project(&[
            ("base_v.m", VALUE_BASE),
            ("sub_v.m", "classdef sub_v < base_v\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(index.is_handle_class("sub_v", &from), Some(false));
    }

    #[test]
    fn a_name_not_on_the_path_is_unknown() {
        let dir = project(&[]);
        let index = index_in(dir.path());
        let from = dir.path().join("sub.m");
        assert_eq!(index.is_handle_class("no_such_base", &from), None);
        // A MathWorks class such as matlab.mixin.SetGet is not on the path either.
        assert_eq!(index.is_handle_class("matlab.mixin.SetGet", &from), None);
    }

    #[test]
    fn a_value_class_with_an_unknown_base_is_unknown() {
        // base_v < no_such_base: the chain is not fully known, so it is not known to be a value class.
        let dir = project(&[
            ("base_v.m", "classdef base_v < no_such_base\nend\n"),
            ("sub.m", "classdef sub < base_v\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(index.is_handle_class("base_v", &from), None);
        assert_eq!(index.is_handle_class("sub", &from), None);
    }

    #[test]
    fn a_base_on_the_path_but_not_in_the_file_folder_resolves() {
        // The file lives outside the search path: its base is found in its own folder.
        let dir = project(&[
            ("src/base_v.m", VALUE_BASE),
            ("lib/user.m", "function y = user()\ny = 1;\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("src/sub.m");
        assert_eq!(index.is_handle_class("base_v", &from), Some(false));
    }

    #[test]
    fn a_base_on_the_search_path_resolves_from_another_folder() {
        // lib is on the search path (configured), the file is in src.
        let dir = project(&[
            ("lib/base_v.m", VALUE_BASE),
            ("src/sub.m", "classdef sub < base_v\nend\n"),
        ]);
        let cwd = fs::canonicalize(dir.path()).unwrap();
        let settings = PathConfig {
            paths: vec!["lib".to_string()],
            ..PathConfig::default()
        };
        let index = PathIndex {
            settings,
            cwd,
            parser: ParserConfig::default(),
            by_folder: Mutex::new(HashMap::new()),
        };
        let from = dir.path().join("src/sub.m");
        assert_eq!(index.is_handle_class("base_v", &from), Some(false));
    }

    #[test]
    fn a_function_is_not_a_class() {
        let dir = project(&[("helper.m", "function y = helper(x)\ny = x;\nend\n")]);
        let index = index_in(dir.path());
        let from = dir.path().join("sub.m");
        assert_eq!(index.is_handle_class("helper", &from), None);
    }

    #[test]
    fn a_relative_file_path_resolves_like_an_absolute_one() {
        let dir = project(&[
            ("base_v.m", VALUE_BASE),
            ("sub.m", "classdef sub < base_v\nend\n"),
        ]);
        let index = index_in(dir.path());
        let absolute = dir.path().join("sub.m");
        // A file given relative to the working directory (the temporary folder).
        let relative = absolute
            .strip_prefix(dir.path())
            .map(Path::to_path_buf)
            .unwrap();
        let cwd = env::current_dir().unwrap();
        env::set_current_dir(dir.path()).unwrap();
        let answer = index.is_handle_class("base_v", &relative);
        env::set_current_dir(cwd).unwrap();
        assert_eq!(answer, Some(false));
    }

    #[test]
    fn normal_absolute_resolves_dot_dot() {
        // Absolute on every platform: `/a` is rooted but has no drive on Windows.
        let expected = std::path::absolute(Path::new("/a/c/d.m")).unwrap();
        let path = Path::new("/a/b/../c/./d.m");
        assert_eq!(normal_absolute(path), Some(expected));
    }

    #[test]
    fn load_settings_reads_the_index_table_of_the_named_config() {
        let dir = project(&[(
            "cfg.toml",
            "[lint]\npreset = \"all\"\n\n[index]\nenabled = true\npaths = [\"lib/**\"]\n",
        )]);
        let settings = load_settings(Some(&dir.path().join("cfg.toml"))).unwrap();
        assert!(settings.enabled);
        assert_eq!(settings.paths, vec!["lib/**".to_string()]);
    }

    #[test]
    fn load_settings_rejects_an_unknown_key_in_the_index_table() {
        let dir = project(&[("cfg.toml", "[index]\nenable = true\n")]);
        let err = load_settings(Some(&dir.path().join("cfg.toml"))).unwrap_err();
        assert!(format!("{err:#}").contains("enable"), "{err:#}");
    }
}

#[cfg(test)]
mod facts_tests {
    use super::*;

    /// A project in a temporary folder with the given `(name, source)` files.
    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, source) in files {
            fs::write(dir.path().join(name), source).unwrap();
        }
        dir
    }

    fn index_in(dir: &Path) -> PathIndex {
        PathIndex {
            settings: PathConfig::default(),
            cwd: fs::canonicalize(dir).unwrap(),
            parser: ParserConfig::default(),
            by_folder: Mutex::new(HashMap::new()),
        }
    }

    const BASE: &str = "classdef base_p\nproperties\nname1 = 1;\nend\nproperties (Access = private)\nsecret = 2;\nend\nmethods (Access = protected)\nfunction r = go(obj)\nr = 1;\nend\nend\nend\n";

    #[test]
    fn a_class_reports_its_properties_and_method_access() {
        let dir = project(&[
            ("base_p.m", BASE),
            ("sub_p.m", "classdef sub_p < base_p\nend\n"),
        ]);
        let index = index_in(dir.path());
        let facts = index.class("base_p", &dir.path().join("user.m")).unwrap();
        assert!(facts.resolved);
        let name1 = facts.properties.iter().find(|p| p.name == "name1").unwrap();
        assert_eq!(
            (name1.get_access.as_str(), name1.set_access.as_str()),
            ("public", "public")
        );
        let secret = facts
            .properties
            .iter()
            .find(|p| p.name == "secret")
            .unwrap();
        assert_eq!(
            (secret.get_access.as_str(), secret.set_access.as_str()),
            ("private", "private")
        );
        let go = facts.methods.iter().find(|m| m.name == "go").unwrap();
        assert_eq!(go.access, "protected");
    }

    #[test]
    fn ancestors_are_listed_in_order_and_unknown_ones_are_unresolved() {
        let dir = project(&[
            ("base_p.m", BASE),
            ("sub_p.m", "classdef sub_p < base_p & handle\nend\n"),
        ]);
        let index = index_in(dir.path());
        let facts = index.class("sub_p", &dir.path().join("user.m")).unwrap();
        let names: Vec<(&str, bool)> = facts
            .ancestors
            .iter()
            .map(|a| (a.name.as_str(), a.resolved))
            .collect();
        assert_eq!(names, vec![("base_p", true), ("handle", false)]);
    }

    #[test]
    fn package_functions_are_counted_and_class_methods_are_not() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("+pk")).unwrap();
        fs::write(
            dir.path().join("+pk/f_pk.m"),
            "function y = f_pk(a, b)\ny = a;\nend\n",
        )
        .unwrap();
        fs::create_dir(dir.path().join("@fc")).unwrap();
        fs::write(dir.path().join("@fc/fc.m"), "classdef fc\nend\n").unwrap();
        fs::write(
            dir.path().join("@fc/meth.m"),
            "function r = meth(obj, a)\nr = a;\nend\n",
        )
        .unwrap();
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(
            index.function("pk.f_pk", &from).unwrap().max_inputs,
            Some(2)
        );
        assert_eq!(index.function("fc.meth", &from), None);
    }

    #[test]
    fn a_p_or_mex_file_next_to_the_function_hides_its_inputs() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("sh_f.m"),
            "function y = sh_f(a)\ny = a;\nend\n",
        )
        .unwrap();
        fs::write(dir.path().join("sh_f.mexa64"), "").unwrap();
        fs::write(
            dir.path().join("pl_f.m"),
            "function y = pl_f(a)\ny = a;\nend\n",
        )
        .unwrap();
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(index.function("sh_f", &from), None);
        assert_eq!(index.function("pl_f", &from).unwrap().max_inputs, Some(1));
    }

    #[test]
    fn local_functions_after_a_classdef_are_not_methods() {
        let dir = project(&[(
            "loc_c.m",
            "classdef loc_c\nmethods\nfunction r = real_m(obj)\nr = helper_l(1);\nend\nend\nend\n\nfunction y = helper_l(x)\ny = x;\nend\n",
        )]);
        let index = index_in(dir.path());
        let facts = index.class("loc_c", &dir.path().join("user.m")).unwrap();
        let methods: Vec<&str> = facts.methods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(methods, vec!["real_m"]);
    }

    #[test]
    fn abstract_classes_are_known() {
        let dir = project(&[
            ("shape_a.m", "classdef (Abstract) shape_a\nend\n"),
            (
                "solid_a.m",
                "classdef solid_a\nmethods (Abstract)\nvolume(obj)\nend\nend\n",
            ),
            ("plain_a.m", "classdef plain_a\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert!(index.class("shape_a", &from).unwrap().is_abstract);
        assert!(index.class("solid_a", &from).unwrap().is_abstract);
        assert!(!index.class("plain_a", &from).unwrap().is_abstract);
    }

    #[test]
    fn a_function_reports_how_many_inputs_a_call_may_pass() {
        let dir = project(&[
            ("helper_f.m", "function y = helper_f(a, b)\ny = a + b;\nend\n"),
            ("vari_f.m", "function y = vari_f(a, varargin)\ny = a;\nend\n"),
            ("named_f.m", "function y = named_f(a)\narguments\n    a\n    opts.Scale (1,1) double = 1\nend\ny = a;\nend\n"),
            ("solid_a.m", "classdef solid_a\nend\n"),
        ]);
        let index = index_in(dir.path());
        let from = dir.path().join("user.m");
        assert_eq!(
            index.function("helper_f", &from).unwrap().max_inputs,
            Some(2)
        );
        assert_eq!(index.function("vari_f", &from).unwrap().max_inputs, None);
        assert_eq!(index.function("named_f", &from).unwrap().max_inputs, None);
        assert_eq!(index.function("solid_a", &from), None);
        assert_eq!(index.function("no_such_fn", &from), None);
    }
}
