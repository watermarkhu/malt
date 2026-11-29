//! FCNS-23: a class does not implement a concrete property that a superclass declares.
//!
//! Needs the path index (`FileContext::project`). For each property the file declares
//! concretely, the first declaration of that name in the superclasses on the path is
//! looked up. It is reported unless that declaration is `Abstract`, or both its
//! `GetAccess` and `SetAccess` are `private`, which the standard allows. A superclass
//! that is not on the path gives nothing.

use std::collections::BTreeSet;

use malt_core::{Config, Diagnostic, FileContext};

use super::inheritance::{
    class_of, inherited_property, own_properties, project_bases, superclass_names,
};
use crate::monkeyproof::finding;

const ID: &str = "MP_FCNS_23";

/// Run the check over a file.
pub(crate) fn run(_config: &Config, ctx: &FileContext, out: &mut Vec<Diagnostic>) {
    let Some(project) = ctx.project else { return };
    let root = ctx.tree.root_node();
    let Some(class) = class_of(root) else { return };
    let names = superclass_names(class, ctx.source);
    if names.is_empty() {
        return;
    }
    let bases = project_bases(project, ctx.file_path, &names);
    let mut reported = BTreeSet::new();
    for property in own_properties(class, ctx.source) {
        if property.is_abstract || reported.contains(property.name) {
            continue;
        }
        for base in &bases {
            let Some((owner, inherited)) = inherited_property(base, property.name) else {
                continue;
            };
            if inherited.is_abstract
                || (inherited.get_access == "private" && inherited.set_access == "private")
            {
                break;
            }
            reported.insert(property.name);
            out.push(finding(
                ctx.source,
                ID,
                property.range.clone(),
                format!(
                    "Property {} is inherited from {} and must not be implemented again. Assign its value in the constructor instead.",
                    property.name, owner.name
                ),
            ));
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::test_util::{check_with_project, FactsProject};
    use malt_core::{ClassFacts, Diagnostic, MemberFacts};

    fn run_with_project(_id: &str, source: &str, classes: Vec<ClassFacts>) -> Vec<Diagnostic> {
        let project = FactsProject {
            classes,
            functions: Vec::new(),
        };
        check_with_project(super::run, source, &project)
    }

    fn prop(name: &str, get: &str, set: &str, is_abstract: bool) -> MemberFacts {
        MemberFacts {
            name: name.to_string(),
            access: "public".to_string(),
            get_access: get.to_string(),
            set_access: set.to_string(),
            is_abstract,
        }
    }

    fn base(name: &str, properties: Vec<MemberFacts>) -> ClassFacts {
        ClassFacts {
            name: name.to_string(),
            is_abstract: false,
            resolved: true,
            properties,
            methods: Vec::new(),
            ancestors: Vec::new(),
        }
    }

    const SUB: &str =
        "classdef Pressure < Measurement\nproperties\nmeasurementDate = 1\nend\nend\n";

    #[test]
    fn a_concrete_inherited_property_is_reported_at_its_name() {
        let project = vec![base(
            "Measurement",
            vec![prop("measurementDate", "public", "public", false)],
        )];
        let d = run_with_project(ID, SUB, project);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].line, d[0].column), (3, 1));
    }

    #[test]
    fn an_abstract_or_private_inherited_property_is_fine() {
        let abstract_base = vec![base(
            "Measurement",
            vec![prop("measurementDate", "public", "public", true)],
        )];
        assert!(run_with_project(ID, SUB, abstract_base).is_empty());
        let private_base = vec![base(
            "Measurement",
            vec![prop("measurementDate", "private", "private", false)],
        )];
        assert!(run_with_project(ID, SUB, private_base).is_empty());
        // Only one of the two accesses private is still implemented.
        let half_private = vec![base(
            "Measurement",
            vec![prop("measurementDate", "public", "private", false)],
        )];
        assert_eq!(run_with_project(ID, SUB, half_private).len(), 1);
    }

    #[test]
    fn an_unknown_superclass_or_no_project_gives_nothing() {
        assert!(run_with_project(ID, SUB, Vec::new()).is_empty());
        let unresolved = vec![ClassFacts {
            resolved: false,
            ..base("Measurement", Vec::new())
        }];
        assert!(run_with_project(ID, SUB, unresolved).is_empty());
    }

    #[test]
    fn a_property_declared_only_in_the_file_is_fine() {
        let project = vec![base("Measurement", Vec::new())];
        assert!(run_with_project(ID, SUB, project).is_empty());
    }

    #[test]
    fn a_property_inherited_through_an_ancestor_is_reported() {
        let mut sub = base("Measurement", Vec::new());
        sub.ancestors = vec![base(
            "Root",
            vec![prop("measurementDate", "public", "public", false)],
        )];
        assert_eq!(run_with_project(ID, SUB, vec![sub]).len(), 1);
    }
}
