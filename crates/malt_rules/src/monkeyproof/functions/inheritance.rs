//! What a classdef file declares itself, and what its superclasses declare on the path,
//! for FCNS-23 and FCNS-25.
//!
//! The file's own members are read from its syntax tree. The superclasses are read from
//! the path index through [`ProjectIndex::class`]: a superclass that is not on the path
//! gives nothing, so a finding needs a member the index actually found in a known class.

use std::ops::Range;

use malt_core::{ClassFacts, MemberFacts, ProjectIndex};
use tree_sitter::Node;

use super::common::{child_of_kind, function_name, name_range, text};

/// A property or method the classdef file declares.
pub(crate) struct Own<'a> {
    pub name: &'a str,
    pub range: Range<usize>,
    pub access: String,
    pub is_abstract: bool,
}

/// The first classdef of the file.
pub(crate) fn class_of(root: Node) -> Option<Node> {
    let mut cursor = root.walk();
    let found = root
        .named_children(&mut cursor)
        .find(|c| c.kind() == "class_definition");
    found
}

/// The superclasses of a classdef, as written.
pub(crate) fn superclass_names<'a>(class: Node, source: &'a str) -> Vec<&'a str> {
    let Some(list) = child_of_kind(class, "superclasses") else {
        return Vec::new();
    };
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|c| c.kind() == "property_name")
        .map(|c| text(c, source))
        .collect()
}

/// The `(key, value)` pairs of an `attributes` node. A key without a value is `true`.
fn pairs(attributes: Node, source: &str) -> Vec<(String, String)> {
    let mut cursor = attributes.walk();
    attributes
        .named_children(&mut cursor)
        .filter(|a| a.kind() == "attribute")
        .filter_map(|attribute| {
            let mut inner = attribute.walk();
            let parts: Vec<Node> = attribute.named_children(&mut inner).collect();
            let key = text(*parts.first()?, source).to_string();
            let value = parts
                .get(1)
                .map_or("true".to_string(), |v| text(*v, source).to_string());
            Some((key, value))
        })
        .collect()
}

/// The access value as the index spells it: a list or one class (`{?A}`, `?A`) is
/// `restricted`, and anything that is not a known level is `private`.
fn access(value: &str) -> String {
    match value {
        "public" | "protected" | "private" | "immutable" => value.to_string(),
        v if v.starts_with('{') || v.starts_with('?') => "restricted".to_string(),
        _ => "private".to_string(),
    }
}

/// The access `key` of the attributes: `key` (`GetAccess`, `SetAccess`), else `Access`,
/// else `public`.
fn access_of(attributes: &[(String, String)], key: &str) -> String {
    let find = |k: &str| {
        attributes
            .iter()
            .find(|(name, _)| name == k)
            .map(|(_, value)| access(value))
    };
    find(key)
        .or_else(|| find("Access"))
        .unwrap_or_else(|| "public".to_string())
}

fn is_true(attributes: &[(String, String)], key: &str) -> bool {
    attributes
        .iter()
        .any(|(name, value)| name == key && value != "false")
}

/// The properties the classdef declares itself, with the attributes of their block.
pub(crate) fn own_properties<'a>(class: Node, source: &'a str) -> Vec<Own<'a>> {
    let mut out = Vec::new();
    let mut cursor = class.walk();
    for block in class
        .children(&mut cursor)
        .filter(|c| c.kind() == "properties")
    {
        let attributes = child_of_kind(block, "attributes")
            .map(|a| pairs(a, source))
            .unwrap_or_default();
        let mut inner = block.walk();
        for property in block
            .children(&mut inner)
            .filter(|c| c.kind() == "property")
        {
            let Some(name) = property.child_by_field_name("name") else {
                continue;
            };
            out.push(Own {
                name: text(name, source),
                range: name.byte_range(),
                access: access_of(&attributes, "Access"),
                is_abstract: is_true(&attributes, "Abstract"),
            });
        }
    }
    out
}

/// The methods the classdef declares itself, constructor included, with the attributes
/// of their block.
pub(crate) fn own_methods<'a>(class: Node, source: &'a str) -> Vec<Own<'a>> {
    let mut out = Vec::new();
    let mut cursor = class.walk();
    for block in class
        .children(&mut cursor)
        .filter(|c| c.kind() == "methods")
    {
        let attributes = child_of_kind(block, "attributes")
            .map(|a| pairs(a, source))
            .unwrap_or_default();
        let mut inner = block.walk();
        for method in block
            .named_children(&mut inner)
            .filter(|c| matches!(c.kind(), "function_definition" | "function_signature"))
        {
            let name = function_name(method, source);
            out.push(Own {
                name,
                range: name_range(method),
                access: access_of(&attributes, "Access"),
                is_abstract: is_true(&attributes, "Abstract"),
            });
        }
    }
    out
}

/// A superclass and then its own superclasses, in method resolution order. A class
/// of the chain that is not on the path (`resolved` is false) has no members, so a member
/// is only ever found in a class the index read.
pub(crate) fn chain<'p>(base: &'p ClassFacts) -> impl Iterator<Item = &'p ClassFacts> + 'p {
    std::iter::once(base).chain(base.ancestors.iter())
}

/// The first property of the chain named `name`.
pub(crate) fn inherited_property<'p>(
    base: &'p ClassFacts,
    name: &str,
) -> Option<(&'p ClassFacts, &'p MemberFacts)> {
    chain(base).find_map(|class| {
        class
            .properties
            .iter()
            .find(|m| m.name == name)
            .map(|m| (class, m))
    })
}

/// The first method of the chain named `name`.
pub(crate) fn inherited_method<'p>(
    base: &'p ClassFacts,
    name: &str,
) -> Option<(&'p ClassFacts, &'p MemberFacts)> {
    chain(base).find_map(|class| {
        class
            .methods
            .iter()
            .find(|m| m.name == name)
            .map(|m| (class, m))
    })
}

/// The facts of each superclass of the file's class that is on the path, in order.
pub(crate) fn project_bases(
    project: &dyn ProjectIndex,
    file: &std::path::Path,
    names: &[&str],
) -> Vec<ClassFacts> {
    names
        .iter()
        .filter_map(|name| project_class(project, name, file))
        .collect()
}

/// The facts of one class on the path, for the monkeyproof checks.
pub(crate) fn project_class(
    project: &dyn ProjectIndex,
    name: &str,
    file: &std::path::Path,
) -> Option<ClassFacts> {
    project.class(name, file).filter(|facts| facts.resolved)
}

/// Whether a member of `facts`, named `name`, is the constructor of a class in the chain.
pub(crate) fn is_constructor_name(base: &ClassFacts, name: &str) -> bool {
    chain(base).any(|class| class.name == name)
}
