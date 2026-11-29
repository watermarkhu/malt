//! FCNS-25: a method's access does not differ from the same method in a superclass.
//!
//! Needs the path index (`FileContext::project`). For each method the file declares, the
//! first method of that name in the superclasses on the path is looked up, and the two
//! access levels are compared. Left out, on purpose:
//! - the constructor, which is named after its class;
//! - a superclass method that is `private`: it is not visible to a subclass, so a
//!   subclass may use the name for its own method;
//! - a `restricted` access on either side (a list or one class of `?Cls`), since the
//!   index keeps only that it is restricted, not which classes.
//!
//! A superclass that is not on the path gives nothing.

use malt_core::{Config, Diagnostic, FileContext};

use super::inheritance::{
    class_of, inherited_method, is_constructor_name, own_methods, project_bases, superclass_names,
};
use crate::monkeyproof::finding;

const ID: &str = "MP_FCNS_25";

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
    for method in own_methods(class, ctx.source) {
        for base in &bases {
            if is_constructor_name(base, method.name) {
                continue;
            }
            let Some((owner, inherited)) = inherited_method(base, method.name) else {
                continue;
            };
            if inherited.access == "private"
                || inherited.access == "restricted"
                || method.access == "restricted"
            {
                break;
            }
            if inherited.access != method.access {
                out.push(finding(
                    ctx.source,
                    ID,
                    method.range.clone(),
                    format!(
                        "Method {} is {} here but {} in {}. Give it the same access as the superclass.",
                        method.name, method.access, inherited.access, owner.name
                    ),
                ));
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::test_util::{check_with_project, FactsProject};
    use malt_core::{ClassFacts, Diagnostic, MemberFacts};

    fn method(name: &str, access: &str) -> MemberFacts {
        MemberFacts {
            name: name.to_string(),
            access: access.to_string(),
            get_access: String::new(),
            set_access: String::new(),
            is_abstract: false,
        }
    }

    fn base(name: &str, methods: Vec<MemberFacts>) -> ClassFacts {
        ClassFacts {
            name: name.to_string(),
            is_abstract: false,
            resolved: true,
            properties: Vec::new(),
            methods,
            ancestors: Vec::new(),
        }
    }

    fn run_with_project(_id: &str, source: &str, classes: Vec<ClassFacts>) -> Vec<Diagnostic> {
        let project = FactsProject {
            classes,
            functions: Vec::new(),
        };
        check_with_project(super::run, source, &project)
    }

    const DESK: &str = "classdef Desk < Table\nmethods\nfunction computeMass(obj)\nend\nend\nend\n";

    #[test]
    fn a_public_method_over_a_protected_one_is_reported() {
        let project = vec![base("Table", vec![method("computeMass", "protected")])];
        let d = run_with_project(ID, DESK, project);
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!((d[0].line, d[0].column), (3, 10));
    }

    #[test]
    fn the_same_access_is_fine() {
        let project = vec![base("Table", vec![method("computeMass", "public")])];
        assert!(run_with_project(ID, DESK, project).is_empty());
    }

    #[test]
    fn a_private_or_restricted_superclass_method_is_not_compared() {
        let private = vec![base("Table", vec![method("computeMass", "private")])];
        assert!(run_with_project(ID, DESK, private).is_empty());
        let restricted = vec![base("Table", vec![method("computeMass", "restricted")])];
        assert!(run_with_project(ID, DESK, restricted).is_empty());
    }

    #[test]
    fn a_constructor_and_an_unknown_superclass_are_not_compared() {
        let ctor = "classdef Desk < Table\nmethods (Access = protected)\nfunction obj = Table()\nend\nend\nend\n";
        let project = vec![base("Table", vec![method("Table", "public")])];
        assert!(run_with_project(ID, ctor, project).is_empty());
        assert!(run_with_project(ID, DESK, Vec::new()).is_empty());
    }

    #[test]
    fn the_inherited_method_is_found_through_an_ancestor() {
        let mut table = base("Table", Vec::new());
        table.ancestors = vec![base("Root", vec![method("computeMass", "protected")])];
        assert_eq!(run_with_project(ID, DESK, vec![table]).len(), 1);
    }
}
